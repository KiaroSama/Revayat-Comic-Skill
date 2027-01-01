mod line;

pub use line::{LineContinuity, RestoredLine, check_restored_line};

use crate::{
    Rect, Result, VisionError, gray,
    masks::{
        Balloon, RegionMask, balloon_interior, balloon_paper, inset_balloon,
        open_balloon_cleanup_window,
    },
    same_geometry,
};
use image::{GrayImage, RgbImage, imageops};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextOverlap {
    pub first: String,
    pub second: String,
    pub intersection: Rect,
}

pub fn rendered_text_overlaps(boxes: &[(&str, Rect)]) -> Vec<TextOverlap> {
    let mut result = Vec::new();
    for (i, (first, a)) in boxes.iter().enumerate() {
        for (second, b) in &boxes[i + 1..] {
            if let Some(intersection) = a.intersection(*b) {
                result.push(TextOverlap {
                    first: (*first).into(),
                    second: (*second).into(),
                    intersection,
                });
            }
        }
    }
    result
}

pub fn check_page_dimensions(
    original: (u32, u32),
    cleaned: (u32, u32),
    final_size: (u32, u32),
) -> Vec<&'static str> {
    [("clean", cleaned), ("typeset", final_size)]
        .into_iter()
        .filter_map(|(stage, size)| {
            (size != original || size.0 == 0 || size.1 == 0).then_some(stage)
        })
        .collect()
}

/// Crop or pad around the middle without resampling any pixel.
pub fn reconcile_image_dimensions(image: &RgbImage, target: (u32, u32)) -> Result<RgbImage> {
    if target.0 == 0 || target.1 == 0 || image.width() == 0 || image.height() == 0 {
        return Err(VisionError::invalid("image dimensions must be positive"));
    }
    let mut result = RgbImage::from_pixel(target.0, target.1, image::Rgb([255; 3]));
    let (w, h) = (image.width().min(target.0), image.height().min(target.1));
    let crop = imageops::crop_imm(
        image,
        (image.width() - w) / 2,
        (image.height() - h) / 2,
        w,
        h,
    );
    imageops::replace(
        &mut result,
        &crop.to_image(),
        i64::from((target.0 - w) / 2),
        i64::from((target.1 - h) / 2),
    );
    Ok(result)
}

pub fn balloon_text_interior(original: &RgbImage, b: Balloon) -> Result<RegionMask> {
    balloon_interior(original, b, crate::masks::text_inset(b.bounds, true))
}

/// Check balloon cleanup using the same 2 px inset as cleanup itself (and source window for open balloons).
pub fn balloon_cleanup_interior(original: &RgbImage, b: Balloon) -> Result<RegionMask> {
    let (paper, open) = balloon_paper(original, b)?;
    let mut safe = inset_balloon(&paper, 2)?;
    if open {
        let window = open_balloon_cleanup_window(b, original.dimensions());
        for (x, y, pixel) in safe.pixels.enumerate_pixels_mut() {
            if !window.contains(safe.bounds.x() + x, safe.bounds.y() + y) {
                pixel[0] = 0;
            }
        }
    }
    Ok(safe)
}

pub fn full_balloon_surviving_ink(
    original: &RgbImage,
    cleaned: &RgbImage,
    b: Balloon,
) -> Result<u64> {
    same_geometry(original.dimensions(), cleaned.dimensions())?;
    let safe = balloon_cleanup_interior(original, b)?;
    let cleaned = balloon_gray(cleaned, safe.bounds, b.dark);
    let paper = balloon_paper_luma(&cleaned, &safe.pixels)?;
    let candidate_count = balloon_surviving_ink(&cleaned, &safe.pixels, paper)?;
    // Faded source ink can bias the candidate's own paper estimate downward.
    // Keep that check, and also measure against the original safe paper when available.
    let source = balloon_gray(original, safe.bounds, b.dark);
    let Some(source_paper) = balloon_paper_sample(&source, &safe.pixels) else {
        // A legacy dark-paper fallback may have no samples strictly above 185.
        return Ok(candidate_count);
    };
    Ok(candidate_count.max(balloon_surviving_ink(
        &cleaned,
        &safe.pixels,
        source_paper,
    )?))
}

