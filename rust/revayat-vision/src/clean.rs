use crate::{
    Rect, Result, VisionError, gray, luminance,
    masks::{
        Balloon, MaskOptions, OPEN_BALLOON_PAD, RegionMask, balloon_paper, inset_balloon,
        open_balloon_cleanup_window, page_luminance, region_mask_with_interior,
    },
    same_geometry,
};
use image::{GrayImage, Luma, Rgb, RgbImage, imageops};
use imageproc::distance_transform::{Norm, distance_transform};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CleanStrategy {
    Flat,
    Inpaint,
    External,
    NoInk,
}

#[derive(Debug, Clone)]
pub struct CleanedPage {
    pub image: RgbImage,
    /// Exact authorization in full-page coordinates.
    pub mask: GrayImage,
    pub strategies: Vec<CleanStrategy>,
}

pub fn choose_strategy(
    crop: &RgbImage,
    mask: &GrayImage,
    allowed: Option<&GrayImage>,
) -> Result<Option<Rgb<u8>>> {
    same_geometry(crop.dimensions(), mask.dimensions())?;
    if let Some(m) = allowed {
        same_geometry(m.dimensions(), mask.dimensions())?;
    }
    Ok(uniform_color(crop.enumerate_pixels().filter_map(
        |(x, y, p)| {
            (mask.get_pixel(x, y)[0] == 0 && allowed.is_none_or(|m| m.get_pixel(x, y)[0] != 0))
                .then_some(p.0)
        },
    )))
}

fn uniform_color(samples: impl Iterator<Item = [u8; 3]>) -> Option<Rgb<u8>> {
    let mut count = 0u64;
    let mut sum = [0.0; 3];
    let mut squares = [0.0; 3];
    let mut histogram = [[0u64; 256]; 3];
    for pixel in samples {
        count += 1;
        for (i, sample) in pixel.into_iter().enumerate() {
            histogram[i][usize::from(sample)] += 1;
            let v = f64::from(sample);
            sum[i] += v;
            squares[i] += v * v;
        }
    }
    if count < 24
        || (0..3).any(|i| {
            let mean = sum[i] / count as f64;
            squares[i] / count as f64 - mean * mean > 9.0_f64.powi(2)
        })
    {
        return None;
    }
    Some(Rgb(histogram.map(|channel| median(channel, count))))
}

fn median(histogram: [u64; 256], count: u64) -> u8 {
    let mut seen = 0;
    histogram
        .into_iter()
        .position(|n| {
            seen += n;
            seen > count / 2
        })
        .unwrap_or_default() as u8
}

/// Composites an external or locally inpainted result strictly within its authorization.
pub fn composite_external(
    original: &RgbImage,
    edited: &RgbImage,
    mask: &GrayImage,
    feather: u32,
) -> Result<RgbImage> {
    same_geometry(original.dimensions(), edited.dimensions())?;
    same_geometry(original.dimensions(), mask.dimensions())?;
    // Keep the feather mask on-device instead of downloading and re-uploading it.
    let op = if feather == 0 {
        pixcore_rs::compute::Kernel::Replace
    } else {
        pixcore_rs::compute::Kernel::FeatherBlend
    };
    if let Some(bytes) = pixcore_rs::compute::run(
        op,
        original.width() as usize,
        original.as_raw(),
        edited.as_raw(),
        mask.as_raw(),
        feather as usize,
    ) && let Some(result) = RgbImage::from_raw(original.width(), original.height(), bytes)
    {
        return Ok(result);
    }
    let (w, h) = (i128::from(original.width()), i128::from(original.height()));
    let alpha = if feather == 0 {
        mask.as_raw()
            .iter()
            .map(|&v| if v != 0 { 255 } else { 0 })
            .collect()
    } else {
        cleancore_rs::port::compute_feather_alpha(Some(mask.as_raw()), w, h, i128::from(feather))
            .map_err(VisionError::kernel)?
    };
    let painted = cleancore_rs::port::composite_masked_rgb(
        Some(original.as_raw()),
        Some(edited.as_raw()),
        Some(&alpha),
        w,
        h,
    )
    .map_err(VisionError::kernel)?;
    RgbImage::from_raw(original.width(), original.height(), painted)
        .ok_or_else(|| VisionError::invalid("invalid RGB composite buffer"))
}

