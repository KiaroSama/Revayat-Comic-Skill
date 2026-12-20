use super::contrast::{CoreSamples, final_surround, rgb_contrast};
use super::{NativeContrast, missing_line_text};
use crate::{Rect, Result, VisionError, bidi, qachecks, same_geometry};
use image::{GrayImage, RgbImage};

pub fn verify_rotated_ink(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    region: &crate::typeset::TypesetRegion,
    style: &crate::typestyle::TextStyle,
    clean: &RgbImage,
    rendered: &RgbImage,
    rtl_target: bool,
) -> Result<()> {
    check_rotated_ink(
        shaper,
        target,
        region,
        style,
        (clean, rendered),
        rtl_target,
        false,
    )
    .map(|_| ())
}

/// Verifies rotated coverage and reports whether its cores can discharge a generic
/// contrast finding caused by cosmetic effects. The stronger contrast result does
/// not change the existing rotated coverage API's acceptance requirements.
pub fn verified_rotated_core_contrast(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    region: &crate::typeset::TypesetRegion,
    style: &crate::typestyle::TextStyle,
    clean: &RgbImage,
    rendered: &RgbImage,
    rtl_target: bool,
) -> Result<bool> {
    Ok(
        rotated_native_contrast(shaper, target, region, style, clean, rendered, rtl_target)?
            == NativeContrast::Readable,
    )
}

/// Verifies rotated cluster coverage and measures contrast inside the delivered effect.
pub fn rotated_native_contrast(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    region: &crate::typeset::TypesetRegion,
    style: &crate::typestyle::TextStyle,
    clean: &RgbImage,
    rendered: &RgbImage,
    rtl_target: bool,
) -> Result<NativeContrast> {
    check_rotated_ink(
        shaper,
        target,
        region,
        style,
        (clean, rendered),
        rtl_target,
        true,
    )
}

