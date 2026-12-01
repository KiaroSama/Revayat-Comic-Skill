use super::{Rect, Result, RgbImage, failed, masks};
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
