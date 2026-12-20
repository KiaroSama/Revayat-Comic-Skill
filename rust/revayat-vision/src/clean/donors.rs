use super::*;

const COMPACT_REPAIR_SIDE: u32 = 220;

pub(super) fn local_ring_fill(
    page: &RgbImage,
    mask: &RegionMask,
    crop: &RgbImage,
    allowed: Option<&GrayImage>,
) -> Result<Option<(RgbImage, CleanStrategy)>> {
    match TexturedRingEligibility::classify(page, mask, allowed) {
        TexturedRingEligibility::Paper(color) => Ok(Some((
            flat_fill(crop, &mask.pixels, color),
            CleanStrategy::Flat,
        ))),
        TexturedRingEligibility::Screentone => Ok(Some((
            textured_fill(page, mask, crop, allowed)?,
            CleanStrategy::Inpaint,
        ))),
        TexturedRingEligibility::Other => Ok(None),
    }
}

fn textured_fill(
    page: &RgbImage,
    mask: &RegionMask,
    crop: &RgbImage,
    allowed: Option<&GrayImage>,
) -> Result<RgbImage> {
    let b = mask.bounds;
    let outer = if allowed.is_none() {
        b.expand(14, page.width(), page.height())
    } else {
        b
    };
    let (dx, dy) = (b.x() - outer.x(), b.y() - outer.y());
    let padded;
    let padded_mask;
    let (rgb, erase) = if outer == b {
        (crop, &mask.pixels)
    } else {
        padded = imageops::crop_imm(page, outer.x(), outer.y(), outer.width(), outer.height())
            .to_image();
        padded_mask = GrayImage::from_fn(outer.width(), outer.height(), |x, y| {
            if b.contains(x + outer.x(), y + outer.y()) {
                *mask.pixels.get_pixel(x - dx, y - dy)
            } else {
                Luma([0])
            }
        });
        (&padded, &padded_mask)
    };
    let (w, h) = (i128::from(rgb.width()), i128::from(rgb.height()));
    let pixels = cleancore_rs::port::inpaint_textured_ring_rgb_with_donors(
        Some(rgb.as_raw()),
        Some(erase.as_raw()),
        allowed.map(|pixels| pixels.as_raw().as_slice()),
        w,
        h,
    )
    .map_err(VisionError::kernel)?;
    let image = RgbImage::from_raw(rgb.width(), rgb.height(), pixels)
        .ok_or_else(|| VisionError::invalid("invalid textured inpaint buffer"))?;
    Ok(imageops::crop_imm(&image, dx, dy, b.width(), b.height()).to_image())
}

enum TexturedRingEligibility {
    Paper(Rgb<u8>),
    Screentone,
    Other,
}

fn ring_side(x: u32, y: u32, ink: Rect) -> Option<usize> {
    if y < ink.y() {
        Some(0)
    } else if y >= ink.bottom() {
        Some(1)
    } else if x < ink.x() {
        Some(2)
    } else if x >= ink.right() {
        Some(3)
    } else {
        None
    }
}

