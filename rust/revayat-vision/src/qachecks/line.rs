use crate::{Result, VisionError, luminance, same_geometry};
use image::RgbImage;
use serde::{Deserialize, Serialize};

const SEARCH: i32 = 6;
const BACKGROUND_SEARCH: i32 = 20;
const ANCHOR_SAMPLES: usize = 5;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoredLine {
    pub start: [u32; 2],
    pub end: [u32; 2],
    #[serde(default)]
    pub light: bool,
    #[serde(default = "default_tolerance")]
    pub tolerance_px: f64,
}

fn default_tolerance() -> f64 {
    2.0
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct LineContinuity {
    pub source_anchors: bool,
    pub samples: usize,
    pub outside_tolerance: usize,
    pub longest_gap: usize,
    pub maximum_offset_px: f64,
}

impl LineContinuity {
    pub fn passes(self) -> bool {
        self.source_anchors && self.longest_gap <= 2 && self.outside_tolerance * 20 <= self.samples
    }
}

fn section(page: &RgbImage, point: [f64; 2], normal: [f64; 2], light: bool) -> Option<f64> {
    let tone = |d: i32| {
        let x = point[0] + f64::from(d) * normal[0];
        let y = point[1] + f64::from(d) * normal[1];
        if x < 0.0
            || x >= f64::from(page.width() - 1)
            || y < 0.0
            || y >= f64::from(page.height() - 1)
        {
            return None;
        }
        let (ix, iy) = (x.floor() as u32, y.floor() as u32);
        let luma = |sx, sy| f64::from(luminance(page.get_pixel(sx, sy)));
        let top = luma(ix, iy) * (1.0 - x.fract()) + luma(ix + 1, iy) * x.fract();
        let bottom = luma(ix, iy + 1) * (1.0 - x.fract()) + luma(ix + 1, iy + 1) * x.fract();
        let value = top * (1.0 - y.fract()) + bottom * y.fract();
        Some(if light { 255.0 - value } else { value })
    };

    let mut profile = [0.0; (2 * BACKGROUND_SEARCH + 1) as usize];
    for (index, d) in (-BACKGROUND_SEARCH..=BACKGROUND_SEARCH).enumerate() {
        profile[index] = tone(d)?;
    }

    // Sample both sides so a broad stroke still has a measurable paper reference.
    let center = BACKGROUND_SEARCH as usize;
    let paper = [
        profile[..center].iter().copied().fold(0.0, f64::max),
        profile[center + 1..].iter().copied().fold(0.0, f64::max),
    ]
    .into_iter()
    .sum::<f64>()
        * 0.5;
    let mut nearest = f64::INFINITY;
    let mut index = 1;
    while index + 1 < profile.len() {
        let start = index;
        let ink = profile[index];
        while index + 1 < profile.len() && (profile[index + 1] - ink).abs() <= 0.5 {
            index += 1;
        }
        let end = index;
        index += 1;
        if end + 1 >= profile.len() || ink > paper - 18.0 {
            continue;
        }
        let left = profile[start - 1];
        let right = profile[end + 1];
        if left <= ink || right <= ink {
            continue;
        }
        let offset = (start + end) as f64 * 0.5 - f64::from(BACKGROUND_SEARCH);
        let adjustment = if start == end {
            (0.5 * (left - right) / (left + right - 2.0 * ink)).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let distance = (offset + adjustment).abs();
        if distance <= f64::from(SEARCH) {
            nearest = nearest.min(distance);
        }
    }
    nearest.is_finite().then_some(nearest)
}

/// Compare a cleaned straight stroke to a segment with both endpoints on visible source ink.
pub fn check_restored_line(
    original: &RgbImage,
    cleaned: &RgbImage,
    line: RestoredLine,
) -> Result<LineContinuity> {
    same_geometry(original.dimensions(), cleaned.dimensions())?;
    if ![line.start, line.end]
        .into_iter()
        .all(|[x, y]| x < original.width() && y < original.height())
        || !(0.5..=4.0).contains(&line.tolerance_px)
    {
        return Err(VisionError::invalid(
            "invalid restored line coordinates or tolerance",
        ));
    }
    let origin = line.start.map(f64::from);
    let dx = f64::from(line.end[0]) - origin[0];
    let dy = f64::from(line.end[1]) - origin[1];
    let length = dx.hypot(dy);
    if length < 16.0 {
        return Err(VisionError::invalid(
            "a restored line must span at least 16 pixels",
        ));
    }
    let normal = [-dy / length, dx / length];
    let steps = length.ceil() as usize;
    let point = |i| {
        let t = i as f64 / steps as f64;
        [origin[0] + dx * t, origin[1] + dy * t]
    };
    let reference = |index| {
        section(original, point(index), normal, line.light)
            .is_some_and(|offset| offset <= line.tolerance_px)
    };
    let source_anchors = (0..ANCHOR_SAMPLES).filter(|&i| reference(i)).count() >= 3
        && (steps + 1 - ANCHOR_SAMPLES..=steps)
            .filter(|&i| reference(i))
            .count()
            >= 3;
    let mut report = LineContinuity {
        source_anchors,
        samples: steps + 1,
        outside_tolerance: 0,
        longest_gap: 0,
        maximum_offset_px: 0.0,
    };
    let mut gap = 0;
    for i in 0..=steps {
        if let Some(offset) = section(cleaned, point(i), normal, line.light) {
            report.maximum_offset_px = report.maximum_offset_px.max(offset);
            if offset <= line.tolerance_px {
                gap = 0;
                continue;
            }
        }
        gap += 1;
        report.outside_tolerance += 1;
        report.longest_gap = report.longest_gap.max(gap);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn line_qa_detects_a_bent_strip_and_a_gap() -> Result<()> {
        let original = RgbImage::from_fn(160, 64, |x, y| {
            let ink = y == 28 && !(45..115).contains(&x);
            Rgb([if ink { 50 } else { 216 }; 3])
        });
        let restored = |middle: u32| {
            RgbImage::from_fn(160, 64, |x, y| {
                let row = if (45..115).contains(&x) { middle } else { 28 };
                Rgb([if y == row { 50 } else { 216 }; 3])
            })
        };
        let line = RestoredLine {
            start: [22, 28],
            end: [137, 28],
            light: false,
            tolerance_px: 2.0,
        };
        assert!(check_restored_line(&original, &restored(28), line)?.passes());
        assert!(!check_restored_line(&original, &restored(32), line)?.passes());
        assert!(!check_restored_line(&original, &original, line)?.passes());
        assert!(
            !check_restored_line(
                &restored(32),
                &restored(28),
                RestoredLine {
                    start: [50, 28],
                    end: [109, 28],
                    ..line
                }
            )?
            .source_anchors
        );
        Ok(())
    }

    #[test]
    fn line_qa_measures_wide_strokes_and_ignores_darker_parallel_ink() -> Result<()> {
        let wide = RgbImage::from_fn(160, 80, |_, y| {
            Rgb([if (30..=46).contains(&y) { 80 } else { 216 }; 3])
        });
        let adjacent = RgbImage::from_fn(160, 80, |_, y| {
            Rgb([match y {
                38 => 80,
                42 => 0,
                _ => 216,
            }; 3])
        });
        let line = RestoredLine {
            start: [22, 38],
            end: [137, 38],
            light: false,
            tolerance_px: 2.0,
        };
        assert!(check_restored_line(&wide, &wide, line)?.passes());
        assert!(check_restored_line(&adjacent, &adjacent, line)?.passes());
        Ok(())
    }
}
