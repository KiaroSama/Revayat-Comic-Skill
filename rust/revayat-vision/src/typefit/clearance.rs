use super::FitOptions;

/// Find the nearest fully clear padded horizontal span at this line's
/// vertical position. This fallback is only for rectangular, single-line,
/// unrotated centered text, not for balancing several balloon lines.
pub(super) fn centered_x(
    opts: FitOptions<'_>,
    band: std::ops::Range<u32>,
    ink_width: u32,
    pad: u32,
    preferred: u32,
    rtl: bool,
) -> Option<u32> {
    let required = ink_width + 2 * pad;
    let mut best: Option<u32> = None;
    let mut start = 0;
    for x in 0..=opts.bounds.width() {
        if x < opts.bounds.width()
            && band.clone().all(|y| {
                opts.occupied
                    .get_pixel(opts.bounds.x() + x, opts.bounds.y() + y)[0]
                    == 0
            })
        {
            continue;
        }
        if x - start >= required {
            let candidate = preferred.clamp(start + pad, x - ink_width - pad);
            if best.is_none_or(|prior| {
                let distance = candidate.abs_diff(preferred);
                let previous = prior.abs_diff(preferred);
                distance < previous || (distance == previous && rtl && candidate > prior)
            }) {
                best = Some(candidate);
            }
        }
        start = x.saturating_add(1);
    }
    best
}

#[cfg(test)]
mod tests {
    use crate::{
        Rect, Result,
        typeset::{TextRegion, typeset_page, typeset_page_with_occupied},
    };
    use image::{GrayImage, Luma, Rgb, RgbImage};

    #[test]
    fn one_line_caption_can_fit_beside_an_occupied_badge_without_shrinking() -> Result<()> {
        let mut page = RgbImage::from_pixel(420, 120, Rgb([245; 3]));
        let mut title = TextRegion::new("title", Rect([10, 10, 400, 100]), "عنوان");
        title.min_size = 24;
        title.max_size = 24;
        let ordinary = typeset_page(&page, std::slice::from_ref(&title))?;
        let ink = ordinary.regions[0].ink_box;
        assert!(ink.width() < 130);
        assert_eq!(ordinary.regions[0].lines.len(), 1);
        let mut occupied = GrayImage::new(page.width(), page.height());
        // An already-approved title badge occupies the entire centered ink
        // column, so no alternative vertical position can clear it.
        for y in title.bounds.y()..title.bounds.bottom() {
            for x in ink.x()..ink.right() {
                occupied.put_pixel(x, y, Luma([255]));
                page.put_pixel(x, y, Rgb([40, 75, 140]));
            }
        }
        let result =
            typeset_page_with_occupied(&page, std::slice::from_ref(&title), Some(&occupied))?;
        assert_eq!(result.image.dimensions(), page.dimensions());
        assert_eq!(result.regions.len(), 1);
        assert_eq!(result.regions[0].id, "title");
        assert_eq!(result.regions[0].logical_text, "عنوان");
        assert_eq!(result.regions[0].font_size, 24.0);
        assert_eq!(result.regions[0].lines.len(), 1);
        assert!(
            result.regions[0].ink_box.right() <= ink.x()
                || result.regions[0].ink_box.x() >= ink.right()
        );
        assert!(result.mask.pixels().any(|p| p[0] != 0));
        for (x, y, p) in occupied.enumerate_pixels() {
            if p[0] != 0 || result.mask.get_pixel(x, y)[0] == 0 {
                assert_eq!(result.image.get_pixel(x, y), page.get_pixel(x, y));
            }
            if p[0] != 0 {
                assert_eq!(result.mask.get_pixel(x, y)[0], 0);
            }
        }
        let fully_occupied = GrayImage::from_pixel(page.width(), page.height(), Luma([255]));
        assert!(typeset_page_with_occupied(&page, &[title], Some(&fully_occupied)).is_err());
        Ok(())
    }
}