/// Verify that the reviewed balloon text had ink and that none remains.
pub fn balloon_text_cleared(original: &RgbImage, cleaned: &RgbImage, b: Balloon) -> Result<bool> {
    same_geometry(original.dimensions(), cleaned.dimensions())?;
    let mut safe = balloon_cleanup_interior(original, b)?;
    let r = safe.bounds;
    let source = balloon_gray(original, r, b.dark);
    let paper = balloon_paper_luma(&source, &safe.pixels)?;
    for (x, y, p) in safe.pixels.enumerate_pixels_mut() {
        if !b.text_bounds.contains(r.x() + x, r.y() + y) {
            p[0] = 0;
        }
    }
    if safe.pixels.iter().all(|&p| p == 0) {
        return Err(VisionError::invalid(
            "no safe balloon text paper available for residual ink QA",
        ));
    }
    if balloon_surviving_ink(&source, &safe.pixels, paper)? == 0 {
        return Ok(false);
    }
    let cleaned = balloon_gray(cleaned, r, b.dark);
    Ok(balloon_surviving_ink(&cleaned, &safe.pixels, paper)? == 0)
}

fn balloon_gray(page: &RgbImage, bounds: Rect, dark: bool) -> GrayImage {
    let crop = imageops::crop_imm(
        page,
        bounds.x(),
        bounds.y(),
        bounds.width(),
        bounds.height(),
    );
    gray(&crop.to_image(), dark)
}

fn balloon_paper_luma(gray: &GrayImage, safe: &GrayImage) -> Result<u64> {
    balloon_paper_sample(gray, safe).ok_or_else(|| {
        VisionError::invalid("no safe balloon paper available for residual ink QA")
    })
}

fn balloon_paper_sample(gray: &GrayImage, safe: &GrayImage) -> Option<u64> {
    let paper = gray
        .pixels()
        .zip(safe.pixels())
        .filter_map(|(p, m)| (m[0] != 0 && p[0] > 185).then_some(u64::from(p[0])));
    let (sum, count) = paper.fold((0, 0), |(s, n), v| (s + v, n + 1));
    sum.checked_div(count)
}

pub(crate) const RESIDUAL_INK_DELTA: u64 = 38;

fn balloon_surviving_ink(gray: &GrayImage, measured: &GrayImage, paper: u64) -> Result<u64> {
    let counts = qacore_rs::port::detect_residual_ink(
        Some(gray.as_raw()),
        Some(measured.as_raw()),
        i128::from(gray.width()),
        i128::from(gray.height()),
        i128::from(paper),
        i128::from(RESIDUAL_INK_DELTA),
        1,
    )
    .map_err(VisionError::kernel)?;
    Ok(counts.first().copied().unwrap_or_default() as u64)
}

/// Detect surviving source strokes using the same artwork guard as the erase mask.
pub fn free_lettering_cleared(
    original: &RgbImage,
    cleaned: &RgbImage,
    text: Rect,
    dark: bool,
) -> Result<bool> {
    crate::masks::free_lettering_cleared(original, cleaned, text, dark)
}

pub fn text_crosses_outline(
    original: &RgbImage,
    cleaned: &RgbImage,
    final_image: &RgbImage,
    b: Balloon,
    footprint: Rect,
) -> Result<u64> {
    text_crosses_outline_with_clearance(original, cleaned, final_image, b, footprint, true)
}

pub(crate) fn text_crosses_outline_with_clearance(
    original: &RgbImage,
    cleaned: &RgbImage,
    final_image: &RgbImage,
    b: Balloon,
    footprint: Rect,
    optical: bool,
) -> Result<u64> {
    same_geometry(original.dimensions(), cleaned.dimensions())?;
    same_geometry(original.dimensions(), final_image.dimensions())?;
    let safe = balloon_interior(original, b, crate::masks::text_inset(b.bounds, optical))?;
    let footprint = footprint.checked(original.dimensions())?;
    let mut crossing = 0;
    for y in footprint.y()..footprint.bottom() {
        for x in footprint.x()..footprint.right() {
            let clean = cleaned.get_pixel(x, y);
            if !pixel_changed(clean, final_image.get_pixel(x, y)) {
                continue;
            }
            let inside = safe.bounds.contains(x, y)
                && safe
                    .pixels
                    .get_pixel(x - safe.bounds.x(), y - safe.bounds.y())[0]
                    != 0;
            let paper = |p| {
                let luma = crate::luminance(p);
                if b.dark { 255 - luma } else { luma }
            };
            // Dark source glyphs legitimately removed inside safe paper are not an outline.
            let dark = paper(clean) < 180 || (!inside && paper(original.get_pixel(x, y)) < 180);
            crossing += u64::from(!inside || dark);
        }
    }
    Ok(crossing)
}

