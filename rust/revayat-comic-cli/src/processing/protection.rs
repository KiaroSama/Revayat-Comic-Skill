//! A keep rectangle stays closed except for a specific reviewed gloss.
//! An opening is the intersection of two independently bound native masks.
use super::{lettering::protected_japanese, *};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    reviewer: String,
    text_bounds: Rect,
    source_sha256: String,
    path: String,
    sha256: String,
    gloss_id: String,
    ink_sha256: String,
}

struct Keep {
    id: String,
    gloss_id: String,
    bounds: Rect,
    protected: GrayImage,
}

impl Keep {
    fn protects(&self, x: u32, y: u32) -> bool {
        !self.bounds.contains(x, y)
            || self
                .protected
                .get_pixel(x - self.bounds.x(), y - self.bounds.y())[0]
                != 0
    }
}

#[derive(Default)]
pub(super) struct Preserved {
    rectangles: Vec<Rect>,
    keeps: Vec<Keep>,
}

impl Preserved {
    pub(super) fn read(
        root: &Path,
        page: &PageRecord,
        policy: &str,
        language: Option<&str>,
    ) -> Result<Self> {
        let size = (page.width, page.height);
        let mut out = Self::default();
        let mut budget = MAX_PAGE_PIXELS;
        for region in &page.regions {
            let retained = !region.dropped
                && region.state != Some(regions::RegionState::Dropped)
                && (!editable(region, policy) || protected_japanese(language, region));
            let Some(value) = region.extra.get("reviewed_keep") else {
                if retained {
                    out.rectangles.push(bounds(region)?);
                }
                continue;
            };
            let review: Review = serde_json::from_value(value.clone()).map_err(failed)?;
            let b = bounds(region)?.checked(size).map_err(failed)?;
            let invalid = || {
                failed(format!(
                    "invalid or stale reviewed protection for {}",
                    region.id
                ))
            };
            if !retained
                || !region.keep
                || !region.locked
                || region.erase
                || !region.target_text.trim().is_empty()
                || !protected_japanese(language, region)
                || review.reviewer.trim().is_empty()
                || review.text_bounds != b
                || review.source_sha256 != page.sha256
                || review.path != format!("reviewed-keeps/{}.png", safe_id(&region.id)?)
            {
                return Err(invalid());
            }
            budget = budget.checked_sub(b.area()).ok_or_else(invalid)?;
            let mut protected = binary_mask(root, &review.path, &review.sha256, b)?;
            let mut matches = page.regions.iter().filter(|r| r.id == review.gloss_id);
            let gloss = matches.next().ok_or_else(invalid)?;
            let ink = gloss.extra.get("reviewed_ink").ok_or_else(invalid)?;
            if matches.next().is_some()
                || !editable(gloss, policy)
                || protected_japanese(language, gloss)
                || ink.get("sha256").and_then(Value::as_str) != Some(review.ink_sha256.as_str())
            {
                return Err(invalid());
            }
            let mask = reviewed_ink(root, gloss, size, ink)?;
            let mut released = 0;
            for (x, y, p) in protected.enumerate_pixels_mut() {
                if p[0] != 0 {
                    continue;
                }
                let (x, y) = (x + b.x(), y + b.y());
                if mask.bounds.contains(x, y)
                    && mask
                        .pixels
                        .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
                        != 0
                {
                    released += 1;
                } else {
                    p[0] = 255;
                }
            }
            if released == 0 {
                return Err(invalid());
            }
            out.keeps.push(Keep {
                id: region.id.clone(),
                gloss_id: review.gloss_id,
                bounds: b,
                protected,
            });
        }
        Ok(out)
    }

    /// A page-wide mask already contains the union of individual clipped edits.
    pub(super) fn exclude(&self, mask: &mut masks::RegionMask, editor: Option<&str>) {
        mask.exclude(&self.rectangles);
        for keep in &self.keeps {
            let Some(area) = mask.bounds.intersection(keep.bounds) else {
                continue;
            };
            let other = editor.is_some_and(|id| id != keep.gloss_id);
            for y in area.y()..area.bottom() {
                for x in area.x()..area.right() {
                    if other || keep.protects(x, y) {
                        mask.pixels
                            .put_pixel(x - mask.bounds.x(), y - mask.bounds.y(), Luma([0]));
                    }
                }
            }
        }
    }

    pub(super) fn clip(&self, pixels: GrayImage) -> GrayImage {
        let mut mask = masks::RegionMask {
            bounds: Rect([0, 0, pixels.width(), pixels.height()]),
            pixels,
        };
        self.exclude(&mut mask, None);
        mask.pixels
    }

    pub(super) fn protects(&self, id: &str, x: u32, y: u32) -> bool {
        self.keeps
            .iter()
            .find(|keep| keep.id == id)
            .is_none_or(|keep| keep.protects(x, y))
    }
}