impl TexturedRingEligibility {
    fn classify(page: &RgbImage, mask: &RegionMask, allowed: Option<&GrayImage>) -> Self {
        let b = mask.bounds;
        let Some(ink) = crate::mask_bounds(&mask.pixels) else {
            return Self::Other;
        };
        let outer = if allowed.is_some() {
            b
        } else {
            b.expand(6, page.width(), page.height())
        };
        let ink = Rect([
            ink.x() + b.x() - outer.x(),
            ink.y() + b.y() - outer.y(),
            ink.width(),
            ink.height(),
        ]);
        let offset = (b.x() - outer.x(), b.y() - outer.y());
        let mut distances = GrayImage::new(outer.width(), outer.height());
        imageops::replace(
            &mut distances,
            &mask.pixels,
            i64::from(offset.0),
            i64::from(offset.1),
        );
        let distances = distance_transform(&distances, Norm::LInf);
        let sample = |x, y| {
            if x >= outer.width() || y >= outer.height() {
                return None;
            }
            let distance = distances.get_pixel(x, y)[0];
            ((2..=6).contains(&distance) && allowed.is_none_or(|m| m.get_pixel(x, y)[0] != 0))
                .then(|| (page.get_pixel(x + outer.x(), y + outer.y()), distance))
        };
        let positions =
            || (0..outer.height()).flat_map(|y| (0..outer.width()).map(move |x| (x, y)));
        let mut tones = [0; 256];
        let mut count = 0;
        for (x, y) in positions() {
            if let Some((pixel, _)) = sample(x, y) {
                count += 1;
                tones[usize::from(luminance(pixel))] += 1;
            }
        }
        if count < 24 {
            return Self::Other;
        }
        let tone = median(tones, count);
        let flat = tones
            [usize::from(tone.saturating_sub(12))..=usize::from(tone.saturating_add(12))]
            .iter()
            .sum::<u64>();
        let mut pairs = [0; 4];
        let mut edges = [[0; 2]; 4];
        let mut side_sum = [0_u64; 4];
        let mut side_count = [0_u64; 4];
        let mut near = 0;
        let mut paper = 0;
        let mut colors = [[0; 256]; 3];
        for (x, y) in positions() {
            let Some((pixel, distance)) = sample(x, y) else {
                continue;
            };
            let value = luminance(pixel);
            if distance <= 5 {
                near += 1;
                if value.abs_diff(tone) <= 12 {
                    paper += 1;
                    for (channel, value) in colors.iter_mut().zip(pixel.0) {
                        channel[usize::from(value)] += 1;
                    }
                }
            }
            let Some(side) = ring_side(x, y, ink) else {
                continue;
            };
            side_sum[side] += u64::from(value);
            side_count[side] += 1;
            for (axis, (nx, ny)) in [(x + 1, y), (x, y + 1)].into_iter().enumerate() {
                if ring_side(nx, ny, ink) == Some(side)
                    && let Some((pixel, _)) = sample(nx, ny)
                {
                    pairs[side] += 1_u64;
                    let neighbor = luminance(pixel);
                    if value.abs_diff(neighbor) >= 20
                        && (value.abs_diff(tone) > 12 || neighbor.abs_diff(tone) > 12)
                    {
                        edges[side][axis] += 1;
                    }
                }
            }
        }
        let sides = edges
            .iter()
            .zip(pairs)
            .filter(|&(&[horizontal, vertical], pairs)| {
                horizontal >= 2 && vertical >= 2 && (horizontal + vertical) * 10 >= pairs
            })
            .count();
        // Clipped or restricted rings can leave individual sides without samples.
        let side_means: Vec<u64> = side_sum
            .into_iter()
            .zip(side_count)
            .filter_map(|(sum, count)| sum.checked_div(count))
            .collect();
        let side_uniform = side_means
            .iter()
            .max()
            .zip(side_means.iter().min())
            .is_some_and(|(&hi, &lo)| hi.saturating_sub(lo) <= 28);
        let wide = b.width().max(b.height()) > COMPACT_REPAIR_SIDE;
        let edge_count = edges.into_iter().flatten().sum::<u64>();
        // Sparse dots can cover only 10% of the paper. Demand stronger distribution on a flat median.
        let density = if flat * 100 >= count * 62 { 8 } else { 9 };
        if ((!wide && sides >= 3) || (wide && sides == 4 && side_uniform))
            && edge_count * density >= pairs.into_iter().sum::<u64>()
        {
            return Self::Screentone;
        }
        if !(26..230).contains(&tone) && near >= 24 && paper * 10 >= near * 9 {
            let color = colors.map(|channel| median(channel, paper));
            let matches = positions()
                .filter_map(|(x, y)| sample(x, y))
                .filter(|(pixel, distance)| {
                    *distance <= 5 && pixel.0.iter().zip(color).all(|(&a, b)| a.abs_diff(b) <= 12)
                })
                .count() as u64;
            if matches * 10 >= near * 9 {
                return Self::Paper(Rgb(color));
            }
        }
        Self::Other
    }
}

