use super::{Balloon, RegionMask, inset_balloon, seeded_interior};
use crate::{Rect, Result, VisionError, luminance, mask_bounds};
use image::{GrayImage, RgbImage, imageops};
use serde::{Deserialize, Serialize};

/// The original search window and panel clip, used to rederive paper from the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalloonSampling {
    window: Rect,
    panel: Option<Rect>,
}

/// Resolve a saved contour seed or find an enclosure near the worksheet box.
pub fn resolve_balloon(
    page: &RgbImage,
    text: Rect,
    saved: Option<Balloon>,
    panel: Option<Rect>,
    dark: bool,
) -> Result<Option<Balloon>> {
    Ok(
        resolve_balloon_paper(page.dimensions(), text, saved, panel, dark, |x, y| {
            luminance(page.get_pixel(x, y))
        })?
        .map(|(balloon, _)| balloon),
    )
}

/// Resolve and retain the paper component so geometry and erase masks can reuse it.
pub fn resolve_balloon_with_interior(
    luma: &GrayImage,
    text: Rect,
    saved: Option<Balloon>,
    panel: Option<Rect>,
    dark: bool,
) -> Result<Option<(Balloon, RegionMask)>> {
    resolve_balloon_paper(luma.dimensions(), text, saved, panel, dark, |x, y| {
        luma.get_pixel(x, y)[0]
    })
}

fn resolve_balloon_paper(
    size: (u32, u32),
    text: Rect,
    saved: Option<Balloon>,
    panel: Option<Rect>,
    dark: bool,
    luma: impl Fn(u32, u32) -> u8,
) -> Result<Option<(Balloon, RegionMask)>> {
    text.checked(size)?;
    let clip = panel.unwrap_or(Rect([0, 0, size.0, size.1]));
    clip.checked(size)?;
    if let Some(b) = saved
        && b.reviewed_points.is_some()
    {
        if b.text_bounds != text || b.dark != dark || b.bounds.intersection(clip) != Some(b.bounds)
        {
            return Err(VisionError::invalid(
                "reviewed paper no longer matches the region or panel",
            ));
        }
        let (paper, _) = seeded_interior(b, Some(clip), luma)?;
        return Ok(Some((b, paper)));
    }
    let Some(seed) = clip.intersection(text) else {
        return Ok(None);
    };
    if let Some(b) = saved
        && b.text_bounds == seed
        && b.dark == dark
        && b.sampling.is_some_and(|sampling| sampling.panel == panel)
        && let Some((paper, _)) = replay(b, size, &luma)?
    {
        return Ok(Some((b, paper)));
    }

    let mut used = None;
    if let Some(saved) = saved
        && let Some(bounds) = saved.bounds.checked(size)?.intersection(clip)
        && bounds
            .intersection(seed)
            .is_some_and(|overlap| overlap.area() * 3 >= seed.area())
    {
        // A previous window is a search hint. The source must still validate the paper.
        let candidate = probe(bounds, seed, dark, panel);
        let (paper, open) = seeded_interior(candidate, Some(clip), &luma)?;
        if (!open || panel.is_some())
            && resolved_paper_bounds(&paper, seed, clip).is_some()
            && has_interior(&paper)?
        {
            return Ok(Some((candidate, paper)));
        }
        used = Some(bounds);
    }
    let pad = seed.width().max(seed.height()).max(32);
    let window = |pad| {
        seed.expand(pad, size.0, size.1)
            .intersection(clip)
            .unwrap_or(clip)
    };
    let nearby = window(pad);
    for bounds in [nearby, window(pad.saturating_mul(2)), clip] {
        if used.replace(bounds) == Some(bounds) {
            continue;
        }
        let candidate = probe(bounds, seed, dark, panel);
        let (inside, open) = seeded_interior(candidate, Some(clip), &luma)?;
        if open && panel.is_none() {
            continue;
        }
        let Some(tight) = resolved_paper_bounds(&inside, seed, clip) else {
            continue;
        };
        let bounds = trim_bounds(tight, size, clip);
        let paper = restrict(inside, bounds);
        if has_interior(&paper)? {
            // Recovery without a saved detector hint must reproduce its sampling
            // window, but a clipped tail can change the flood or its open edge.
            if bounds != candidate.bounds {
                let compact = probe(bounds, seed, dark, panel);
                let (check, compact_open) = seeded_interior(compact, Some(clip), &luma)?;
                if compact_open == open
                    && check.bounds == paper.bounds
                    && check.pixels == paper.pixels
                {
                    return Ok(Some((compact, paper)));
                }
            }
            return Ok(Some((
                Balloon {
                    bounds,
                    ..candidate
                },
                paper,
            )));
        }
    }
    Ok(None)
}

