#![forbid(unsafe_code)]

use image::{GrayImage, Luma, Rgb, RgbImage};
use revayat_vision::{
    Rect, Result,
    clean::{CleanStrategy, clean_region},
    masks::{self, MaskOptions, RegionMask},
    qa,
    typefont::Shaper,
    typeset::{self, TextRegion},
};

fn erase_box(paper: &RgbImage, bounds: Rect, ink: Rect) -> (RgbImage, RegionMask) {
    let mut source = paper.clone();
    let pixels = GrayImage::from_fn(bounds.width(), bounds.height(), |x, y| {
        let (x, y) = (x + bounds.x(), y + bounds.y());
        if ink.contains(x, y) {
            source.put_pixel(x, y, Rgb([15; 3]));
            Luma([255])
        } else {
            Luma([0])
        }
    });
    (source, RegionMask { bounds, pixels })
}

#[test]
fn unlinked_white_balloon_keeps_black_contours_out_of_the_fill() -> Result<()> {
    let paper = RgbImage::from_fn(110, 90, |x, y| {
        let inside = (15..95).contains(&x) && (12..78).contains(&y);
        let edge = (18..92).contains(&x) && (15..75).contains(&y);
        let center = (22..88).contains(&x) && (19..71).contains(&y);
        Rgb([if center || !inside {
            255
        } else if edge {
            0
        } else {
            56
        }; 3])
    });
    let (source, mask) = erase_box(&paper, Rect([17, 15, 76, 60]), Rect([32, 29, 46, 32]));
    let (cleaned, strategy) = clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Flat);
    assert_eq!(cleaned, paper);
    Ok(())
}

#[test]
fn white_caption_does_not_pick_up_adjacent_hair_or_sleeve_strokes() -> Result<()> {
    let paper = RgbImage::from_fn(140, 100, |x, y| {
        let hair = x >= 94 && (x + 2 * y) % 6 < 2;
        let sleeve = y >= 69 && x >= 24 && y % 5 < 2;
        Rgb([if hair || sleeve { 21 } else { 255 }; 3])
    });
    let (source, mask) = erase_box(&paper, Rect([26, 20, 87, 65]), Rect([38, 32, 51, 34]));
    let (cleaned, strategy) = clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Flat);
    assert_eq!(cleaned, paper);
    Ok(())
}

#[test]
fn wide_mixed_title_uses_diffusion_without_tiling_screentone() -> Result<()> {
    let paper = RgbImage::from_fn(500, 100, |x, y| {
        Rgb([match x {
            0..=155 if x % 4 == 0 && y % 5 < 2 => 85,
            0..=155 => 178,
            340..=342 => 0,
            343.. => 195,
            _ => 255,
        }; 3])
    });
    let bounds = Rect([20, 20, 460, 60]);
    let ink = Rect([28, 32, 444, 36]);
    let (source, mask) = erase_box(&paper, bounds, ink);
    let (cleaned, strategy) = clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Inpaint);
    for (x, y, pixel) in cleaned.enumerate_pixels() {
        if !ink.contains(x, y) {
            assert_eq!(pixel, paper.get_pixel(x, y), "unmasked pixel ({x}, {y})");
        }
    }
    let coat = (50..140).map(|x| cleaned.get_pixel(x, 50)[0]);
    assert!(coat.clone().max().unwrap() - coat.min().unwrap() <= 2);
    assert!(cleaned.get_pixel(245, 32)[0] >= 240);
    Ok(())
}

#[test]
fn compact_halftone_restores_both_dot_shades_at_the_original_phase() -> Result<()> {
    let paper = RgbImage::from_fn(220, 160, |x, y| {
        Rgb([if x % 4 == 0 && y % 5 < 2 { 187 } else { 246 }; 3])
    });
    let bounds = Rect([54, 45, 112, 70]);
    let (source, _) = erase_box(&paper, bounds, Rect([82, 69, 56, 22]));
    let mask = masks::region_mask(
        &source,
        bounds,
        None,
        false,
        MaskOptions {
            full_balloon: false,
            ..MaskOptions::default()
        },
    )?;
    let (cleaned, strategy) = clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, CleanStrategy::Inpaint);
    assert_eq!(cleaned, paper);
    Ok(())
}

#[test]
fn tall_speech_wraps_after_the_hyphen_but_not_at_zwnj() -> Result<()> {
    let paper = RgbImage::from_pixel(110, 180, Rgb([255; 3]));
    let bounds = Rect([17, 9, 75, 159]);
    for (text, lines) in [("کاگاری-سان؟!", 2), ("ماتسو-سان.", 2), ("ساهاشی‌کون", 1)]
    {
        let mut speech = TextRegion::new("speech", bounds, text);
        speech.is_balloon = true;
        speech.rtl_target = true;
        speech.style.medium = true;
        speech.interior = Some(RegionMask {
            bounds,
            pixels: GrayImage::from_fn(75, 159, |x, y| {
                let dx = (f64::from(x) - 37.0) / 37.0;
                let dy = (f64::from(y) - 79.0) / 79.0;
                Luma([u8::from(dx * dx + dy * dy <= 1.0) * 255])
            }),
        });
        let rendered = typeset::typeset_page(&paper, &[speech])?;
        let placed = &rendered.regions[0];
        assert_eq!(placed.lines.len(), lines, "{text}");
        if lines == 2 {
            assert!(placed.font_size >= 20.0, "{text}: {}", placed.font_size);
            assert!(
                placed.lines[0]
                    .text
                    .trim_end_matches('\u{2069}')
                    .ends_with('-')
            );
        }
    }
    Ok(())
}

