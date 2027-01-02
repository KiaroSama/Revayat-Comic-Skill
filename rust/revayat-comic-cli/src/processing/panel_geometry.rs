use super::Rect;
use std::cmp::Reverse;

/// Retain the center-based eligibility guard, but prefer the panel covering
/// the most source text. A smaller inset wins only when coverage is equal.
pub(super) fn panel_for_text(text: Rect, panels: &[Rect]) -> Option<Rect> {
    let [x, y] = text.center();
    panels
        .iter()
        .copied()
        .filter(|panel| panel.contains(x, y))
        .min_by_key(|panel| {
            let overlap = panel.intersection(text).map_or(0, Rect::area);
            (Reverse(overlap), panel.area())
        })
}

/// Limit the lettering search to the selected panel, retaining the original
/// anchor when no panel contains its center.
pub(super) fn lettering_area(text: Rect, panels: &[Rect]) -> Rect {
    panel_for_text(text, panels)
        .and_then(|panel| panel.intersection(text))
        .unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_clip_prefers_complete_text_coverage_before_panel_size() {
        let text = Rect([45, 35, 120, 30]);
        let outer = Rect([0, 0, 220, 130]);
        let inset = Rect([90, 25, 30, 50]);
        for panels in [[outer, inset], [inset, outer]] {
            assert_eq!(panel_for_text(text, &panels), Some(outer));
            assert_eq!(lettering_area(text, &panels), text);
        }

        let nested = Rect([95, 35, 10, 18]);
        for panels in [[outer, inset], [inset, outer]] {
            assert_eq!(panel_for_text(nested, &panels), Some(inset));
            assert_eq!(lettering_area(nested, &panels), nested);
        }

        let tied = Rect([89, 25, 30, 50]);
        assert_eq!(panel_for_text(nested, &[inset, tied]), Some(inset));
        assert_eq!(panel_for_text(nested, &[tied, inset]), Some(tied));
        assert_eq!(panel_for_text(text, &[inset]), Some(inset));
        assert_eq!(lettering_area(text, &[inset]), Rect([90, 35, 30, 30]));
        let distant = [Rect([0, 0, 10, 10])];
        assert_eq!(panel_for_text(text, &distant), None);
        assert_eq!(lettering_area(text, &distant), text);
        assert_eq!(panel_for_text(text, &[]), None);
        assert_eq!(lettering_area(text, &[]), text);
    }
}
