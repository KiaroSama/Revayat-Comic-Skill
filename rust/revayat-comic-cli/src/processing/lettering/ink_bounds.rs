use super::{GrayImage, Luma, Rect, RegionRecord, Result, RgbImage};
use super::{binary_mask, bounds, failed, ir, json, masks, safe_id};
use serde::Deserialize;
use std::path::Path;

const EVIDENCE: &str = "reviewed_external_ink";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MaskFile {
    path: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    region_id: String,
    text_bounds: Rect,
    target_text_sha256: String,
    source_sha256: String,
    bounds: Rect,
    path: String,
    sha256: String,
    clean_rgb_sha256: String,
    external_rgb_sha256: String,
    reviewer: String,
    background: Option<MaskFile>,
}

struct Authorship {
    ink: masks::RegionMask,
    background: Option<masks::RegionMask>,
}

pub(super) struct Placement {
    region_id: String,
    clipped: Rect,
    dirty: masks::RegionMask,
    changed_bounds: Rect,
    reviewed: Option<Authorship>,
}

fn invalid(detail: impl std::fmt::Display) -> revayat_tools::server::StageError {
    failed(format!("invalid reviewed external ink: {detail}"))
}

fn active(mask: &masks::RegionMask, x: u32, y: u32) -> bool {
    mask.bounds.contains(x, y)
        && mask
            .pixels
            .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
            != 0
}

fn tight(mask: &masks::RegionMask) -> Option<Rect> {
    revayat_vision::mask_bounds(&mask.pixels).map(|rect| {
        Rect([
            mask.bounds.x() + rect.x(),
            mask.bounds.y() + rect.y(),
            rect.width(),
            rect.height(),
        ])
    })
}

fn positioned_pixels(mask: &masks::RegionMask) -> impl Iterator<Item = (u32, u32)> + '_ {
    mask.pixels
        .enumerate_pixels()
        .filter(|(_, _, pixel)| pixel[0] != 0)
        .map(|(x, y, _)| (x + mask.bounds.x(), y + mask.bounds.y()))
}

fn read_mask(root: &Path, file: &MaskFile, bounds: Rect) -> Result<masks::RegionMask> {
    let pixels = binary_mask(root, &file.path, &file.sha256, bounds).map_err(invalid)?;
    if !pixels.iter().any(|&v| v != 0) {
        return Err(invalid("mask must be nonempty"));
    }
    Ok(masks::RegionMask { bounds, pixels })
}

fn rgb_digest(image: &RgbImage, bounds: Rect) -> String {
    let crop = image::imageops::crop_imm(
        image,
        bounds.x(),
        bounds.y(),
        bounds.width(),
        bounds.height(),
    );
    ir::sha256_bytes(crop.to_image().as_raw())
}

impl Evidence {
    fn verify(
        &self,
        root: &Path,
        region: &RegionRecord,
        source_sha256: &str,
        dirty: &masks::RegionMask,
        cleaned: &RgbImage,
        edited: &RgbImage,
    ) -> Result<Authorship> {
        let id = safe_id(&region.id)?;
        if !region.locked
            || self.region_id != id
            || self.text_bounds != bounds(region)?
            || self.target_text_sha256 != ir::sha256_bytes(region.target_text.as_bytes())
            || self.source_sha256 != source_sha256
            || self.reviewer.trim().is_empty()
        {
            return Err(invalid(format_args!("{id}: identity or review is stale")));
        }
        self.bounds.checked(cleaned.dimensions()).map_err(invalid)?;
        if self.bounds.intersection(dirty.bounds) != Some(self.bounds)
            || self.path != format!("reviewed-external-ink/{id}.png")
            || self.background.as_ref().is_some_and(|background| {
                background.path != format!("reviewed-external-ink/{id}-background.png")
            })
        {
            return Err(invalid(format_args!("{id}: unsafe review bounds or path")));
        }
        if self.clean_rgb_sha256 != rgb_digest(cleaned, self.bounds)
            || self.external_rgb_sha256 != rgb_digest(edited, self.bounds)
        {
            return Err(invalid(format_args!("{id}: RGB evidence is stale")));
        }
        let foreground = MaskFile {
            path: self.path.clone(),
            sha256: self.sha256.clone(),
        };
        let ink = read_mask(root, &foreground, self.bounds)?;
        let background = self
            .background
            .as_ref()
            .map(|file| read_mask(root, file, self.bounds))
            .transpose()?;
        if std::iter::once(&ink)
            .chain(background.iter())
            .flat_map(positioned_pixels)
            .any(|(x, y)| !active(dirty, x, y))
        {
            return Err(invalid(format_args!(
                "{id}: mask claims unchanged or clipped pixels"
            )));
        }
        Ok(Authorship { ink, background })
    }
}