/// Exclude unremoved glyphs, artwork, and colored wall pixels from lettering.
pub fn clear_lettering_area(
    page: &RgbImage,
    mut interior: RegionMask,
    dark: bool,
) -> Result<RegionMask> {
    let b = interior.bounds.checked(page.dimensions())?;
    same_geometry((b.width(), b.height()), interior.pixels.dimensions())?;
    if interior.pixels.iter().all(|&p| p == 255) {
        return crate::masks::elliptical_lettering_area(page, b, dark);
    }
    for (x, y, p) in interior.pixels.enumerate_pixels_mut() {
        let light = luminance(page.get_pixel(b.x() + x, b.y() + y));
        if (if dark { 255 - light } else { light }) < 180 {
            p[0] = 0;
        }
    }
    Ok(interior)
}

/// Keep compact badge lettering on a locally uniform backing without touching its border.
pub fn compact_lettering_area(page: &RgbImage, b: crate::Rect) -> Result<RegionMask> {
    let b = b.checked(page.dimensions())?;
    let [cx, cy] = b.center();
    let mut channels = [[0u8; 9]; 3];
    for (i, (dx, dy)) in (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
        .enumerate()
    {
        let p = page.get_pixel(
            cx.saturating_add_signed(dx).min(b.right() - 1),
            cy.saturating_add_signed(dy).min(b.bottom() - 1),
        );
        for (c, v) in channels.iter_mut().zip(p.0) {
            c[i] = v;
        }
    }
    let backing = channels.map(|mut c| {
        c.sort_unstable();
        c[4]
    });
    let paper = GrayImage::from_fn(b.width(), b.height(), |x, y| {
        Luma([
            if page
                .get_pixel(b.x() + x, b.y() + y)
                .0
                .iter()
                .zip(backing)
                .all(|(a, b)| a.abs_diff(b) <= 14)
            {
                255
            } else {
                0
            },
        ])
    });
    let labels = imageproc::region_labelling::connected_components(
        &paper,
        imageproc::region_labelling::Connectivity::Four,
        Luma([0]),
    );
    let (x, y) = (cx - b.x(), cy - b.y());
    let mut label = labels.get_pixel(x, y)[0];
    // The robust backing median can outvote a contrasting center speck.
    // Recover only a single component with a strict majority of distinct
    // center samples; do not count clipped/duplicated samples on tiny crops.
    if label == 0 && x > 0 && y > 0 && x + 1 < b.width() && y + 1 < b.height() {
        let mut local = [0; 9];
        for (i, (xx, yy)) in (y - 1..=y + 1)
            .flat_map(|yy| (x - 1..=x + 1).map(move |xx| (xx, yy)))
            .enumerate()
        {
            local[i] = labels.get_pixel(xx, yy)[0];
        }
        label = local
            .iter()
            .copied()
            .find(|&candidate| {
                candidate != 0 && local.iter().filter(|&&vote| vote == candidate).count() >= 5
            })
            .unwrap_or(0);
    }
    let pixels = GrayImage::from_fn(b.width(), b.height(), |x, y| {
        Luma([if label != 0 && labels.get_pixel(x, y)[0] == label {
            255
        } else {
            0
        }])
    });
    let pixels = crate::masks::morphology(&pixels, (b.width().min(b.height()) / 24).max(1), true)?;
    Ok(RegionMask { bounds: b, pixels })
}

pub fn clean_region(
    page: &RgbImage,
    mask: &RegionMask,
    allowed: Option<&GrayImage>,
    external: Option<&RgbImage>,
) -> Result<(RgbImage, CleanStrategy)> {
    clean_region_with_solid(page, mask, allowed, external, false)
}

pub fn clean_region_with_solid(
    page: &RgbImage,
    mask: &RegionMask,
    allowed: Option<&GrayImage>,
    external: Option<&RgbImage>,
    require_external: bool,
) -> Result<(RgbImage, CleanStrategy)> {
    let mut output = page.clone();
    let strategy = clean_region_in_place(&mut output, mask, allowed, external, require_external)?;
    Ok((output, strategy))
}

/// Apply a validated region repair to an owned working page.
pub fn clean_region_in_place(
    page: &mut RgbImage,
    mask: &RegionMask,
    allowed: Option<&GrayImage>,
    external: Option<&RgbImage>,
    require_external: bool,
) -> Result<CleanStrategy> {
    let b = mask.bounds.checked(page.dimensions())?;
    same_geometry((b.width(), b.height()), mask.pixels.dimensions())?;
    if let Some(allowed) = allowed {
        same_geometry(mask.pixels.dimensions(), allowed.dimensions())?;
    }
    if let Some(e) = external {
        same_geometry(page.dimensions(), e.dimensions())?;
    }
    if external.is_none() && (require_external || mask.pixels.pixels().all(|p| p[0] != 0)) {
        return Err(VisionError::invalid(
            "a solid erase mask needs an approved external repair",
        ));
    }
    if !mask.pixels.pixels().any(|p| p[0] != 0) {
        return Ok(CleanStrategy::NoInk);
    }
    let crop = imageops::crop_imm(page, b.x(), b.y(), b.width(), b.height()).to_image();
    let (paint, strategy) = if let Some(external) = external {
        let value = imageops::crop_imm(external, b.x(), b.y(), b.width(), b.height()).to_image();
        // Feathering at the clipped paper boundary would bring back source ink.
        let feather = if allowed == Some(&mask.pixels) && mask.pixels.as_raw().contains(&0) {
            0
        } else {
            2
        };
        (
            composite_external(&crop, &value, &mask.pixels, feather)?,
            CleanStrategy::External,
        )
    } else if let Some(color) = choose_strategy(&crop, &mask.pixels, allowed)? {
        (flat_fill(&crop, &mask.pixels, color), CleanStrategy::Flat)
    } else if let Some(fill) = local_ring_fill(page, mask, &crop, allowed)? {
        fill
    } else {
        let pixels = cleancore_rs::port::diffuse_inpaint_rgb_with_donors(
            Some(crop.as_raw()),
            Some(mask.pixels.as_raw()),
            allowed.map(|pixels| pixels.as_raw().as_slice()),
            i128::from(b.width()),
            i128::from(b.height()),
            32,
        )
        .map_err(VisionError::kernel)?;
        let mut image = RgbImage::from_raw(b.width(), b.height(), pixels)
            .ok_or_else(|| VisionError::invalid("invalid inpaint buffer"))?;
        if allowed.is_none() {
            donors::continue_art_edges(&crop, &mask.pixels, &mut image);
        }
        (image, CleanStrategy::Inpaint)
    };
    imageops::replace(page, &paint, i64::from(b.x()), i64::from(b.y()));
    Ok(strategy)
}

fn flat_fill(crop: &RgbImage, mask: &GrayImage, color: Rgb<u8>) -> RgbImage {
    if let Some(bytes) = pixcore_rs::compute::run(
        pixcore_rs::compute::Kernel::Fill,
        crop.width() as usize,
        crop.as_raw(),
        &color.0,
        mask.as_raw(),
        0,
    ) && let Some(result) = RgbImage::from_raw(crop.width(), crop.height(), bytes)
    {
        return result;
    }
    RgbImage::from_fn(crop.width(), crop.height(), |x, y| {
        if mask.get_pixel(x, y)[0] == 0 {
            *crop.get_pixel(x, y)
        } else {
            color
        }
    })
}

mod donors;
use donors::local_ring_fill;

fn sweep_speckles(
    original: &RgbImage,
    output: &mut RgbImage,
    authorized: &mut GrayImage,
    interior: &RegionMask,
    dark: bool,
) -> Result<()> {
    let b = interior.bounds;
    let crop = imageops::crop_imm(output, b.x(), b.y(), b.width(), b.height()).to_image();
    let oriented = gray(&crop, dark);
    let light = oriented
        .pixels()
        .zip(interior.pixels.pixels())
        .filter_map(|(p, m)| (m[0] != 0 && p[0] > 185).then_some(p[0]))
        .collect::<Vec<_>>();
    if light.len() < 24 {
        return Ok(());
    }
    let background = light.iter().map(|&v| u64::from(v)).sum::<u64>() / light.len() as u64;
    let residual = GrayImage::from_fn(b.width(), b.height(), |x, y| {
        Luma([
            if interior.pixels.get_pixel(x, y)[0] != 0
                && u64::from(oriented.get_pixel(x, y)[0]) + crate::qachecks::RESIDUAL_INK_DELTA
                    <= background
            {
                255
            } else {
                0
            },
        ])
    });
    let max = (f64::from(b.width().min(b.height())) * 0.12)
        .ceil()
        .max(3.0) as u32;
    let mut seen = GrayImage::new(b.width(), b.height());
    for (x, y, _) in residual.enumerate_pixels().filter(|(_, _, p)| p[0] != 0) {
        if seen.get_pixel(x, y)[0] != 0 {
            continue;
        }
        let mut component = vec![(x, y)];
        seen.put_pixel(x, y, Luma([255]));
        let mut clear = true;
        let mut index = 0;
        while let Some(&(xx, yy)) = component.get(index) {
            index += 1;
            for v in yy.saturating_sub(1)..=yy.saturating_add(1).min(b.height() - 1) {
                for u in xx.saturating_sub(1)..=xx.saturating_add(1).min(b.width() - 1) {
                    if interior.pixels.get_pixel(u, v)[0] == 0 {
                        clear = false;
                    }
                    if residual.get_pixel(u, v)[0] != 0 && seen.get_pixel(u, v)[0] == 0 {
                        seen.put_pixel(u, v, Luma([255]));
                        component.push((u, v));
                    }
                }
            }
        }
        if !clear || component.len() > u64::from(max).pow(2) as usize {
            continue;
        }
        let mut sum = [0u32; 3];
        let mut n = 0u32;
        for &(xx, yy) in &component {
            for v in yy.saturating_sub(2)..=yy.saturating_add(2).min(b.height() - 1) {
                for u in xx.saturating_sub(2)..=xx.saturating_add(2).min(b.width() - 1) {
                    if interior.pixels.get_pixel(u, v)[0] != 0 && residual.get_pixel(u, v)[0] == 0 {
                        let p = output.get_pixel(u + b.x(), v + b.y());
                        let value = luminance(p);
                        if (if dark { 255 - value } else { value }) > 185 {
                            n += 1;
                            for (s, p) in sum.iter_mut().zip(p.0) {
                                *s += u32::from(p);
                            }
                        }
                    }
                }
            }
        }
        if n == 0 {
            continue;
        }
        let paint = Rgb(sum.map(|s| ((s + n / 2) / n) as u8));
        for (x, y) in component {
            let (x, y) = (x + b.x(), y + b.y());
            if original.get_pixel(x, y) != &paint {
                authorized.put_pixel(x, y, Luma([255]));
            }
            output.put_pixel(x, y, paint);
        }
    }
    Ok(())
}

/// Erase source glyphs and isolated punctuation from the enclosed balloon interiors.
pub fn clean_page_bubbles(original: &RgbImage, balloons: &[Balloon]) -> Result<CleanedPage> {
    clean_page_bubbles_except(original, balloons, &[])
}

pub fn clean_page_bubbles_except(
    original: &RgbImage,
    balloons: &[Balloon],
    excluded: &[Rect],
) -> Result<CleanedPage> {
    clean_page_bubbles_with_external(original, balloons, excluded, None)
}

/// Use approved repair pixels when a balloon's local erase mask has no sampling area.
pub fn clean_page_bubbles_with_external(
    original: &RgbImage,
    balloons: &[Balloon],
    excluded: &[Rect],
    external: Option<&RgbImage>,
) -> Result<CleanedPage> {
    same_geometry(original.dimensions(), original.dimensions())?;
    if let Some(repair) = external {
        same_geometry(original.dimensions(), repair.dimensions())?;
    }
    let mut image = original.clone();
    let mut mask = GrayImage::new(original.width(), original.height());
    let mut strategies = Vec::with_capacity(balloons.len());
    if balloons.is_empty() {
        return Ok(CleanedPage {
            image,
            mask,
            strategies,
        });
    }
    let luma = page_luminance(original);
    for &balloon in balloons {
        let (paper, open) = balloon_paper(original, balloon)?;
        let mut interior = inset_balloon(&paper, 2)?;
        if !interior.pixels.iter().any(|&p| p != 0) {
            return Err(VisionError::invalid(format!(
                "balloon {:?} has no safe interior",
                balloon.bounds.0
            )));
        }
        interior.exclude(excluded);
        let b = interior.bounds;
        if !open && let Some(color) = flat_balloon_color(original, &interior, balloon.dark) {
            for (x, y, _) in interior
                .pixels
                .enumerate_pixels()
                .filter(|(_, _, p)| p[0] != 0)
            {
                image.put_pixel(b.x() + x, b.y() + y, color);
                mask.put_pixel(b.x() + x, b.y() + y, Luma([255]));
            }
            strategies.push(CleanStrategy::Flat);
            continue;
        }
        let mut permitted_paper = paper.clone();
        permitted_paper.exclude(excluded);
        let mut local = region_mask_with_interior(
            &luma,
            balloon.text_bounds,
            Some(&permitted_paper),
            balloon.dark,
            MaskOptions {
                full_balloon: !open,
                pad: if open {
                    OPEN_BALLOON_PAD
                } else {
                    MaskOptions::default().pad
                },
                ..MaskOptions::default()
            },
        )?;
        let allowed = GrayImage::from_fn(local.bounds.width(), local.bounds.height(), |x, y| {
            let (x, y) = (x + local.bounds.x(), y + local.bounds.y());
            if b.contains(x, y) {
                *interior.pixels.get_pixel(x - b.x(), y - b.y())
            } else {
                Luma([0])
            }
        });
        for (p, a) in local.pixels.pixels_mut().zip(allowed.pixels()) {
            p[0] = p[0].min(a[0]);
        }
        let repair = external.filter(|_| local.pixels == allowed);
        let strategy = clean_region_in_place(&mut image, &local, Some(&allowed), repair, false)?;
        strategies.push(strategy);
        local.apply_to(&mut mask)?;
        if open {
            let window = open_balloon_cleanup_window(balloon, original.dimensions());
            // Keep the balloon-scale speckle limit, but never authorize distant panel art.
            for (x, y, pixel) in interior.pixels.enumerate_pixels_mut() {
                if !window.contains(b.x() + x, b.y() + y) {
                    pixel[0] = 0;
                }
            }
        }
        sweep_speckles(original, &mut image, &mut mask, &interior, balloon.dark)?;
    }
    Ok(CleanedPage {
        image,
        mask,
        strategies,
    })
}

fn flat_balloon_color(page: &RgbImage, interior: &RegionMask, dark: bool) -> Option<Rgb<u8>> {
    let mut paper = 0;
    let mut total = 0;
    let samples = interior
        .pixels
        .enumerate_pixels()
        .filter_map(|(x, y, mask)| {
            if mask[0] == 0 {
                return None;
            }
            total += 1;
            let p = page.get_pixel(x + interior.bounds.x(), y + interior.bounds.y());
            let luma = luminance(p);
            let is_paper = if dark { luma < 55 } else { luma > 200 };
            paper += u64::from(is_paper);
            is_paper.then_some(p.0)
        });
    let color = uniform_color(samples);
    (paper * 2 > total).then_some(color).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    #[test]
    fn sweep_includes_the_qa_boundary_on_both_polarities() -> Result<()> {
        for dark in [false, true] {
            let ink = |value| Rgb([if dark { 255 - value } else { value }; 3]);
            let mut image = RgbImage::from_pixel(20, 20, ink(255));
            // The two antialias pixels bring the integer paper mean down to 254.
            image.put_pixel(6, 6, ink(216));
            image.put_pixel(14, 14, ink(217));
            let paper = RegionMask {
                bounds: Rect([0, 0, 20, 20]),
                pixels: GrayImage::from_pixel(20, 20, Luma([255])),
            };
            let mut mask = GrayImage::new(20, 20);
            sweep_speckles(&image.clone(), &mut image, &mut mask, &paper, dark)?;
            assert_eq!(*image.get_pixel(6, 6), ink(255));
            assert_eq!(*image.get_pixel(14, 14), ink(217));
            assert_eq!(mask.iter().filter(|&&x| x != 0).count(), 1);
        }
        Ok(())
    }

    #[test]
    fn compact_title_backing_selects_only_the_majority_component() -> Result<()> {
        let backing = Rgb([208, 184, 112]);
        let border = Rgb([30, 55, 80]);
        let highlight = Rgb([255; 3]);
        for (w, h) in [(40, 30), (41, 31)] {
            let b = Rect([3, 4, w, h]);
            let [cx, cy] = b.center();
            let uniform = RgbImage::from_fn(w + 7, h + 8, |x, y| {
                if (b.x() + 2..b.right() - 2).contains(&x)
                    && (b.y() + 2..b.bottom() - 2).contains(&y)
                {
                    backing
                } else {
                    border
                }
            });
            let baseline = compact_lettering_area(&uniform, b)?;
            assert_eq!(baseline.bounds, b);
            // The explicit border and its one-pixel safety inset stay excluded.
            for (x, y, p) in baseline.pixels.enumerate_pixels() {
                let safe = (3..w - 3).contains(&x) && (3..h - 3).contains(&y);
                assert_eq!(p[0], if safe { 255 } else { 0 });
            }
            for speck in [highlight, border] {
                let mut page = uniform.clone();
                page.put_pixel(cx, cy, speck);
                let mask = compact_lettering_area(&page, b)?;
                assert_eq!(mask.bounds, b);
                for (x, y, p) in mask.pixels.enumerate_pixels() {
                    let near_speck =
                        (b.x() + x).abs_diff(cx) <= 1 && (b.y() + y).abs_diff(cy) <= 1;
                    assert_eq!(
                        p[0],
                        if near_speck {
                            0
                        } else {
                            baseline.pixels.get_pixel(x, y)[0]
                        }
                    );
                }
            }

            // A central contrasting stripe divides the matching backing into
            // disconnected components. Neither owns five center samples.
            let mut divided = uniform.clone();
            for y in b.y()..b.bottom() {
                divided.put_pixel(cx, y, border);
            }
            assert!(
                compact_lettering_area(&divided, b)?
                    .pixels
                    .iter()
                    .all(|&p| p == 0)
            );
            // An alternating field of isolated pixels is not paper.
            let checker = RgbImage::from_fn(w + 7, h + 8, |x, y| {
                if (x + y) % 2 == 0 { backing } else { border }
            });
            assert!(
                compact_lettering_area(&checker, b)?
                    .pixels
                    .iter()
                    .all(|&p| p == 0)
            );
        }

        // Width two cannot supply a distinct 3x3 vote, even when duplicated
        // boundary samples would otherwise suggest a majority.
        let b = Rect([1, 1, 2, 5]);
        let mut tiny = RgbImage::from_pixel(4, 7, backing);
        assert!(
            compact_lettering_area(&tiny, b)?
                .pixels
                .iter()
                .all(|&p| p != 0)
        );
        let [cx, cy] = b.center();
        tiny.put_pixel(cx, cy, highlight);
        assert!(
            compact_lettering_area(&tiny, b)?
                .pixels
                .iter()
                .all(|&p| p == 0)
        );
        Ok(())
    }

    #[test]
    fn explicit_solid_mask_still_needs_repair_after_a_keep_region_punches_a_hole() {
        let original = RgbImage::from_pixel(18, 20, Rgb([200; 3]));
        let mut pixels = GrayImage::from_pixel(18, 20, Luma([255]));
        pixels.put_pixel(8, 9, Luma([0]));
        let mask = RegionMask {
            bounds: Rect([0, 0, 18, 20]),
            pixels,
        };
        assert!(matches!(
            clean_region_with_solid(&original, &mask, None, None, true),
            Err(VisionError::Invalid(detail))
                if detail == "a solid erase mask needs an approved external repair"
        ));
    }

    #[test]
    fn cleaning_a_halftone_region_reconstructs_the_dots() -> Result<()> {
        let paper = RgbImage::from_fn(42, 42, |x, y| {
            Rgb([if x % 4 == 0 && y % 5 < 2 { 70 } else { 204 }; 3])
        });
        let mask = RegionMask {
            bounds: Rect([11, 11, 20, 20]),
            pixels: GrayImage::from_fn(20, 20, |x, y| {
                Luma([u8::from((3..17).contains(&x) && (3..17).contains(&y)) * 255])
            }),
        };
        let mut lettered = paper.clone();
        for (x, y, _) in mask.pixels.enumerate_pixels().filter(|(_, _, p)| p[0] != 0) {
            lettered.put_pixel(mask.bounds.x() + x, mask.bounds.y() + y, Rgb([0; 3]));
        }
        let (cleaned, strategy) = clean_region(&lettered, &mask, None, None)?;
        assert_eq!(strategy, CleanStrategy::Inpaint);
        assert_eq!(cleaned, paper);
        Ok(())
    }

    #[test]
    fn a_solid_mask_does_not_turn_textured_artwork_white() {
        let original = RgbImage::from_fn(36, 40, |x, y| Rgb([(x * 3 + y * 5) as u8, 22, 43]));
        let mask = RegionMask {
            bounds: Rect([8, 9, 18, 20]),
            pixels: GrayImage::from_pixel(18, 20, Luma([255])),
        };
        assert!(matches!(
            clean_region(&original, &mask, None, None),
            Err(VisionError::Invalid(_))
        ));
    }
}
