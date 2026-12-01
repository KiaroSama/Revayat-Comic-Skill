use super::{Rect, Result, RgbImage, clean::CleanStrategy, failed, masks};
use revayat_vision::qachecks;

pub(super) enum EraseArea {
    Balloon(masks::Balloon),
    Art { text: Rect, mask: Rect, dark: bool },
}

pub(super) fn cleared_ink(
    strategy: CleanStrategy,
    original: &RgbImage,
    cleaned: &RgbImage,
    area: EraseArea,
) -> Result<bool> {
    match strategy {
        CleanStrategy::NoInk => Ok(false),
        CleanStrategy::External => {
            let bounds = match area {
                EraseArea::Balloon(balloon) => balloon.text_bounds,
                EraseArea::Art { mask, .. } => mask,
            };
            Ok(bounds
                .intersection(Rect([0, 0, original.width(), original.height()]))
                .is_some_and(|area| {
                    (area.y()..area.bottom()).any(|y| {
                        (area.x()..area.right())
                            .any(|x| original.get_pixel(x, y) != cleaned.get_pixel(x, y))
                    })
                }))
        }
        CleanStrategy::Flat | CleanStrategy::Inpaint => match area {
            EraseArea::Balloon(balloon) => {
                qachecks::balloon_text_surviving_ink(original, cleaned, balloon)
                    .map(|count| count == 0)
                    .map_err(failed)
            }
            EraseArea::Art { text, dark, .. } => {
                qachecks::free_lettering_cleared(original, cleaned, text, dark).map_err(failed)
            }
        },
    }
}
