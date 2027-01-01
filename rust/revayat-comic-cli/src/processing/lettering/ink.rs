use super::{GrayImage, Luma, Rect, Result, RgbImage, failed, masks, protection};
use revayat_vision::qachecks;

pub(super) enum EraseArea {
    Balloon(masks::Balloon),
    Art { text: Rect, dark: bool },
}

pub(super) fn cleared_ink(
    original: &RgbImage,
    cleaned: &RgbImage,
    area: EraseArea,
) -> Result<bool> {
    match area {
        EraseArea::Balloon(balloon) => qachecks::balloon_text_cleared(original, cleaned, balloon),
        EraseArea::Art { text, dark } => {
            qachecks::free_lettering_cleared(original, cleaned, text, dark)
        }
    }
    .map_err(failed)
}

/// Hosted on-art residual QA must use the very same retained-pixel protection
/// as the edit, but must not narrow measurement to the actual repair mask.
pub(super) fn model_ink_cleared(
    original: &RgbImage,
    cleaned: &RgbImage,
    area: EraseArea,
    preserved: &protection::Preserved,
    editor: &str,
) -> Result<bool> {
    match area {
        EraseArea::Balloon(balloon) => cleared_ink(original, cleaned, EraseArea::Balloon(balloon)),
        EraseArea::Art { text, dark } => {
            let text = text.checked(original.dimensions()).map_err(failed)?;
            let mut measured = masks::RegionMask {
                bounds: text,
                pixels: GrayImage::from_pixel(text.width(), text.height(), Luma([255])),
            };
            preserved.exclude(&mut measured, Some(editor));
            qachecks::free_lettering_cleared_where(original, cleaned, text, dark, |x, y| {
                text.contains(x, y)
                    && measured.pixels.get_pixel(x - text.x(), y - text.y())[0] != 0
            })
            .map_err(failed)
        }
    }
}

/// A screen tone or contour can be as dark as the source lettering. In that
/// case check the exact composite the editor inspected, including the feather.
pub(super) fn verify_restoration(
    review: &super::InkReview,
    receipt: &super::Restoration,
    source_sha256: &str,
    original: &RgbImage,
    cleaned: &RgbImage,
    mask: &masks::RegionMask,
) -> Result<()> {
    let b = review
        .bounds
        .checked(original.dimensions())
        .map_err(failed)?;
    if receipt.reviewer.trim().is_empty()
        || receipt.source_sha256 != source_sha256
        || receipt.mask_sha256 != review.sha256
        || b != mask.bounds
        || cleaned.dimensions() != original.dimensions()
    {
        return Err(failed("missing or stale restoration review"));
    }
    let crop = image::imageops::crop_imm(cleaned, b.x(), b.y(), b.width(), b.height()).to_image();
    if super::ir::sha256_bytes(crop.as_raw()) != receipt.rgb_sha256 {
        return Err(failed(
            "restored RGB crop differs from the reviewed artwork",
        ));
    }
    let (mut changed, mut samples) = (0u64, 0u64);
    for (x, y, p) in mask.pixels.enumerate_pixels() {
        let (x, y) = (x + b.x(), y + b.y());
        if p[0] == 0 || !review.text_bounds.contains(x, y) {
            continue;
        }
        samples += 1;
        if qachecks::pixel_changed(original.get_pixel(x, y), cleaned.get_pixel(x, y)) {
            changed += 1;
        }
    }
    // A matching digest alone must not authorize unchanged or token edits.
    if changed < 8 || changed * 40 < samples {
        return Err(failed(
            "reviewed restoration did not materially change the source lettering",
        ));
    }
    Ok(())
}
