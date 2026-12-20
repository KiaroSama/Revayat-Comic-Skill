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

#[test]
fn allowed_donors_contract() -> Result<()> {
    let bounds = Rect([8, 8, 80, 64]);
    for ink in [Rect([30, 25, 3, 3]), Rect([29, 24, 30, 24])] {
        let (source, mask) = patterned_ink(bounds, &[ink]);
        let eligible = GrayImage::from_fn(bounds.width(), bounds.height(), |x, y| {
            Luma([u8::from((x + y) % 3 != 0) * 255])
        });
        let modded = RgbImage::from_fn(source.width(), source.height(), |x, y| {
            if bounds.contains(x, y) && eligible.get_pixel(x - bounds.x(), y - bounds.y())[0] == 0 {
                Rgb([255, 0, 0])
            } else {
                *source.get_pixel(x, y)
            }
        });
        let (first, strategy) = clean::clean_region(&source, &mask, Some(&eligible), None)?;
        let (second, other) = clean::clean_region(&modded, &mask, Some(&eligible), None)?;
        assert_eq!(strategy, other);
        for (x, y, pixel) in first.enumerate_pixels() {
            let active = bounds.contains(x, y)
                && mask.pixels.get_pixel(x - bounds.x(), y - bounds.y())[0] != 0;
            if active {
                assert_eq!(pixel, second.get_pixel(x, y));
            } else {
                assert_eq!(pixel, source.get_pixel(x, y));
                assert_eq!(second.get_pixel(x, y), modded.get_pixel(x, y));
            }
        }
        let none = GrayImage::new(bounds.width(), bounds.height());
        assert!(clean::clean_region(&source, &mask, Some(&none), None).is_err());
    }
    Ok(())
}

#[test]
fn artwork_edge_continues_through_source_lettering_without_ink_remnants() -> Result<()> {
    let paper = RgbImage::from_fn(96, 80, |_, y| {
        if y < 40 {
            Rgb([247, 226, 254])
        } else {
            Rgb([247, 226, 170])
        }
    });
    let mut source = paper.clone();
    let glyph = |x, y| {
        ((36..41).contains(&x) || (52..57).contains(&x)) && (28..52).contains(&y)
            || (36..57).contains(&x) && (37..43).contains(&y)
    };
    for (x, y, pixel) in source.enumerate_pixels_mut() {
        if glyph(x, y) {
            *pixel = Rgb([if x == 36 { 90 } else { 18 }; 3]);
        }
    }
    let mask = revayat_vision::masks::region_mask(
        &source,
        Rect([31, 25, 33, 30]),
        None,
        false,
        Default::default(),
    )?;
    let (repaired, strategy) = clean::clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Inpaint);
    for (x, y, pixel) in repaired.enumerate_pixels() {
        let masked = mask.bounds.contains(x, y)
            && mask
                .pixels
                .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
                != 0;
        if !masked {
            assert_eq!(pixel, source.get_pixel(x, y));
        }
        if glyph(x, y) {
            assert!(masked, "unmasked source ink at ({x}, {y})");
            assert_eq!(
                pixel,
                paper.get_pixel(x, y),
                "repair left a trace at ({x}, {y})"
            );
        }
    }
    Ok(())
}

#[test]
fn patch_copies_contract() -> Result<()> {
    let bounds = Rect([10, 10, 65, 50]);
    let (source, first) = patterned_ink(bounds, &[Rect([30, 25, 12, 13])]);
    let (_, second) = patterned_ink(bounds, &[Rect([37, 32, 12, 13])]);
    let (expected, a) = clean::clean_region(&source, &first, None, None)?;
    let (expected, b) = clean::clean_region(&expected, &second, None, None)?;
    let mut working = source;
    let buffer = working.as_raw().as_ptr();
    assert_eq!(
        clean::clean_region_in_place(&mut working, &first, None, None, false)?,
        a
    );
    assert_eq!(
        clean::clean_region_in_place(&mut working, &second, None, None, false)?,
        b
    );
    assert_eq!(working.as_raw().as_ptr(), buffer);
    assert_eq!(working, expected);
    let bad = RegionMask {
        bounds,
        pixels: GrayImage::new(1, 1),
    };
    assert!(clean::clean_region_in_place(&mut working, &bad, None, None, false).is_err());
    assert_eq!(working, expected);
    Ok(())
}

#[test]
fn antialiased_artwork_gradient_has_no_residual_halo() -> Result<()> {
    let paper = RgbImage::from_fn(72, 64, |x, y| {
        Rgb([171 + x as u8, 183 + y as u8, 180 + (x + y) as u8 / 2])
    });
    let mut source = paper.clone();
    let ink = |x, y| {
        ((28..35).contains(&x) || (42..49).contains(&x)) && (21..43).contains(&y)
            || (28..49).contains(&x) && (28..35).contains(&y)
    };
    for (x, y, p) in source.enumerate_pixels_mut() {
        if ink(x, y) {
            let core = (x - 1..=x + 1).all(|xp| (y - 1..=y + 1).all(|yp| ink(xp, yp)));
            let weight = if core { 220 } else { 65 };
            p.0 =
                p.0.map(|v| ((u16::from(v) * (255 - weight) + 22 * weight + 127) / 255) as u8);
        }
    }
    let mask = revayat_vision::masks::region_mask(
        &source,
        Rect([20, 15, 38, 36]),
        None,
        false,
        Default::default(),
    )?;
    let (repaired, strategy) = clean::clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Inpaint);
    let mut worst_inside = 0;
    for (x, y, pixel) in repaired.enumerate_pixels() {
        let masked = mask.bounds.contains(x, y)
            && mask
                .pixels
                .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
                != 0;
        if masked {
            let original = paper.get_pixel(x, y);
            worst_inside = worst_inside.max(
                pixel
                    .0
                    .into_iter()
                    .zip(original.0)
                    .map(|(a, b)| a.abs_diff(b))
                    .max()
                    .unwrap(),
            );
        } else {
            assert_eq!(pixel, source.get_pixel(x, y), "outside pixel ({x}, {y})");
        }
        assert!(!ink(x, y) || masked, "unmasked source halo at ({x}, {y})");
    }
    assert!(worst_inside <= 3, "residual halo delta {worst_inside}");
    Ok(())
}

#[test]
fn an_isolated_foreground_fragment_is_not_continued_across_the_mask() -> Result<()> {
    let area = Rect([0, 0, 32, 32]);
    let hole = Rect([12, 12, 8, 8]);
    let fragment = |x, y| y == 16 && (x == 11 || x == 20);
    let source = RgbImage::from_fn(32, 32, |x, y| {
        let color = if hole.contains(x, y) || fragment(x, y) {
            20
        } else if y < 16 {
            170
        } else {
            225
        };
        Rgb([color; 3])
    });
    let mask = RegionMask {
        bounds: area,
        pixels: GrayImage::from_fn(32, 32, |x, y| Luma([u8::from(hole.contains(x, y)) * 255])),
    };
    let (repaired, _) = clean::clean_region(&source, &mask, None, None)?;
    assert!(repaired.get_pixel(16, 16)[0] >= 150);
    for (x, y, pixel) in repaired.enumerate_pixels() {
        if !hole.contains(x, y) {
            assert_eq!(pixel, source.get_pixel(x, y));
        }
    }
    Ok(())
}