#[test]
fn roomy_short_speech_keeps_its_size_beside_dense_balloons() -> Result<()> {
    let paper = RgbImage::from_pixel(360, 220, Rgb([255; 3]));
    let mut roomy = TextRegion::new("roomy", Rect([8, 10, 170, 190]), "چون من…");
    roomy.is_balloon = true;
    roomy.rtl_target = true;
    let mut dense = TextRegion::new(
        "dense",
        Rect([194, 10, 65, 185]),
        "چه خبر؟\nخب بگو.\nگوشم با توئه.",
    );
    dense.is_balloon = true;
    dense.rtl_target = true;
    let mut other = dense.clone();
    other.id = "other".into();
    other.bounds = Rect([280, 10, 65, 185]);
    let alone = typeset::typeset_page(&paper, std::slice::from_ref(&roomy))?;
    let together = typeset::typeset_page(&paper, &[roomy, dense, other])?;
    assert!(together.regions[0].font_size >= 38.0);
    assert_eq!(together.regions[0].font_size, alone.regions[0].font_size);
    Ok(())
}

#[test]
fn mixed_and_even_rotation_parity_keeps_ink_inside_the_page_at_45_degrees() -> Result<()> {
    for (w, h) in [(5, 4), (6, 4)] {
        let ink = GrayImage::from_fn(w, h, |x, y| {
            Luma([if (1..h - 1).contains(&y) && (1..w - 1).contains(&x) {
                255
            } else {
                0
            }])
        });
        let right = revayat_vision::typestyle::rotate_mask(&ink, 45.0);
        let left = revayat_vision::typestyle::rotate_mask(&ink, -45.0);
        assert_eq!((right.width() % 2, right.height() % 2), (w % 2, h % 2));
        assert_eq!(right.dimensions(), left.dimensions());
        assert!(right.pixels().any(|p| p[0] == 255));
        let mirrored = image::imageops::flip_horizontal(&left);
        assert!(
            right
                .iter()
                .zip(mirrored.iter())
                .all(|(a, b)| a.abs_diff(*b) <= 1)
        );
    }

    let paper = RgbImage::from_pixel(128, 132, Rgb([255; 3]));
    let mut shaper = Shaper::new()?;
    for (angle, bounds) in [
        (-45.0, Rect([0, 0, 64, 66])),
        (45.0, Rect([64, 66, 64, 66])),
    ] {
        let mut caption = TextRegion::new("caption", bounds, "AB");
        caption.min_size = 20;
        caption.max_size = 20;
        caption.style.angle_deg = Some(angle);
        caption.style.outline = true;
        caption.style.shadow = true;
        let rendered = typeset::typeset_page(&paper, &[caption.clone()])?;
        let placed = &rendered.regions[0];
        assert_eq!(placed.ink_box.intersection(bounds), Some(placed.ink_box));
        qa::verify_rotated_ink(
            &mut shaper,
            &caption.text,
            placed,
            &caption.style,
            &paper,
            &rendered.image,
            false,
        )?;
        assert_eq!(
            qa::compare_outside_mask(&paper, &rendered.image, &rendered.mask)?.changed,
            0
        );
    }
    Ok(())
}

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

#[test]
fn wide_uniform_screentone_keeps_textured_ring_cleanup() -> Result<(), Box<dyn std::error::Error>> {
    let source = RgbImage::from_fn(300, 180, |x, y| {
        let letter = (60..240).contains(&x) && (72..108).contains(&y);
        let dot = x % 4 == 0 && y % 5 < 2;
        Rgb([if letter {
            18
        } else if dot {
            187
        } else {
            246
        }; 3])
    });
    let mask = RegionMask {
        bounds: Rect([25, 13, 250, 154]),
        pixels: GrayImage::from_fn(250, 154, |x, y| {
            Luma([if (35..215).contains(&x) && (59..95).contains(&y) {
                255
            } else {
                0
            }])
        }),
    };
    let (cleaned, strategy) = clean::clean_region(&source, &mask, None, None)?;
    assert_eq!(strategy, clean::CleanStrategy::Inpaint);
    let shades: std::collections::BTreeSet<u8> = (70..230)
        .flat_map(|x| (78..102).map(move |y| cleaned.get_pixel(x, y)[0]))
        .collect();
    assert!(shades.contains(&187) && shades.contains(&246), "{shades:?}");
    Ok(())
}