// Reconstruct consistent colors across an art edge or a smooth gradient.
pub(super) fn continue_art_edges(crop: &RgbImage, mask: &GrayImage, paint: &mut RgbImage) {
    let (w, h) = crop.dimensions();
    let transposed = h > w;
    let (width, height) = if transposed { (h, w) } else { (w, h) };
    let point = |x, y| if transposed { (y, x) } else { (x, y) };
    let active = |x, y| {
        let (x, y) = point(x, y);
        mask.get_pixel(x, y)[0] != 0
    };
    let color = |x, y| {
        let (x, y) = point(x, y);
        *crop.get_pixel(x, y)
    };
    let supported = |a: (u32, u32), b: (u32, u32)| {
        a != b && !active(b.0, b.1) && color_delta(color(a.0, a.1), color(b.0, b.1)) <= 12
    };
    // Each short-axis row remembers its current long-axis ink run.
    let mut runs = vec![(0u32, 0u32); height as usize];
    for x in 1..width.saturating_sub(1) {
        let mut y = 1;
        while y + 1 < height {
            if active(x, y - 1) || !active(x, y) {
                y += 1;
                continue;
            }
            let start = y;
            while y < height && active(x, y) {
                y += 1;
            }
            if y == height {
                continue;
            }
            let (top, bottom) = (color(x, start - 1), color(x, y));
            let vertical = color_delta(top, bottom);
            let vertical_support = supported((x, start - 1), (x, start.saturating_sub(2)))
                && supported((x, y), (x, (y + 1).min(height - 1)));
            for i in start..y {
                let run = &mut runs[i as usize];
                if x >= run.1 {
                    let mut left = x;
                    let mut right = x + 1;
                    while left > 0 && active(left - 1, i) {
                        left -= 1;
                    }
                    while right < width && active(right, i) {
                        right += 1;
                    }
                    *run = (left, right);
                }
                let (left, right) = *run;
                // shortcut: long runs use diffusion, revisit when surface continuity can be verified.
                if left == 0
                    || right == width
                    || (right - left).max(y - start) > COMPACT_REPAIR_SIDE
                {
                    continue;
                }
                let (a, b) = (color(left - 1, i), color(right, i));
                let horizontal = color_delta(a, b);
                let horizontal_support = supported((left - 1, i), (left.saturating_sub(2), i))
                    && supported((right, i), ((right + 1).min(width - 1), i));
                let across = interpolate(a, b, x - left + 1, right - left + 1);
                let down = interpolate(top, bottom, i - start + 1, y - start + 1);
                let replacement = if horizontal <= 8 && vertical >= 36 && horizontal_support {
                    Some(across)
                } else if vertical <= 8 && horizontal >= 36 && vertical_support {
                    Some(down)
                } else if horizontal_support && vertical_support && color_delta(across, down) <= 8 {
                    Some(interpolate(across, down, 1, 2))
                } else {
                    None
                };
                if let Some(replacement) = replacement {
                    let (x, y) = point(x, i);
                    paint.put_pixel(x, y, replacement);
                }
            }
        }
    }
}

fn color_delta(a: Rgb<u8>, b: Rgb<u8>) -> u8 {
    a.0.into_iter()
        .zip(b.0)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0)
}

fn interpolate(a: Rgb<u8>, b: Rgb<u8>, offset: u32, span: u32) -> Rgb<u8> {
    let (offset, span) = (u64::from(offset), u64::from(span));
    Rgb(std::array::from_fn(|c| {
        ((u64::from(a[c]) * (span - offset) + u64::from(b[c]) * offset + span / 2) / span) as u8
    }))
}
