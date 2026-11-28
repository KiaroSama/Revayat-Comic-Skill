#![forbid(unsafe_code)]

use image::{GrayImage, Luma, Rgb, RgbImage};
use revayat_vision::{
    Rect, Result, qa,
    typefont::Shaper,
    typeset::{self, TextRegion},
};

#[test]
fn tiny_rotations_preserve_opaque_center_ink() {
    for side in [1, 3] {
        let mut ink = GrayImage::new(side, side);
        ink.put_pixel(side / 2, side / 2, Luma([255]));
        for angle in [-0.5, 0.5] {
            let rotated = revayat_vision::typestyle::rotate_mask(&ink, angle);
            let peak = rotated.pixels().map(|pixel| pixel[0]).max().unwrap();
            assert!(peak >= 250, "{side}x{side} at {angle}: peak={peak}");
        }
    }
}

#[test]
fn small_angle_punctuation_retains_contrast_and_glyph_proof() -> Result<()> {
    let clean = RgbImage::from_pixel(160, 100, Rgb([245; 3]));
    let mut shaper = Shaper::new()?;
    let contrast = |image: &RgbImage| {
        let darkest = image.pixels().map(|pixel| pixel[0]).min().unwrap();
        qa::rgb_contrast([245; 3], [darkest; 3])
    };
    for text in [".", "!", "،"] {
        for effects in [false, true] {
            let mut request = TextRegion::new("punctuation", Rect([10, 10, 140, 80]), text);
            request.min_size = 8;
            request.max_size = 8;
            request.style.italic = effects;
            request.style.outline = effects;
            request.style.shadow = effects;
            let level = typeset::typeset_page(&clean, &[request.clone()])?;
            assert!(contrast(&level.image) >= 3.0, "level {text:?}");
            for angle in [-0.5, 0.5] {
                request.style.angle_deg = Some(angle);
                let result = typeset::typeset_page(&clean, &[request.clone()])?;
                assert!(
                    contrast(&result.image) >= 3.0,
                    "{text:?} at {angle} lost core-stroke contrast"
                );
                qa::verify_rotated_ink(
                    &mut shaper,
                    text,
                    &result.regions[0],
                    &request.style,
                    &clean,
                    &result.image,
                    false,
                )?;
                assert_eq!(
                    qa::compare_outside_mask(&clean, &result.image, &result.mask)?.changed,
                    0
                );
                assert!(
                    qa::verify_rotated_ink(
                        &mut shaper,
                        text,
                        &result.regions[0],
                        &request.style,
                        &clean,
                        &clean,
                        false,
                    )
                    .is_err()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn rotated_proof_refuses_erased_rasters_and_invalid_placement() -> Result<()> {
    let clean = RgbImage::from_pixel(320, 220, Rgb([245; 3]));
    let mut shaper = Shaper::new()?;
    for angle in [-9.0, 9.0] {
        let mut region = TextRegion::new("proof", Rect([10, 10, 300, 200]), "سلام\nA");
        region.min_size = 24;
        region.max_size = 24;
        region.style.angle_deg = Some(angle);
        region.style.medium = true;
        region.style.outline = true;
        region.style.outline_px = Some(3);
        region.style.outline_alpha = Some(80);
        let result = typeset::typeset_page(&clean, &[region.clone()])?;
        let valid = &result.regions[0];
        qa::verify_rotated_ink(
            &mut shaper,
            &region.text,
            valid,
            &region.style,
            &clean,
            &result.image,
            false,
        )?;
        assert!(
            qa::verify_rotated_ink(
                &mut shaper,
                &region.text,
                valid,
                &region.style,
                &clean,
                &clean,
                false,
            )
            .is_err()
        );
        assert!(
            qa::verify_rotated_ink(
                &mut shaper,
                "سلام\nB",
                valid,
                &region.style,
                &clean,
                &result.image,
                false,
            )
            .is_err()
        );
        for kind in 0..4 {
            let mut broken = valid.clone();
            match kind {
                0 => broken.ink_box = Rect([0, 0, 1, 1]),
                1 => broken.lines[0].bbox = Rect([u32::MAX, 0, 1, 1]),
                2 => broken.lines.clear(),
                _ => broken.angle_deg = 90.0,
            }
            assert!(
                qa::verify_rotated_ink(
                    &mut shaper,
                    &region.text,
                    &broken,
                    &region.style,
                    &clean,
                    &result.image,
                    false,
                )
                .is_err(),
                "invalid placement {kind}"
            );
        }
    }
    Ok(())
}
