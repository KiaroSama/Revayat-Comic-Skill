use crate::{
    Rect, Result, VisionError, bidi, falint,
    masks::{Balloon, from_raw},
    qachecks, same_geometry,
};
use image::{GrayImage, RgbImage, imageops};
use serde::{Deserialize, Serialize};

/// Stable finding identifiers emitted by the image, typography, and package QA gates.
pub const CODES: &[&str] = &[
    "arabic-forms",
    "artwork-changed",
    "balloon-ink-survives",
    "double-punctuation",
    "guillemets",
    "halo-artifact",
    "latin-quotes",
    "low-contrast",
    "mask-dimensions",
    "missing-rli-pdi",
    "package-image-mismatch",
    "package-page-count",
    "package-page-dimensions",
    "page-dimensions",
    "protected-japanese-modified",
    "restored-line-discontinuity",
    "script-collision",
    "source-script-left",
    "text-crosses-outline",
    "text-not-rendered",
    "text-overlap",
    "tight-line-spacing",
    "unsafe-balloon",
    "untranslated",
    "zwnj-review",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diff {
    pub changed: u64,
    pub total: u64,
    pub worst_delta: u8,
}

mod contrast;
mod rotation;
pub use contrast::{
    NativeContrast, native_contrast_in_direction, native_core_contrast_in_direction, rgb_contrast,
};
use contrast::{core_stroke_contrast, patch_internal_contrast, tight_surround_contrast};
pub use rotation::{rotated_native_contrast, verified_rotated_core_contrast, verify_rotated_ink};

pub fn compare_outside_mask(
    original: &RgbImage,
    edited: &RgbImage,
    mask: &GrayImage,
) -> Result<Diff> {
    same_geometry(original.dimensions(), edited.dimensions())?;
    same_geometry(original.dimensions(), mask.dimensions())?;
    let [changed, worst_delta] = pixcore_rs::port::outside_mask_diff(
        original.as_raw(),
        edited.as_raw(),
        mask.as_raw(),
        i64::from(original.width()),
        i64::from(original.height()),
        0,
    )
    .map_err(VisionError::kernel)?
    .try_into()
    .map_err(|_| VisionError::invalid("invalid pixel diff result"))?;
    Ok(Diff {
        changed: changed as u64,
        total: u64::from(original.width()) * u64::from(original.height()),
        worst_delta: worst_delta as u8,
    })
}

#[derive(Debug, Clone)]
pub struct QaRegion<'a> {
    pub id: &'a str,
    pub target: &'a str,
    pub ink_box: Option<Rect>,
    pub balloon: Option<Balloon>,
    pub font_size: Option<f32>,
    pub line_height: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct QaPage<'a> {
    pub original: &'a RgbImage,
    pub cleaned: &'a RgbImage,
    pub final_image: &'a RgbImage,
    pub authorized: &'a GrayImage,
    pub regions: &'a [QaRegion<'a>],
}

/// Lint decisions whose region and content fingerprints have been checked by the caller.
#[derive(Debug, Clone, Copy)]
pub struct QaTextReview<'a> {
    pub region: &'a str,
    pub acknowledged: &'a [&'a str],
    pub spans: Option<&'a [&'a str]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub code: String,
    pub region: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QaReport {
    pub ok: bool,
    pub errors: usize,
    pub warnings: usize,
    pub artwork_pixels_changed: u64,
    pub findings: Vec<Finding>,
}

impl QaReport {
    fn new() -> Self {
        Self {
            ok: true,
            errors: 0,
            warnings: 0,
            artwork_pixels_changed: 0,
            findings: Vec::new(),
        }
    }
    fn add(&mut self, code: &str, region: Option<&str>, detail: impl Into<String>) {
        debug_assert!(CODES.contains(&code), "undeclared QA finding: {code}");
        self.findings.push(Finding {
            code: code.into(),
            region: region.map(str::to_owned),
            detail: detail.into(),
        });
        self.errors += 1;
        self.ok = false;
    }

    /// Reconcile the generic region measurement with verified native lettering.
    pub fn apply_native_contrast(&mut self, region: &str, contrast: NativeContrast) {
        let index = self.findings.iter().position(|finding| {
            finding.code == "low-contrast" && finding.region.as_deref() == Some(region)
        });
        match (contrast, index) {
            (NativeContrast::Readable, Some(i)) => {
                self.findings.remove(i);
                self.errors -= 1;
                self.ok = self.errors == 0;
            }
            (NativeContrast::LowFinalContrast, None) => self.add(
                "low-contrast",
                Some(region),
                "glyph cores have less than 3:1 contrast against the rendered surround",
            ),
            _ => {}
        }
    }
}