impl Placement {
    pub(super) fn measure(
        root: &Path,
        region: &RegionRecord,
        source_sha256: &str,
        patch: &masks::RegionMask,
        clipped: Rect,
        cleaned: &RgbImage,
        edited: &RgbImage,
    ) -> Result<Option<Self>> {
        let dirty = masks::RegionMask {
            bounds: patch.bounds,
            pixels: GrayImage::from_fn(patch.bounds.width(), patch.bounds.height(), |x, y| {
                let px = patch.bounds.x() + x;
                let py = patch.bounds.y() + y;
                Luma([u8::from(
                    patch.pixels.get_pixel(x, y)[0] != 0
                        && cleaned.get_pixel(px, py) != edited.get_pixel(px, py),
                ) * 255])
            }),
        };
        let reviewed = region
            .extra
            .get(EVIDENCE)
            .map(|data| {
                serde_json::from_value::<Evidence>(data.clone())
                    .map_err(invalid)?
                    .verify(root, region, source_sha256, &dirty, cleaned, edited)
            })
            .transpose()?;
        let Some(changed_bounds) = tight(&dirty) else {
            return Ok(None);
        };
        let anchor = bounds(region)?;
        if reviewed.is_none()
            && !positioned_pixels(&dirty).any(|(x, y)| {
                anchor.contains(x, y)
                    && revayat_vision::qachecks::pixel_changed(
                        cleaned.get_pixel(x, y),
                        edited.get_pixel(x, y),
                    )
            })
        {
            return Ok(None);
        }
        Ok(Some(Self {
            region_id: region.id.clone(),
            clipped,
            changed_bounds,
            dirty,
            reviewed,
        }))
    }
}

pub(super) fn record_bounds(regions: &mut [RegionRecord], placements: &[Placement]) -> Result<()> {
    for region in regions {
        let Some(placement) = placements.iter().find(|item| item.region_id == region.id) else {
            if region.extra.contains_key(EVIDENCE) {
                return Err(invalid(format_args!(
                    "{}: no applicable external placement",
                    region.id
                )));
            }
            continue;
        };
        let overlapping: Vec<_> = placements
            .iter()
            .filter(|other| other.clipped.intersection(placement.clipped).is_some())
            .collect();
        let (bounds, basis) = if let Some(reviewed) = &placement.reviewed {
            let claims: Vec<_> = overlapping
                .iter()
                .filter_map(|other| other.reviewed.as_ref())
                .collect();
            for (x, y) in positioned_pixels(&placement.dirty) {
                let ink = claims.iter().any(|claim| active(&claim.ink, x, y));
                let background = claims.iter().any(|claim| {
                    claim
                        .background
                        .as_ref()
                        .is_some_and(|mask| active(mask, x, y))
                });
                if ink == background {
                    return Err(invalid(format_args!(
                        "{}: unclassified or conflicting paint at ({x},{y})",
                        region.id
                    )));
                }
            }
            (
                tight(&reviewed.ink).ok_or_else(|| invalid("empty ink mask"))?,
                "reviewed-mask",
            )
        } else if !positioned_pixels(&placement.dirty).any(|(x, y)| {
            overlapping
                .iter()
                .any(|other| other.region_id != placement.region_id && active(&other.dirty, x, y))
        }) {
            (placement.changed_bounds, "pixel-delta")
        } else {
            (placement.clipped, "legacy-patch")
        };
        region.typeset.insert("ink_box".into(), json!(bounds));
        region.typeset.insert("ink_box_basis".into(), json!(basis));
    }
    Ok(())
}
