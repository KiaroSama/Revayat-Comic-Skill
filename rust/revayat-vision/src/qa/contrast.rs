use super::missing_line_text;
use crate::{Rect, Result, bidi, qachecks, same_geometry};
use image::{GrayImage, RgbImage};

/// WCAG 2.1 relative luminance for an sRGB triple.
fn srgb_luminance(rgb: [u8; 3]) -> f64 {
    let linear = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

/// WCAG 2.1 contrast ratio between two sRGB triples.
pub fn rgb_contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    luminance_contrast(srgb_luminance(a), srgb_luminance(b))
}

fn luminance_contrast(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// Core-stroke WCAG contrast against unchanged surround, avoiding false failures from anti-aliased glyph edges.
pub(super) fn core_stroke_contrast(
    after: &RgbImage,
    changed: &GrayImage,
    alpha: Option<&GrayImage>,
) -> f64 {
    let mut bg = Vec::new();
    let mut fg = Vec::new();
    for (x, y, p) in after.enumerate_pixels() {
        if alpha.is_some_and(|alpha| alpha.get_pixel(x, y)[0] != 255) {
            continue;
        }
        let m = changed.get_pixel(x, y);
        let l = srgb_luminance(p.0);
        if m[0] == 0 {
            bg.push(l);
        } else {
            fg.push(l);
        }
    }
    if bg.is_empty() || fg.len() < 4 {
        return 0.0;
    }
    bg.sort_by(f64::total_cmp);
    let bg_luma = bg[bg.len() / 2];
    fg.sort_by(|a, b| (b - bg_luma).abs().total_cmp(&(a - bg_luma).abs()));
    let core_len = (fg.len() * 3 / 10).max(1);
    let fg_luma = fg[core_len / 2];
    let (hi, lo) = if fg_luma >= bg_luma {
        (fg_luma, bg_luma)
    } else {
        (bg_luma, fg_luma)
    };
    (hi + 0.05) / (lo + 0.05)
}

/// Internal p1-vs-p99 WCAG contrast inside a solid external patch that includes both art and lettering.
pub(super) fn patch_internal_contrast(after: &RgbImage, changed: &GrayImage) -> f64 {
    let mut lumas: Vec<f64> = after
        .pixels()
        .zip(changed.pixels())
        .filter(|(_, m)| m[0] != 0)
        .map(|(p, _)| srgb_luminance(p.0))
        .collect();
    if lumas.len() < 4 {
        return 0.0;
    }
    lumas.sort_by(f64::total_cmp);
    let idx = lumas.len() / 100;
    let lo = lumas[idx];
    let hi = lumas[lumas.len() - 1 - idx];
    (hi + 0.05) / (lo + 0.05)
}

fn native_contrast_waiver(changed: u64, contrasting: u64) -> bool {
    // Match the sample index in core_stroke_contrast: the median of the most
    // contrasting 30% must pass, not just the rotated verifier's 10% minimum.
    changed > 0 && contrasting > (changed * 3 / 10).max(1) / 2
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeContrast {
    /// Core contrast satisfies the clean and rendered-surround thresholds.
    Readable,
    /// Too few core pixels contrast with any adjacent edge of their ink runs.
    LowFinalContrast,
    /// Keep the generic contrast measurement.
    Inconclusive,
}

pub(super) struct Surround {
    bounds: Rect,
    median: Option<f64>,
    readable_at_edge: GrayImage,
}

#[derive(Default)]
pub(super) struct CoreSamples {
    expected: u64,
    changed: u64,
    verified: u64,
    possibly_readable: u64,
}

impl CoreSamples {
    pub(super) fn observe(
        &mut self,
        before: &image::Rgb<u8>,
        after: &image::Rgb<u8>,
        surround: &Surround,
        [x, y]: [u32; 2],
    ) {
        self.expected += 1;
        let changed = qachecks::pixel_changed(before, after);
        self.changed += u64::from(changed);
        let Some(median) = surround.median else {
            // No measured surrounding pixel can establish a negative verdict.
            self.possibly_readable += 1;
            return;
        };
        let core = srgb_luminance(after.0);
        self.verified += u64::from(
            changed
                && luminance_contrast(core, median) >= 3.0
                && luminance_contrast(core, srgb_luminance(before.0)) >= 3.0,
        );
        // Ink that matches the clean source can still be legible in an outline.
        self.possibly_readable += u64::from(
            surround
                .readable_at_edge
                .get_pixel(x - surround.bounds.x(), y - surround.bounds.y())[0]
                != 0,
        );
    }

    pub(super) fn verdict(&self) -> NativeContrast {
        if self.expected == 0 || self.changed * 5 < self.expected * 3 {
            NativeContrast::Inconclusive
        } else if native_contrast_waiver(self.changed, self.verified) {
            NativeContrast::Readable
        } else if !native_contrast_waiver(self.expected, self.possibly_readable) {
            NativeContrast::LowFinalContrast
        } else {
            NativeContrast::Inconclusive
        }
    }
}

pub(super) fn final_surround(
    ink: &GrayImage,
    [ink_x, ink_y]: [u32; 2],
    glyphs: Rect,
    rendered: &RgbImage,
) -> Result<Surround> {
    let sample = glyphs.expand(1, rendered.width(), rendered.height());
    let shape = GrayImage::from_fn(sample.width(), sample.height(), |x, y| {
        let x = sample.x() + x;
        let y = sample.y() + y;
        let is_ink = glyphs.contains(x, y)
            && ink.get_pixel(ink_x + (x - glyphs.x()), ink_y + (y - glyphs.y()))[0] != 0;
        image::Luma([if is_ink { 255 } else { 0 }])
    });
    let expanded = crate::masks::morphology(&shape, 1, false)?;
    // The ring touches the whole shaped glyph, including its antialiasing.
    let mut surroundings: Vec<_> = shape
        .enumerate_pixels()
        .filter(|&(x, y, p)| p[0] == 0 && expanded.get_pixel(x, y)[0] != 0)
        .map(|(x, y, _)| srgb_luminance(rendered.get_pixel(sample.x() + x, sample.y() + y).0))
        .collect();
    let midpoint = surroundings.len() / 2;
    let median = (!surroundings.is_empty()).then(|| {
        *surroundings
            .select_nth_unstable_by(midpoint, f64::total_cmp)
            .1
    });
    // Scan from both corners. Every core sees the nearest non-ink pixel at
    // each end of its horizontal and vertical runs. A single bright speck
    // cannot supply contrast for unrelated glyphs elsewhere on the line.
    let mut readable_at_edge = GrayImage::new(sample.width(), sample.height());
    for reverse in [false, true] {
        let mut vertical = vec![None; sample.width() as usize];
        for row in 0..sample.height() {
            let y = if reverse {
                sample.height() - 1 - row
            } else {
                row
            };
            let mut horizontal = None;
            for column in 0..sample.width() {
                let x = if reverse {
                    sample.width() - 1 - column
                } else {
                    column
                };
                let previous = &mut vertical[x as usize];
                if shape.get_pixel(x, y)[0] == 0 {
                    horizontal = (expanded.get_pixel(x, y)[0] != 0).then(|| {
                        srgb_luminance(rendered.get_pixel(sample.x() + x, sample.y() + y).0)
                    });
                    *previous = horizontal;
                } else if readable_at_edge.get_pixel(x, y)[0] == 0 {
                    let core = srgb_luminance(rendered.get_pixel(sample.x() + x, sample.y() + y).0);
                    if [horizontal, *previous]
                        .into_iter()
                        .flatten()
                        .any(|edge| luminance_contrast(core, edge) >= 3.0)
                    {
                        readable_at_edge.put_pixel(x, y, image::Luma([255]));
                    }
                }
            }
        }
    }
    Ok(Surround {
        bounds: sample,
        median,
        readable_at_edge,
    })
}

/// Checks the actual unrotated glyph cores against the clean and final surroundings.
/// Callers must also verify the font receipt and complete cluster coverage.
pub fn native_core_contrast_in_direction(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    lines: &[crate::typefit::PlacedLine],
    size: f32,
    style: &crate::typestyle::TextStyle,
    (clean, rendered): (&RgbImage, &RgbImage),
    rtl_target: bool,
) -> Result<bool> {
    Ok(native_contrast_in_direction(
        shaper,
        target,
        lines,
        size,
        style,
        (clean, rendered),
        rtl_target,
    )? == NativeContrast::Readable)
}

/// Measures actual unrotated glyph contrast after the caller verifies cluster coverage.
pub fn native_contrast_in_direction(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    lines: &[crate::typefit::PlacedLine],
    size: f32,
    style: &crate::typestyle::TextStyle,
    (clean, rendered): (&RgbImage, &RgbImage),
    rtl_target: bool,
) -> Result<NativeContrast> {
    same_geometry(clean.dimensions(), rendered.dimensions())?;
    if missing_line_text(target, lines).is_some() {
        return Ok(NativeContrast::Inconclusive);
    }
    let rtl = bidi::should_shape_rtl(target, rtl_target);
    let mut samples = CoreSamples::default();
    for line in lines {
        line.bbox.checked(clean.dimensions())?;
        let shaped = shaper.draw_in_direction(&line.text, size, style, rtl)?;
        let ink = if style.italic {
            crate::typestyle::italicize(&shaped.pixels)
        } else {
            shaped.pixels
        };
        if ink.dimensions() != (line.bbox.width(), line.bbox.height()) {
            return Ok(NativeContrast::Inconclusive);
        }
        let surround = final_surround(&ink, [0, 0], line.bbox, rendered)?;
        for (x, y, _) in ink.enumerate_pixels().filter(|(_, _, p)| p[0] >= 64) {
            let x = line.bbox.x() + x;
            let y = line.bbox.y() + y;
            let before = clean.get_pixel(x, y);
            let after = rendered.get_pixel(x, y);
            samples.observe(before, after, &surround, [x, y]);
        }
    }
    Ok(samples.verdict())
}

/// Sample a tight, unchanged surround when the ink box has no background pixels.
pub(super) fn tight_surround_contrast(
    before: &RgbImage,
    after: &RgbImage,
    ink: Rect,
    alpha: Option<&GrayImage>,
) -> f64 {
    let ring = ink.expand(2, after.width(), after.height());
    let [cx, cy] = ink.center();
    let backing = before.get_pixel(cx, cy).0;
    let mut background = Vec::new();
    for y in ring.y()..ring.bottom() {
        for x in ring.x()..ring.right() {
            if !ink.contains(x, y) && alpha.is_none_or(|alpha| alpha.get_pixel(x, y)[0] == 255) {
                let final_pixel = after.get_pixel(x, y);
                // A changed ring may contain the next glyph's strokes.
                if qachecks::pixel_changed(before.get_pixel(x, y), final_pixel) {
                    return 0.0;
                }
                if final_pixel
                    .0
                    .into_iter()
                    .zip(backing)
                    .all(|(a, b)| a.abs_diff(b) <= 12)
                {
                    background.push(srgb_luminance(final_pixel.0));
                }
            }
        }
    }
    if background.len() < 4 {
        return 0.0;
    }
    background.sort_by(f64::total_cmp);
    let low = background[background.len() / 4];
    let high = background[background.len() * 3 / 4];
    // Mixed artwork is not evidence of a uniform local surround.
    if high - low > 0.08 {
        return 0.0;
    }
    let mut contrast = f64::INFINITY;
    for y in ink.y()..ink.bottom() {
        for x in ink.x()..ink.right() {
            let value = srgb_luminance(after.get_pixel(x, y).0);
            contrast =
                contrast.min(luminance_contrast(value, low).min(luminance_contrast(value, high)));
        }
    }
    contrast
}

#[test]
fn tiny_contrast_contract() {
    let paper = RgbImage::from_pixel(12, 12, image::Rgb([245; 3]));
    let dot = Rect([0, 0, 2, 2]);
    let mut ink = paper.clone();
    for y in 0..2 {
        for x in 0..2 {
            ink.put_pixel(x, y, image::Rgb([20; 3]));
        }
    }
    assert!(tight_surround_contrast(&paper, &ink, dot, None) >= 3.0);
    let alpha = GrayImage::new(12, 12);
    assert_eq!(
        tight_surround_contrast(&paper, &ink, dot, Some(&alpha)),
        0.0
    );
    ink.put_pixel(2, 2, image::Rgb([20; 3]));
    assert_eq!(tight_surround_contrast(&paper, &ink, dot, None), 0.0);
    let low = RgbImage::from_pixel(12, 12, image::Rgb([233; 3]));
    assert!(tight_surround_contrast(&low, &low, dot, None) < 3.0);
}
