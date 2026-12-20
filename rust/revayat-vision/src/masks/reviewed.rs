//! A reviewer may trace a conservative inner boundary for open or textured balloons.
use super::{Balloon, RegionMask};
use crate::{Rect, Result, VisionError};
use image::{GrayImage, Luma};
use imageproc::{drawing::draw_polygon_mut, point::Point};

type Vertex = [u32; 2];
type Octagon = [Vertex; 8];

fn side(a: Vertex, b: Vertex, p: Vertex) -> i128 {
    let dx = |q: Vertex| i128::from(q[0]) - i128::from(a[0]);
    let dy = |q: Vertex| i128::from(q[1]) - i128::from(a[1]);
    dx(b) * dy(p) - dy(b) * dx(p)
}

impl Balloon {
    /// Points use clockwise order in page coordinates, with y increasing downwards.
    pub fn reviewed(text_bounds: Rect, points: Octagon, dark: bool) -> Result<Self> {
        for (i, &a) in points.iter().enumerate() {
            let j = (i + 1) % points.len();
            if points
                .iter()
                .enumerate()
                .any(|(k, &p)| k != i && k != j && side(a, points[j], p) <= 0)
            {
                return Err(VisionError::invalid(
                    "reviewed paper requires eight clockwise convex vertices",
                ));
            }
        }
        let bounds = points
            .into_iter()
            .map(|[x, y]| Rect([x, y, 1, 1]))
            .reduce(Rect::union)
            .unwrap();
        bounds.checked((u32::MAX, u32::MAX))?;
        if bounds.width().min(bounds.height()) < 8
            || bounds.area() > 16_777_216
            || bounds.area() > text_bounds.area().saturating_mul(16)
            || points.iter().any(|&[x, y]| !bounds.contains(x, y))
        {
            return Err(VisionError::invalid("invalid reviewed paper extent"));
        }
        Ok(Self {
            bounds,
            text_bounds,
            dark,
            reviewed_points: Some(points),
            sampling: None,
        })
    }
}

pub(super) fn paper(
    balloon: Balloon,
    points: Octagon,
    luma: impl Fn(u32, u32) -> u8,
) -> Result<RegionMask> {
    let b = balloon.bounds;
    let text = balloon.text_bounds;
    if Balloon::reviewed(text, points, balloon.dark)?.bounds != b {
        return Err(VisionError::invalid("stale reviewed paper"));
    }
    let mut pixels = GrayImage::new(b.width(), b.height());
    let vertices = points.map(|[x, y]| Point::new((x - b.x()) as i32, (y - b.y()) as i32));
    draw_polygon_mut(&mut pixels, &vertices, Luma([255]));
    let [cx, cy] = text.center();
    let (mut total, mut overlap, mut light) = (0u64, 0u64, 0u64);
    for (x, y, p) in pixels.enumerate_pixels() {
        if p[0] == 0 {
            continue;
        }
        let (x, y) = (x + b.x(), y + b.y());
        total += 1;
        overlap += u64::from(text.contains(x, y));
        let value = luma(x, y);
        light += u64::from((if balloon.dark { 255 - value } else { value }) >= 160);
    }
    if !b.contains(cx, cy)
        || pixels.get_pixel(cx - b.x(), cy - b.y())[0] == 0
        || overlap * 4 < text.area().saturating_mul(3)
        || light * 2 < total
    {
        return Err(VisionError::invalid(
            "reviewed interior misses lettering or lacks paper",
        ));
    }
    Ok(RegionMask { bounds: b, pixels })
}