pub fn run_strict_qa(page: QaPage<'_>) -> Result<QaReport> {
    run_strict_qa_with_reviews(page, &[])
}

pub fn run_strict_qa_with_reviews(
    page: QaPage<'_>,
    reviews: &[QaTextReview<'_>],
) -> Result<QaReport> {
    run_strict_qa_with_clearance(page, reviews, true)
}

pub fn run_strict_qa_with_clearance(
    page: QaPage<'_>,
    reviews: &[QaTextReview<'_>],
    optical: bool,
) -> Result<QaReport> {
    run_strict_qa_with_alpha(page, reviews, optical, None)
}

/// Assess visible lettering in RGB previews with transparent changes removed.
pub fn run_strict_qa_with_alpha(
    page: QaPage<'_>,
    reviews: &[QaTextReview<'_>],
    optical: bool,
    alpha: Option<&GrayImage>,
) -> Result<QaReport> {
    let QaPage {
        original,
        cleaned,
        final_image,
        authorized,
        regions,
    } = page;
    let mut report = QaReport::new();
    if let Some(alpha) = alpha {
        same_geometry(original.dimensions(), alpha.dimensions())?;
    }
    for stage in qachecks::check_page_dimensions(
        original.dimensions(),
        cleaned.dimensions(),
        final_image.dimensions(),
    ) {
        report.add(
            "page-dimensions",
            None,
            format!("{stage} page dimensions differ from the original"),
        );
    }
    if original.dimensions() != authorized.dimensions() {
        report.add(
            "mask-dimensions",
            None,
            "mask dimensions differ from the original",
        );
    }
    if !report.ok {
        return Ok(report);
    }
    let clean_diff = compare_outside_mask(original, cleaned, authorized)?;
    let final_diff = compare_outside_mask(original, final_image, authorized)?;
    report.artwork_pixels_changed = clean_diff.changed.max(final_diff.changed);
    if report.artwork_pixels_changed != 0 {
        report.add(
            "artwork-changed",
            None,
            format!(
                "outside-mask artwork changed: {} pixels during cleaning, {} on the final page",
                clean_diff.changed, final_diff.changed
            ),
        );
    }
    let (w, h) = (i128::from(original.width()), i128::from(original.height()));
    let halo = qacore_rs::port::detect_halo_artifacts(
        Some(original.as_raw()),
        Some(cleaned.as_raw()),
        Some(authorized.as_raw()),
        w,
        h,
        3,
        8,
    )
    .map_err(VisionError::kernel)?;
    if halo.first().is_some_and(|&p| p > 0) {
        report.add(
            "halo-artifact",
            None,
            format!("{} changed pixels in the mask surround", halo[0]),
        );
    }
    let boxes = regions
        .iter()
        .filter_map(|r| r.ink_box.map(|b| (r.id, b)))
        .collect::<Vec<_>>();
    for o in qachecks::rendered_text_overlaps(&boxes) {
        report.add(
            "text-overlap",
            Some(&o.first),
            format!("overlaps {} by {} pixels", o.second, o.intersection.area()),
        );
    }
    for region in regions {
        if !bidi::has_logical_order(region.target)? {
            report.add(
                "missing-rli-pdi",
                Some(region.id),
                "target does not have logical Persian direction controls",
            );
        }
        let reviewed = reviews.iter().find(|review| review.region == region.id);
        let issues = match reviewed {
            Some(review) => {
                falint::lint_acknowledged(region.target, review.acknowledged, review.spans)?
            }
            None => falint::lint_text(region.target)?,
        };
        for issue in issues {
            if issue.code != "missing-rli-pdi" {
                report.add(&issue.code, Some(region.id), issue.detail);
            }
        }
        if let Some((size, spacing)) = region.font_size.zip(region.line_height)
            && (!size.is_finite()
                || !spacing.is_finite()
                || size <= 0.0
                || spacing < size * crate::typefit::MIN_LINE_HEIGHT)
        {
            report.add(
                "tight-line-spacing",
                Some(region.id),
                "line-height ratio is below 1.38",
            );
        }
        if let Some(b) = region.balloon {
            match qachecks::full_balloon_surviving_ink(original, cleaned, b) {
                Ok(0) => {}
                Ok(n) => report.add(
                    "balloon-ink-survives",
                    Some(region.id),
                    format!("{n} ink pixels remain in the cleared balloon"),
                ),
                Err(VisionError::Invalid(detail)) => {
                    report.add("unsafe-balloon", Some(region.id), detail)
                }
                Err(other) => return Err(other),
            }
        }
        let Some(b) = region.ink_box else {
            if !region.target.trim().is_empty() {
                report.add(
                    "text-not-rendered",
                    Some(region.id),
                    "no rendered footprint",
                );
            }
            continue;
        };
        b.checked(original.dimensions())?;
        let sample = b;
        let crop = |im: &RgbImage| {
            imageops::crop_imm(im, sample.x(), sample.y(), sample.width(), sample.height())
                .to_image()
        };
        let before = crop(cleaned);
        let after = crop(final_image);
        let (sw, sh) = (i64::from(sample.width()), i64::from(sample.height()));
        let changed = from_raw(
            before.dimensions(),
            pixcore_rs::port::changed_mask_rgb(before.as_raw(), after.as_raw(), sw, sh, 8)
                .map_err(VisionError::kernel)?,
        )?;
        let visible = region.target.chars().filter(|&c| bidi::visible(c)).count();
        let ink_count = changed.pixels().filter(|p| p[0] != 0).count();
        let min_ink = region
            .font_size
            .map_or(1, |size| ((size * size) / 100.0).max(1.0) as usize);
        if ink_count < visible.saturating_mul(min_ink) {
            report.add(
                "text-not-rendered",
                Some(region.id),
                format!("{ink_count} ink pixels for {visible} visible characters"),
            );
        }
        let visibility = alpha
            .map(|alpha| imageops::crop_imm(alpha, b.x(), b.y(), b.width(), b.height()).to_image())
            .filter(|alpha| alpha.iter().any(|&p| p != 255));
        let mut has_contrast = if visibility.is_none() {
            qacore_rs::port::measure_region_contrast(
                Some(after.as_raw()),
                Some(changed.as_raw()),
                i128::from(sw),
                i128::from(sh),
                3,
            )
            .map_err(VisionError::kernel)?
            .first()
            .is_some_and(|&x| x >= 3.0)
        } else {
            false
        };
        if !has_contrast {
            has_contrast =
                if visibility.is_none() && region.font_size.is_none() && region.balloon.is_none() {
                    patch_internal_contrast(&after, &changed) >= 3.0
                } else {
                    core_stroke_contrast(&after, &changed, visibility.as_ref()) >= 3.0
                };
        }
        if !has_contrast && ink_count != 0 && ink_count as u64 == b.area() {
            has_contrast = tight_surround_contrast(cleaned, final_image, b, alpha) >= 3.0;
        }
        if !has_contrast {
            report.add(
                "low-contrast",
                Some(region.id),
                "rendered lettering has less than 3:1 contrast",
            );
        }
        if let Some(balloon) = region.balloon {
            let crossing = qachecks::text_crosses_outline_with_clearance(
                original,
                cleaned,
                final_image,
                balloon,
                b,
                optical,
            )?;
            if crossing > 0 {
                report.add(
                    "text-crosses-outline",
                    Some(region.id),
                    format!("{crossing} pixels outside safe paper or on dark artwork"),
                );
            }
        }
    }
    Ok(report)
}

/// Checks that each shaped cluster survives rotation and that the core strokes contrast.
/// Re-shape the recorded lines and compare each visible cluster with delivered pixels.
pub fn missing_clusters(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    lines: &[crate::typefit::PlacedLine],
    size: f32,
    style: &crate::typestyle::TextStyle,
    clean: &RgbImage,
    rendered: &RgbImage,
) -> Result<usize> {
    missing_clusters_in_direction(shaper, target, lines, size, style, clean, rendered, false)
}

fn missing_line_text(target: &str, lines: &[crate::typefit::PlacedLine]) -> Option<usize> {
    let logical = |s: &str| {
        let text = s
            .chars()
            .filter(|c| {
                !matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
            .collect::<String>();
        // Wrapping may normalize whitespace and punctuation, but never word or join boundaries.
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        crate::typefit::tokens(&text)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let expected = logical(target);
    let mut placed = String::new();
    for line in lines {
        let part = logical(&line.text);
        if part.is_empty() {
            continue;
        }
        let spaced = logical(&format!("{placed} {part}"));
        if expected.starts_with(&spaced) {
            placed = spaced;
            continue;
        }
        // A wrapped hyphen keeps its authored boundary, independently of other hyphens,
        // directional isolates, or a digit at the start of the following compound part.
        if placed.ends_with('-') {
            placed.push_str(&part);
            if expected.starts_with(&placed) {
                continue;
            }
        }
        return Some(expected.chars().count().max(1));
    }
    (placed != expected).then(|| expected.chars().count().max(1))
}

#[allow(clippy::too_many_arguments)]
pub fn missing_clusters_in_direction(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    lines: &[crate::typefit::PlacedLine],
    size: f32,
    style: &crate::typestyle::TextStyle,
    clean: &RgbImage,
    rendered: &RgbImage,
    rtl_target: bool,
) -> Result<usize> {
    same_geometry(clean.dimensions(), rendered.dimensions())?;
    if let Some(missing) = missing_line_text(target, lines) {
        return Ok(missing);
    }
    let rtl = bidi::should_shape_rtl(target, rtl_target);
    let mut missing = 0;
    for line in lines {
        line.bbox.checked(clean.dimensions())?;
        let shaped = shaper.draw_in_direction(&line.text, size, style, rtl)?;
        let expected_width = shaped.pixels.width()
            + if style.italic {
                (shaped.pixels.height() as f32 * 0.16).ceil() as u32
            } else {
                0
            };
        if line.bbox.width() != expected_width || line.bbox.height() != shaped.pixels.height() {
            missing += shaped.clusters.len().max(1);
            continue;
        }
        for ink in shaped.cluster_ink {
            let present = ink
                .iter()
                .filter(|&&(x, y)| {
                    let italic = if style.italic {
                        crate::typestyle::italic_shift(shaped.pixels.height(), y)
                    } else {
                        0
                    };
                    let (x, y) = (line.bbox.x() + x + italic, line.bbox.y() + y);
                    qachecks::pixel_changed(clean.get_pixel(x, y), rendered.get_pixel(x, y))
                })
                .count();
            if present == 0 || present * 3 < ink.len() {
                missing += 1;
            }
        }
    }
    Ok(missing)
}

/// Checks decoded package rasters in manifest order. Container integrity belongs to the reader.
pub fn check_package(expected: &[RgbImage], decoded: &[RgbImage]) -> QaReport {
    let mut report = QaReport::new();
    if expected.len() != decoded.len() || expected.is_empty() {
        report.add(
            "package-page-count",
            None,
            format!(
                "expected {} pages, package has {}",
                expected.len(),
                decoded.len()
            ),
        );
    }
    for (i, (before, after)) in expected.iter().zip(decoded).enumerate() {
        if before.dimensions() != after.dimensions() {
            report.add(
                "package-page-dimensions",
                None,
                format!("page {} has the wrong dimensions", i + 1),
            );
        } else if before.as_raw() != after.as_raw() {
            report.add(
                "package-image-mismatch",
                None,
                format!("page {} differs from its approved raster", i + 1),
            );
        }
    }
    report
}

#[cfg(test)]
mod coverage_tests {
    use super::*;
    use crate::{
        typefont::Shaper,
        typeset::{self, TextRegion},
    };
    use image::Rgb;

    #[test]
    fn rejects_a_missing_short_line_in_a_rotated_block() -> Result<()> {
        let original = RgbImage::from_pixel(320, 180, Rgb([245; 3]));
        let target = "MIDNIGHT EXPRESS\nA";
        let mut request = TextRegion::new("title", Rect([10, 10, 300, 160]), target);
        request.min_size = 28;
        request.max_size = 28;
        request.style.angle_deg = Some(-5.0);
        let style = request.style.clone();
        let result = typeset::typeset_page(&original, &[request])?;
        let region = &result.regions[0];
        let mut shaper = Shaper::new()?;
        verify_rotated_ink(
            &mut shaper,
            target,
            region,
            &style,
            &original,
            &result.image,
            false,
        )?;

        let mut broken = result.image.clone();
        let split = region.lines[1].bbox.y() - 2;
        for y in split..region.ink_box.bottom() {
            for x in region.ink_box.x()..region.ink_box.right() {
                broken.put_pixel(x, y, *original.get_pixel(x, y));
            }
        }
        assert!(
            verify_rotated_ink(
                &mut shaper,
                target,
                region,
                &style,
                &original,
                &broken,
                false
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn finds_one_missing_leading_digit_when_the_rest_still_has_ink() -> Result<()> {
        let original = RgbImage::from_pixel(220, 100, Rgb([245; 3]));
        let target = "۳ و ۸…";
        let request = TextRegion::new("digit", Rect([10, 10, 200, 80]), target);
        let style = request.style.clone();
        let result = typeset::typeset_page(&original, &[request])?;
        let region = &result.regions[0];
        let mut shaper = Shaper::new()?;
        assert_eq!(
            missing_clusters(
                &mut shaper,
                target,
                &region.lines,
                region.font_size,
                &style,
                &original,
                &result.image
            )?,
            0
        );
        let mut broken = result.image.clone();
        let line = &region.lines[0];
        let shape = shaper.draw(&line.text, region.font_size, style.weight())?;
        for &(x, y) in &shape.cluster_ink[0] {
            broken.put_pixel(line.bbox.x() + x, line.bbox.y() + y, Rgb([245; 3]));
        }
        assert_eq!(
            missing_clusters(
                &mut shaper,
                target,
                &region.lines,
                region.font_size,
                &style,
                &original,
                &broken
            )?,
            1
        );
        Ok(())
    }
}
