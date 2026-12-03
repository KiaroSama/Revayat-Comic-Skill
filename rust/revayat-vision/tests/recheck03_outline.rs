use image::{Rgb, RgbImage};
use revayat_vision::{
    Rect, VisionError, qa,
    typefont::Shaper,
    typeset::{self, TextRegion},
    typestyle::{self, TextStyle},
};

fn lettering(target: &str, estedad: bool, radius: u32, angle: f32) -> TextRegion {
    let mut region = TextRegion::new("caption", Rect([50, 40, 400, 300]), target);
    region.min_size = 38;
    region.max_size = 38;
    region.rtl_target = true;
    region.style = typestyle::style_flags(if estedad {
        "font-estedad, outline"
    } else {
        "outline"
    })
    .unwrap();
    region.style.medium = true;
    region.style.outline_px = Some(radius);
    region.style.outline_alpha = Some(255);
    region.style.angle_deg = Some(angle);
    region
}

fn assert_coverage(
    source: &RgbImage,
    output: &typeset::TypesetPage,
    target: &str,
    style: &TextStyle,
) {
    let placed = &output.regions[0];
    let mut shaper = Shaper::new().unwrap();
    assert_eq!(
        qa::compare_outside_mask(source, &output.image, &output.mask)
            .unwrap()
            .changed,
        0
    );
    if placed.angle_deg.abs() >= typestyle::MIN_ROTATION_DEG {
        qa::verify_rotated_ink(
            &mut shaper,
            target,
            placed,
            style,
            source,
            &output.image,
            true,
        )
        .unwrap();
    } else {
        assert_eq!(
            qa::missing_clusters_in_direction(
                &mut shaper,
                target,
                &placed.lines,
                placed.font_size,
                style,
                source,
                &output.image,
                true,
            )
            .unwrap(),
            0
        );
    }
}

#[test]
fn wide_manual_line_effects_use_available_vertical_space() {
    let source = RgbImage::from_pixel(500, 400, Rgb([245; 3]));
    let target = "آن شب\nصدای باران";
    for estedad in [false, true] {
        for angle in [0.0, 20.0] {
            let mut region = lettering(target, estedad, typestyle::MAX_OUTLINE_RADIUS, angle);
            region.style.shadow = true;
            let style = region.style.clone();
            let output = typeset::typeset_page(&source, &[region]).unwrap_or_else(|err| {
                panic!("roomy manual lines: estedad={estedad}, angle={angle}: {err}")
            });
            let placed = &output.regions[0];
            assert_eq!(placed.logical_text, target);
            assert_eq!(placed.lines.len(), 2);
            assert_eq!(placed.font_size, 38.0);
            assert!(placed.line_height >= 38.0 * revayat_vision::typefit::MIN_LINE_HEIGHT);
            for pair in placed.lines.windows(2) {
                assert!(
                    pair[0].bbox.bottom() + 2 * (typestyle::MAX_OUTLINE_RADIUS + 3)
                        <= pair[1].bbox.y(),
                    "outline and shadow footprints overlap"
                );
            }
            assert_coverage(&source, &output, target, &style);
        }
    }
}

#[test]
fn wide_manual_line_effects_preserve_an_authored_blank_row() {
    let source = RgbImage::from_pixel(500, 400, Rgb([245; 3]));
    let target = "آن شب\n\nصدای باران";
    let mut region = lettering(target, false, typestyle::MAX_OUTLINE_RADIUS, 0.0);
    region.style.shadow = true;
    let output = typeset::typeset_page(&source, std::slice::from_ref(&region)).unwrap();
    let placed = &output.regions[0];
    assert_eq!(placed.lines.len(), 2);
    assert_eq!(placed.logical_text, target);
    assert_eq!(
        placed.lines[1].baseline - placed.lines[0].baseline,
        2.0 * placed.line_height,
        "the blank row must occupy one full line of vertical space"
    );
    assert_coverage(&source, &output, target, &region.style);
}

