use image::{GrayImage, Luma, Rgb, RgbImage};
use revayat_vision::{
    Rect, Result,
    clean::{self, CleanStrategy},
    masks::RegionMask,
};

fn patterned_ink(bounds: Rect, ink: &[Rect]) -> (RgbImage, RegionMask) {
    let mut source = RgbImage::from_fn(96, 80, |x, y| {
        Rgb([if (x + 2 * y) % 5 < 2 { 170 } else { 245 }; 3])
    });
    let pixels = GrayImage::from_fn(bounds.width(), bounds.height(), |x, y| {
        let (gx, gy) = (x + bounds.x(), y + bounds.y());
        let active = ink.iter().any(|b| b.contains(gx, gy));
        if active {
            source.put_pixel(gx, gy, Rgb([15; 3]));
        }
        Luma([u8::from(active) * 255])
    });
    (source, RegionMask { bounds, pixels })
}

fn assert_cleaned(source: &RgbImage, mask: &RegionMask, allowed: Option<&GrayImage>) -> Result<()> {
    let b = mask.bounds;
    let crop = image::imageops::crop_imm(source, b.x(), b.y(), b.width(), b.height()).to_image();
    assert!(clean::choose_strategy(&crop, &mask.pixels, allowed)?.is_none());
    let (cleaned, strategy) = clean::clean_region(source, mask, allowed, None)?;
    assert_eq!(strategy, CleanStrategy::Inpaint);
    assert_eq!(cleaned.dimensions(), source.dimensions());
    let mut replaced = 0;
    for (x, y, pixel) in cleaned.enumerate_pixels() {
        let active = b.contains(x, y) && mask.pixels.get_pixel(x - b.x(), y - b.y())[0] != 0;
        if active {
            assert!(
                (170..=245).contains(&pixel[0]),
                "unremoved ink at ({x}, {y}): {pixel:?}"
            );
            replaced += 1;
        } else {
            assert_eq!(pixel, source.get_pixel(x, y), "unmasked pixel ({x}, {y})");
        }
    }
    assert!(replaced > 0);
    Ok(())
}

#[test]
fn page_edge_and_corner_cleaning_tolerates_missing_ring_sides() -> Result<()> {
    let bounds = Rect([0, 0, 96, 80]);
    for ink in [
        Rect([0, 24, 36, 24]),
        Rect([60, 24, 36, 24]),
        Rect([30, 0, 36, 24]),
        Rect([30, 56, 36, 24]),
        Rect([0, 0, 36, 24]),
        Rect([60, 0, 36, 24]),
        Rect([0, 56, 36, 24]),
        Rect([60, 56, 36, 24]),
    ] {
        let (source, mask) = patterned_ink(bounds, &[ink]);
        assert_cleaned(&source, &mask, None)?;
    }
    Ok(())
}

#[test]
fn restricted_paper_cleaning_tolerates_an_unsampled_ring_side() -> Result<()> {
    let bounds = Rect([8, 8, 80, 64]);
    let ink = Rect([28, 24, 30, 32]);
    let (source, mask) = patterned_ink(bounds, &[ink]);
    let allowed = GrayImage::from_fn(bounds.width(), bounds.height(), |x, _| {
        Luma([u8::from(x >= ink.x() - bounds.x()) * 255])
    });
    assert_cleaned(&source, &mask, Some(&allowed))
}

#[test]
fn disconnected_ink_with_only_internal_ring_samples_cleans_without_panicking() -> Result<()> {
    let bounds = Rect([8, 8, 80, 64]);
    let ink = [
        Rect([8, 8, 8, 8]),
        Rect([80, 8, 8, 8]),
        Rect([8, 64, 8, 8]),
        Rect([80, 64, 8, 8]),
    ];
    let (source, mask) = patterned_ink(bounds, &ink);
    let allowed = GrayImage::from_pixel(bounds.width(), bounds.height(), Luma([255]));
    assert_cleaned(&source, &mask, Some(&allowed))
}