fn probe(bounds: Rect, text_bounds: Rect, dark: bool, panel: Option<Rect>) -> Balloon {
    Balloon {
        bounds,
        text_bounds,
        dark,
        reviewed_points: None,
        sampling: Some(BalloonSampling {
            window: bounds,
            panel,
        }),
    }
}

pub(super) fn replay(
    balloon: Balloon,
    size: (u32, u32),
    luma: impl Fn(u32, u32) -> u8,
) -> Result<Option<(RegionMask, bool)>> {
    let Some(sampling) = balloon.sampling else {
        return Ok(None);
    };
    let clip = sampling.panel.unwrap_or(Rect([0, 0, size.0, size.1]));
    if clip.checked(size).is_err()
        || sampling.window.checked(size).is_err()
        || clip.intersection(sampling.window) != Some(sampling.window)
        || clip.intersection(balloon.bounds) != Some(balloon.bounds)
        || clip.intersection(balloon.text_bounds) != Some(balloon.text_bounds)
    {
        return Ok(None);
    }
    let probe = Balloon {
        bounds: sampling.window,
        ..balloon
    };
    let (paper, open) = seeded_interior(probe, Some(clip), luma)?;
    let Some(tight) = resolved_paper_bounds(&paper, balloon.text_bounds, clip) else {
        return Ok(None);
    };
    if (open && sampling.panel.is_none())
        || (balloon.bounds != sampling.window && balloon.bounds != trim_bounds(tight, size, clip))
    {
        return Ok(None);
    }
    let paper = restrict(paper, balloon.bounds);
    Ok(has_interior(&paper)?.then_some((paper, open)))
}

fn has_interior(paper: &RegionMask) -> Result<bool> {
    Ok(inset_balloon(paper, 1)?.pixels.iter().any(|&p| p != 0))
}

fn trim_bounds(tight: Rect, size: (u32, u32), clip: Rect) -> Rect {
    tight
        .expand(2, size.0, size.1)
        .intersection(clip)
        .unwrap_or(tight)
}

fn restrict(paper: RegionMask, bounds: Rect) -> RegionMask {
    if paper.bounds == bounds {
        return paper;
    }
    let mut pixels = GrayImage::new(bounds.width(), bounds.height());
    if let Some(common) = paper.bounds.intersection(bounds) {
        let crop = imageops::crop_imm(
            &paper.pixels,
            common.x() - paper.bounds.x(),
            common.y() - paper.bounds.y(),
            common.width(),
            common.height(),
        );
        imageops::replace(
            &mut pixels,
            &*crop,
            i64::from(common.x() - bounds.x()),
            i64::from(common.y() - bounds.y()),
        );
    }
    RegionMask { bounds, pixels }
}

fn resolved_paper_bounds(paper: &RegionMask, seed: Rect, clip: Rect) -> Option<Rect> {
    let tight = mask_bounds(&paper.pixels)?;
    let tight = Rect([
        tight.x() + paper.bounds.x(),
        tight.y() + paper.bounds.y(),
        tight.width(),
        tight.height(),
    ]);
    let area = paper.pixels.iter().filter(|&&p| p != 0).count() as u64;
    (tight.width().min(tight.height()) >= 8
        && area * 10 <= clip.area() * 8
        && tight
            .intersection(seed)
            .is_some_and(|overlap| overlap.area() * 3 >= seed.area()))
    .then_some(tight)
}