#[test]
fn wide_manual_line_effects_refuse_insufficient_vertical_space() {
    let source = RgbImage::from_pixel(500, 400, Rgb([245; 3]));
    let target = "باران\nباران";
    let mut region = lettering(target, false, typestyle::MAX_OUTLINE_RADIUS, 0.0);
    region.style.shadow = true;
    let output = typeset::typeset_page(&source, std::slice::from_ref(&region)).unwrap();
    let placed = &output.regions[0];
    assert_eq!(placed.lines.len(), 2);

    // Even with no extra gap, the two expanded ink boxes cannot fit here.
    let effect = typestyle::MAX_OUTLINE_RADIUS + 3;
    let required_height =
        placed.lines[0].bbox.height() + placed.lines[1].bbox.height() + 4 * effect;
    region.bounds.0[3] = required_height - 1;
    let result = typeset::typeset_page(&source, &[region]);
    assert!(matches!(result, Err(VisionError::Overflow { id }) if id == "caption"));
}

#[test]
fn native_contrast_requires_legibility_against_the_drawn_outline() {
    let source = RgbImage::from_pixel(500, 400, Rgb([18; 3]));
    let target = "آن شب";
    let mut shaper = Shaper::new().unwrap();
    for angle in [0.0_f32, 20.0] {
        for (ink, outline, legible) in [([0, 255, 0], [255; 3], false), ([255; 3], [0; 3], true)] {
            assert!(qa::rgb_contrast(ink, [18; 3]) >= 3.0);
            assert_eq!(qa::rgb_contrast(ink, outline) >= 3.0, legible);
            let mut region = lettering(target, false, typestyle::MAX_OUTLINE_RADIUS, angle);
            region.style.color = Some(ink);
            let output = typeset::typeset_page(&source, std::slice::from_ref(&region)).unwrap();
            assert!(output.image.pixels().any(|pixel| pixel.0 == ink));
            assert!(output.image.pixels().any(|pixel| pixel.0 == outline));
            assert_coverage(&source, &output, target, &region.style);
            let placed = &output.regions[0];
            let verdict = if angle == 0.0 {
                qa::native_core_contrast_in_direction(
                    &mut shaper,
                    target,
                    &placed.lines,
                    placed.font_size,
                    &region.style,
                    (&source, &output.image),
                    true,
                )
            } else {
                qa::verified_rotated_core_contrast(
                    &mut shaper,
                    target,
                    placed,
                    &region.style,
                    &source,
                    &output.image,
                    true,
                )
            };
            assert_eq!(verdict.unwrap(), legible, "ink={ink:?}, angle={angle}");
        }
    }
}

#[test]
fn rotated_outline_verifier_accepts_supported_radii_and_rejects_forged_oversize() {
    let source = RgbImage::from_pixel(500, 400, Rgb([245; 3]));
    let target = "آن شب";
    for estedad in [false, true] {
        for radius in [6, 7, typestyle::MAX_OUTLINE_RADIUS] {
            for angle in [-20.0, 20.0] {
                let region = lettering(target, estedad, radius, angle);
                let style = region.style.clone();
                let output = typeset::typeset_page(&source, &[region]).unwrap();
                assert_coverage(&source, &output, target, &style);

                // Keep the expected glyph origin and expanded rectangle consistent so
                // rejection depends on the shared radius limit, not a shape mismatch.
                let mut forged = output.regions[0].clone();
                let invalid = typestyle::MAX_OUTLINE_RADIUS + 1;
                let extra = invalid - forged.outline_px;
                forged.outline_px = invalid;
                let b = forged.ink_box;
                forged.ink_box = Rect([
                    b.x() - extra,
                    b.y() - extra,
                    b.width() + 2 * extra,
                    b.height() + 2 * extra,
                ]);
                assert!(
                    qa::verify_rotated_ink(
                        &mut Shaper::new().unwrap(),
                        target,
                        &forged,
                        &style,
                        &source,
                        &output.image,
                        true,
                    )
                    .is_err()
                );
            }
        }
    }
}