fn check_rotated_ink(
    shaper: &mut crate::typefont::Shaper,
    target: &str,
    region: &crate::typeset::TypesetRegion,
    style: &crate::typestyle::TextStyle,
    (clean, rendered): (&RgbImage, &RgbImage),
    rtl_target: bool,
    check_final_surround: bool,
) -> Result<NativeContrast> {
    use crate::{mask_bounds, typefit, typestyle};

    same_geometry(clean.dimensions(), rendered.dimensions())?;
    if region.font != shaper.font_proof(style)? {
        return Err(VisionError::invalid(
            "rotated lettering font proof does not match the selected face",
        ));
    }
    let b = region.ink_box.checked(clean.dimensions())?;
    let angle = region.angle_deg;
    if !angle.is_finite() || !(typestyle::MIN_ROTATION_DEG..=45.0).contains(&angle.abs()) {
        return Err(VisionError::invalid("invalid rotated lettering angle"));
    }
    if missing_line_text(target, &region.lines).is_some() {
        return Err(VisionError::invalid(
            "rotated lines do not match the target text",
        ));
    }
    let rtl = bidi::should_shape_rtl(target, rtl_target);
    let mut lines = Vec::new();
    let mut clusters = Vec::new();
    for line in &region.lines {
        line.bbox.checked(clean.dimensions())?;
        let shaped = shaper.draw_in_direction(&line.text, region.font_size, style, rtl)?;
        let ink = if style.italic {
            typestyle::italicize(&shaped.pixels)
        } else {
            shaped.pixels
        };
        if ink.dimensions() != (line.bbox.width(), line.bbox.height()) {
            return Err(VisionError::invalid(
                "rotated line bounds do not match the shaped ink",
            ));
        }
        clusters.extend(
            shaped
                .cluster_ink
                .into_iter()
                .filter(|cluster| !cluster.is_empty())
                .map(|cluster| {
                    cluster
                        .into_iter()
                        .map(|(x, y)| {
                            let dx = if style.italic {
                                typestyle::italic_shift(ink.height(), y)
                            } else {
                                0
                            };
                            (line.bbox.x() + x + dx, line.bbox.y() + y)
                        })
                        .collect::<Vec<_>>()
                }),
        );
        lines.push((line.clone(), ink));
    }
    let extent = lines
        .iter()
        .map(|(line, _)| line.bbox)
        .reduce(Rect::union)
        .ok_or_else(|| VisionError::invalid("missing rotated lines"))?;
    let rotated = typefit::rotate_line_ink(&lines, extent, angle);
    let tight = mask_bounds(&rotated)
        .ok_or_else(|| VisionError::invalid("missing expected rotated ink"))?;
    let border = region.outline_px;
    let [dx, dy] = if style.shadow {
        typestyle::shadow_offset(angle)
    } else {
        [0, 0]
    };
    if border > typestyle::MAX_OUTLINE_RADIUS
        || b.width() != tight.width() + 2 * border + dx.unsigned_abs() as u32
        || b.height() != tight.height() + 2 * border + dy.unsigned_abs() as u32
    {
        return Err(VisionError::invalid(
            "rotated ink does not fit its recorded footprint",
        ));
    }
    let glyph_x = b.x() + border + (-dx).max(0) as u32;
    let glyph_y = b.y() + border + (-dy).max(0) as u32;
    let mut coverage = GrayImage::new(rotated.width(), rotated.height());
    let (mut expected, mut changed, mut contrasting) = (0_u64, 0_u64, 0_u64);
    for (x, y, alpha) in rotated.enumerate_pixels().filter(|(_, _, p)| p[0] != 0) {
        let x_page = glyph_x + (x - tight.x());
        let y_page = glyph_y + (y - tight.y());
        let before = clean.get_pixel(x_page, y_page);
        let after = rendered.get_pixel(x_page, y_page);
        let present = qachecks::pixel_changed(before, after);
        coverage.get_pixel_mut(x, y)[0] = u8::from(present);
        if alpha[0] >= 64 {
            expected += 1;
            changed += u64::from(present);
            contrasting += u64::from(present && rgb_contrast(before.0, after.0) >= 3.0);
        }
    }
    if expected == 0 || changed * 5 < expected * 3 {
        return Err(VisionError::invalid(
            "less than 60% of expected rotated ink is visible",
        ));
    }
    if contrasting < changed.div_ceil(10) {
        return Err(VisionError::invalid(
            "rotated lettering has less than 3:1 core-stroke contrast",
        ));
    }

    // Forward-map the source cluster cores into the same canvas used by the renderer.
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let center = |size| (f64::from(size) - 1.0) * 0.5;
    for cluster in clusters {
        let present = cluster
            .iter()
            .filter(|&&(x, y)| {
                let x = f64::from(x - extent.x()) - center(extent.width());
                let y = f64::from(y - extent.y()) - center(extent.height());
                let rx = (cos * x - sin * y + center(rotated.width())).round() as u32;
                let ry = (sin * x + cos * y + center(rotated.height())).round() as u32;
                coverage
                    .get_pixel_checked(rx, ry)
                    .is_some_and(|pixel| pixel[0] != 0)
            })
            .count();
        if present * 5 < cluster.len() * 3 {
            return Err(VisionError::invalid(
                "a shaped cluster is missing rotated ink",
            ));
        }
    }
    if !check_final_surround {
        return Ok(NativeContrast::Inconclusive);
    }

    let glyphs = Rect([glyph_x, glyph_y, tight.width(), tight.height()]);
    let surround = final_surround(&rotated, [tight.x(), tight.y()], glyphs, rendered)?;
    let mut samples = CoreSamples::default();
    for (x, y, _) in rotated
        .enumerate_pixels()
        .filter(|&(_, _, alpha)| alpha[0] >= 64)
    {
        let x = glyph_x + (x - tight.x());
        let y = glyph_y + (y - tight.y());
        samples.observe(
            clean.get_pixel(x, y),
            rendered.get_pixel(x, y),
            &surround,
            [x, y],
        );
    }
    Ok(samples.verdict())
}