pub fn pixel_changed(before: &image::Rgb<u8>, after: &image::Rgb<u8>) -> bool {
    before.0.iter().zip(after.0).any(|(a, b)| a.abs_diff(b) > 8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn balloon_text_check_requires_measurable_interior() -> Result<()> {
        let paper = RgbImage::from_fn(32, 32, |x, y| {
            Rgb([if (4..28).contains(&x) && (4..28).contains(&y) {
                245
            } else {
                20
            }; 3])
        });
        let balloon = Balloon {
            reviewed_points: None,
            sampling: None,
            bounds: Rect([0, 0, 32, 32]),
            text_bounds: Rect([4, 11, 1, 6]),
            dark: false,
        };
        assert_eq!(full_balloon_surviving_ink(&paper, &paper, balloon)?, 0);
        let check = balloon_text_cleared(&paper, &paper, balloon);
        assert!(
            matches!(check, Err(VisionError::Invalid(detail)) if detail.contains("text paper"))
        );
        let measurable = Balloon {
            text_bounds: Rect([8, 8, 16, 16]),
            ..balloon
        };
        assert!(!balloon_text_cleared(&paper, &paper, measurable)?);
        Ok(())
    }

    #[test]
    fn faded_balloon_text_cannot_bias_full_cleanup_qa() -> Result<()> {
        use crate::qa::{QaPage, QaRegion, run_strict_qa};

        for dark in [false, true] {
            let glyph = Rect([24, 24, 16, 16]);
            let paper = Rect([10, 10, 44, 44]);
            let balloon = Balloon {
                reviewed_points: None,
                sampling: None,
                bounds: Rect([4, 4, 56, 56]),
                text_bounds: Rect([20, 20, 24, 24]),
                dark,
            };
            let fixture = |paper_luma, ink_luma| {
                RgbImage::from_fn(64, 64, |x, y| {
                    let value = if glyph.contains(x, y) {
                        ink_luma
                    } else if paper.contains(x, y) {
                        paper_luma
                    } else {
                        20
                    };
                    Rgb([if dark { 255 - value } else { value }; 3])
                })
            };
            let source = fixture(245, 20);
            let faded = fixture(245, 205);
            let complete = fixture(245, 245);
            let safe = balloon_cleanup_interior(&source, balloon)?;
            assert_eq!(safe.pixels.pixels().filter(|p| p[0] != 0).count(), 1600);
            assert_eq!(full_balloon_surviving_ink(&source, &source, balloon)?, 256);
            assert_eq!(full_balloon_surviving_ink(&source, &faded, balloon)?, 256);
            assert_eq!(full_balloon_surviving_ink(&source, &complete, balloon)?, 0);
            assert!(matches!(
                full_balloon_surviving_ink(&source, &fixture(170, 170), balloon),
                Err(VisionError::Invalid(detail)) if detail.contains("no safe balloon paper")
            ));

            // Preserve the candidate-based guard for valid threshold-185 source geometry
            // where there is no source paper sample strictly above 185.
            let threshold_source = fixture(185, 20);
            assert_eq!(
                full_balloon_surviving_ink(&threshold_source, &fixture(200, 200), balloon)?,
                0,
            );
            assert_eq!(
                full_balloon_surviving_ink(&threshold_source, &fixture(200, 20), balloon)?,
                256,
            );

            let authorized = GrayImage::from_fn(64, 64, |x, y| {
                image::Luma([if glyph.contains(x, y) { 255 } else { 0 }])
            });
            let regions = [QaRegion {
                id: "balloon",
                target: "",
                ink_box: None,
                balloon: Some(balloon),
                font_size: None,
                line_height: None,
            }];
            for (candidate, expected) in [(&faded, true), (&complete, false)] {
                let report = run_strict_qa(QaPage {
                    original: &source,
                    cleaned: candidate,
                    final_image: candidate,
                    authorized: &authorized,
                    regions: &regions,
                })?;
                assert_eq!(
                    report
                        .findings
                        .iter()
                        .any(|f| f.code == "balloon-ink-survives"),
                    expected,
                );
                assert_eq!(report.artwork_pixels_changed, 0);
                assert_eq!(report.ok, !expected, "{:?}", report.findings);
            }
        }
        Ok(())
    }
}
