use super::{MaskOptions, masked_otsu_threshold, oriented_window};
use crate::{Rect, Result, luminance, same_geometry};
use image::{GrayImage, Luma, RgbImage};

pub(crate) fn free_lettering_cleared(
    original: &RgbImage,
    cleaned: &RgbImage,
    anchor: Rect,
    dark: bool,
) -> Result<bool> {
    free_lettering_cleared_where(original, cleaned, anchor, dark, |_, _| true)
}

pub(crate) fn free_lettering_cleared_where(
    original: &RgbImage,
    cleaned: &RgbImage,
    anchor: Rect,
    dark: bool,
    include: impl Fn(u32, u32) -> bool,
) -> Result<bool> {
    same_geometry(original.dimensions(), cleaned.dimensions())?;
    let anchor = anchor.checked(original.dimensions())?;
    let side = anchor.width().min(anchor.height());
    let pad = (MaskOptions::default().pad * side as f32).round() as u32;
    let window = anchor.expand(pad, original.width(), original.height());
    let sample =
        |page: &RgbImage| oriented_window(window, dark, |x, y| luminance(page.get_pixel(x, y)));
    let source = sample(original);
    let threshold = masked_otsu_threshold(&source, |_, _| true).min(210);
    let guard = free_ink_guard(&source, threshold);
    let original_ink = free_ink(&source, window, anchor, threshold, guard);
    // Keep the source's artwork classification. A new dark connection to nearby
    // artwork can otherwise hide surviving ink from the component detector.
    // The exclusion applies only to measurement, never to component detection.
    let restored = sample(cleaned);
    let mut measured = false;
    for (x, y, before) in original_ink.enumerate_pixels() {
        if before[0] == 0 || !include(window.x() + x, window.y() + y) {
            continue;
        }
        measured = true;
        if restored.get_pixel(x, y)[0] <= guard {
            return Ok(false);
        }
    }
    Ok(measured)
}

pub(super) fn free_ink_guard(oriented: &GrayImage, threshold: u8) -> u8 {
    let mut histogram = [0usize; 256];
    for &luma in oriented.iter() {
        histogram[usize::from(luma)] += 1;
    }
    let lighter = &histogram[usize::from(threshold) + 1..];
    let mut remaining = lighter.iter().sum::<usize>() / 2 + 1;
    let paper = lighter.iter().enumerate().find_map(|(offset, &count)| {
        if remaining <= count {
            Some(threshold + 1 + offset as u8)
        } else {
            remaining -= count;
            None
        }
    });
    // Keep the art guard below the current paper, but include every detected ink shade.
    threshold
        .max(179)
        .min(paper.unwrap_or(255).saturating_sub(1))
}

pub(super) fn free_ink(
    oriented: &GrayImage,
    window: Rect,
    anchor: Rect,
    threshold: u8,
    guard: u8,
) -> GrayImage {
    use imageproc::region_labelling::{Connectivity, connected_components};

    let (w, h) = oriented.dimensions();
    let dark = GrayImage::from_fn(w, h, |x, y| {
        Luma([if oriented.get_pixel(x, y)[0] <= guard {
            255
        } else {
            0
        }])
    });
    let labels = connected_components(&dark, Connectivity::Eight, Luma([0]));
    let mut components =
        vec![(false, false); labels.iter().copied().max().unwrap_or(0) as usize + 1];
    for (x, y, label) in labels.enumerate_pixels().filter(|(_, _, p)| p[0] != 0) {
        let (has_ink, hits_art) = &mut components[label[0] as usize];
        *has_ink |= oriented.get_pixel(x, y)[0] <= threshold;
        // A dark component crossing the source text box may be an outline or artwork.
        *hits_art |= x == 0
            || y == 0
            || x + 1 == w
            || y + 1 == h
            || !anchor.contains(window.x() + x, window.y() + y);
    }
    GrayImage::from_fn(w, h, |x, y| {
        let (has_ink, hits_art) = components[labels.get_pixel(x, y)[0] as usize];
        Luma([if has_ink && !hits_art { 255 } else { 0 }])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn retained_ink_is_excluded_without_ignoring_unprotected_strokes() -> Result<()> {
        for dark in [false, true] {
            let text = Rect([20, 15, 100, 50]);
            let retained = Rect([65, 25, 20, 20]);
            let (paper, ink) = if dark { (20, 245) } else { (245, 20) };
            let original = RgbImage::from_fn(140, 80, |x, y| {
                let glyph = ((35..45).contains(&x) || (100..110).contains(&x))
                    && (30..40).contains(&y);
                let badge = (70..80).contains(&x) && (30..40).contains(&y);
                Rgb([if glyph || badge { ink } else { paper }; 3])
            });
            let mut cleaned = original.clone();
            for (x, y, pixel) in cleaned.enumerate_pixels_mut() {
                if !retained.contains(x, y) && x < 90 {
                    *pixel = Rgb([paper; 3]);
                }
            }
            let include = |x, y| !retained.contains(x, y);
            // A second unprotected glyph remains beyond the incomplete edit.
            assert!(!free_lettering_cleared_where(
                &original, &cleaned, text, dark, include
            )?);
            for (x, y, pixel) in cleaned.enumerate_pixels_mut() {
                if !retained.contains(x, y) {
                    *pixel = Rgb([paper; 3]);
                }
            }
            assert!(!free_lettering_cleared(&original, &cleaned, text, dark)?);
            assert!(free_lettering_cleared_where(
                &original, &cleaned, text, dark, include
            )?);
            assert!(!free_lettering_cleared_where(
                &original, &cleaned, text, dark, |_, _| false
            )?);
        }
        Ok(())
    }

    #[test]
    fn a_new_connection_to_art_does_not_hide_source_ink() -> Result<()> {
        let text = Rect([20, 15, 30, 35]);
        let page = |keep_glyph| {
            RgbImage::from_fn(80, 60, |x, y| {
                let glyph = keep_glyph && (30..36).contains(&x) && (30..37).contains(&y);
                Rgb([if glyph || y == 20 { 20 } else { 245 }; 3])
            })
        };
        let original = page(true);
        let mut joined = original.clone();
        for y in 21..30 {
            joined.put_pixel(32, y, Rgb([20; 3]));
        }
        assert!(!free_lettering_cleared(&original, &joined, text, false)?);
        assert!(free_lettering_cleared(
            &original,
            &page(false),
            text,
            false
        )?);
        Ok(())
    }
}
