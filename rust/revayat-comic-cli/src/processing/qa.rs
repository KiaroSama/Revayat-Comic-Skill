use super::lettering::{excluded_balloon_regions, protected_japanese, read_mask};
use super::*;
use revayat_vision::qa;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const MISSING_GLYPH_COVERAGE: &str = "missing-glyph-coverage";
const MISSING_TYPESET_PROOF: &str = "missing-typeset-proof";
const PENDING_REGION: &str = "pending-region";

fn source_words(text: &str) -> Vec<String> {
    text.nfc()
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric() && !is_combining_mark(c))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn matching_source(dropped: &[String], active: &[String]) -> bool {
    if dropped.is_empty() || active.is_empty() {
        return false;
    }
    // A duplicate must retain the complete phrase, including order and repeated words.
    active.windows(dropped.len()).any(|words| words == dropped)
}

fn covered_by_translation(
    page: &PageRecord,
    dropped: &RegionRecord,
    policy: &str,
    source_lang: Option<&str>,
) -> Result<bool> {
    let duplicate_of = match dropped.extra.get("duplicate_of") {
        None => None,
        Some(Value::String(id)) if !id.trim().is_empty() => Some(id.as_str()),
        Some(_) => return Ok(false),
    };
    let area = bounds(dropped)?;
    let dropped_words = source_words(&dropped.source_text);
    for other in &page.regions {
        if duplicate_of.is_some_and(|id| other.id != id) {
            continue;
        }
        let covered = regions::translatable(other, policy)
            && !other.target_text.trim().is_empty()
            && !protected_japanese(source_lang, other)
            && (duplicate_of.is_none()
                || regions::region_state(other, policy).map_err(failed)?
                    == regions::RegionState::Translated)
            && area.intersection(bounds(other)?) == Some(area)
            && matching_source(&dropped_words, &source_words(&other.source_text));
        if covered || duplicate_of.is_some() {
            return Ok(covered);
        }
    }
    Ok(false)
}

fn visible_rgb(image: &DynamicImage, alpha: Option<&GrayImage>) -> RgbImage {
    let mut rgb = image.to_rgb8();
    if let Some(alpha) = alpha.filter(|mask| mask.dimensions() == rgb.dimensions()) {
        for (pixel, &visibility) in rgb.pixels_mut().zip(alpha.iter()) {
            if visibility == 0 {
                *pixel = image::Rgb([0; 3]);
            }
        }
    }
    rgb
}

fn page_alpha(image: &DynamicImage) -> Option<GrayImage> {
    let classify = |value, max| {
        image::Luma([if value == 0 {
            0
        } else if value == max {
            255
        } else {
            128
        }])
    };
    let (w, h) = (image.width(), image.height());
    match image {
        DynamicImage::ImageRgba8(samples) => Some(GrayImage::from_fn(w, h, |x, y| {
            classify(u16::from(samples.get_pixel(x, y)[3]), 255)
        })),
        DynamicImage::ImageLumaA8(samples) => Some(GrayImage::from_fn(w, h, |x, y| {
            classify(u16::from(samples.get_pixel(x, y)[1]), 255)
        })),
        DynamicImage::ImageRgba16(samples) => Some(GrayImage::from_fn(w, h, |x, y| {
            classify(samples.get_pixel(x, y)[3], u16::MAX)
        })),
        DynamicImage::ImageLumaA16(samples) => Some(GrayImage::from_fn(w, h, |x, y| {
            classify(samples.get_pixel(x, y)[1], u16::MAX)
        })),
        _ => None,
    }
}

pub fn qa(path: &Path, strict: bool) -> Result<Value> {
    let document = ir::load_doc(path).map_err(failed)?;
    let root = ir::doc_dir(path);
    let mut findings = Vec::new();
    let mut changed = 0;
    let mut errors = 0;
    let mut warnings = 0;
    let (mut shaper, _) = super::fonts::lettering_shaper(&root, &document, &[])?;
    for finding in revayat_ir::certify::certify_publication(&root, &document).map_err(failed)? {
        findings.push(json!(finding));
        if strict {
            errors += 1;
        } else {
            warnings += 1;
        }
    }
    for page in &document.pages {
        let native = original_native(&root, page)?;
        let image = native.to_rgb8();
        let alpha = page_alpha(&native);
        let visible_original = alpha
            .as_ref()
            .map(|alpha| visible_rgb(&native, Some(alpha)));
        let native_clean = page
            .cleaned
            .as_deref()
            .map(|path| -> Result<DynamicImage> {
                images::load_image(&asset(&root, path)?, MAX_PAGE_PIXELS).map_err(failed)
            })
            .transpose()?;
        let clean = visible_rgb(native_clean.as_ref().unwrap_or(&native), alpha.as_ref());
        let native_rendered = page
            .rendered
            .as_deref()
            .map(|path| -> Result<DynamicImage> {
                images::load_image(&asset(&root, path)?, MAX_PAGE_PIXELS).map_err(failed)
            })
            .transpose()?;
        let rendered = native_rendered
            .as_ref()
            .map(|page| visible_rgb(page, alpha.as_ref()));
        let source_lang = document.meta.get("source_language").and_then(Value::as_str);
        let preserved = protection::Preserved::read(&root, page, document.policy(), source_lang)?;
        let mask = preserved.clip(read_mask(
            &root,
            page,
            if rendered.is_some() {
                "authorized_mask"
            } else {
                "clean_mask"
            },
        )?);
        let native_changed = images::count_changed_outside_mask(
            &native,
            native_rendered
                .as_ref()
                .or(native_clean.as_ref())
                .unwrap_or(&native),
            &mask,
        )
        .map_err(failed)?
        .max(
            images::count_changed_outside_mask(
                &native,
                native_clean.as_ref().unwrap_or(&native),
                &mask,
            )
            .map_err(failed)?,
        );
        let mut regions = Vec::new();
        let mut native_contrast = Vec::new();
        let panels = page_panels(page)?;
        let rtl_target =
            ir::is_rtl_language(document.meta.get("target_language").and_then(Value::as_str));
        let neighbors = on_art_bounds(page)?;
        for region in &page.regions {
            if let Some(lines) = region.extra.get("restored_lines") {
                let lines = lines
                    .as_array()
                    .filter(|lines| (1..=16).contains(&lines.len()))
                    .ok_or_else(|| {
                        failed(format!("{}: expected 1–16 restored lines", region.id))
                    })?;
                for (index, line) in lines.iter().enumerate() {
                    let line = serde_json::from_value(line.clone()).map_err(failed)?;
                    let proof = revayat_vision::qachecks::check_restored_line(&image, &clean, line)
                        .map_err(failed)?;
                    if !proof.passes() {
                        findings.push(json!({
                            "code":"restored-line-discontinuity", "page":page.id,
                            "region":region.id, "line":index + 1, "detail":proof
                        }));
                        if strict {
                            errors += 1;
                        } else {
                            warnings += 1;
                        }
                    }
                }
            }
            if region.dropped || region.state == Some(regions::RegionState::Dropped) {
                let has_duplicate = region.extra.contains_key("duplicate_of");
                let needs_review = !protected_japanese(source_lang, region)
                    && region.source_text.chars().any(char::is_alphabetic)
                    && region
                        .extra
                        .get("drop_reason")
                        .and_then(Value::as_str)
                        .is_none_or(|s| s.trim().is_empty());
                if (has_duplicate || needs_review)
                    && !covered_by_translation(page, region, document.policy(), source_lang)?
                {
                    let detail = if has_duplicate {
                        "duplicate_of must identify an active translated region on this page that covers the full rectangle and source text".into()
                    } else {
                        format!(
                            "dropped region contains untranslated source text {:?}; translate it or set extra.drop_reason",
                            region.source_text
                        )
                    };
                    findings.push(json!({"code":"dropped-source-text", "page":page.id, "region":region.id, "detail":detail}));
                    if strict {
                        errors += 1;
                    } else {
                        warnings += 1;
                    }
                }
                continue;
            }
            if protected_japanese(source_lang, region) {
                let tampered = editable(region, document.policy())
                    || !region.target_text.trim().is_empty()
                    || region.erase
                    || region.state == Some(regions::RegionState::Erased)
                    || rendered.as_ref().is_some_and(|final_page| {
                        bounds(region).ok().is_some_and(|b| {
                            (b.y()..b.bottom().min(image.height())).any(|y| {
                                (b.x()..b.right().min(image.width())).any(|x| {
                                    preserved.protects(&region.id, x, y)
                                        && revayat_vision::qachecks::pixel_changed(
                                            image.get_pixel(x, y),
                                            final_page.get_pixel(x, y),
                                        )
                                })
                            })
                        })
                    });
                if tampered {
                    findings.push(json!({"code":"protected-japanese-modified","page":page.id,"region":region.id}));
                    if strict {
                        errors += 1;
                    } else {
                        warnings += 1;
                    }
                }
                continue;
            }
            if !editable(region, document.policy()) {
                continue;
            }
            if regions::region_state(region, document.policy()).map_err(failed)?
                == revayat_ir::RegionState::Pending
            {
                findings.push(json!({"code":PENDING_REGION,"page":page.id,"region":region.id}));
                if strict {
                    errors += 1;
                } else {
                    warnings += 1;
                }
            }
            if region.target_text.is_empty() {
                if region.erase || region.state == Some(regions::RegionState::Erased) {
                    regions.push(qa::QaRegion {
                        id: &region.id,
                        target: "",
                        balloon: resolve_balloon(&image, region, &panels, &neighbors, None)?,
                        ink_box: None,
                        font_size: None,
                        line_height: None,
                    });
                }
                continue;
            }
            let status = region.typeset.get("status").and_then(Value::as_str);
            if rendered.is_none() || !matches!(status, Some("fit" | "external")) {
                findings
                    .push(json!({"code":MISSING_TYPESET_PROOF,"page":page.id,"region":region.id}));
                if strict {
                    errors += 1;
                } else {
                    warnings += 1;
                }
            }
            let native_fit = status == Some("fit");
            let mut style = region
                .extra
                .get("style")
                .and_then(Value::as_str)
                .map_or_else(
                    || Ok(Default::default()),
                    revayat_vision::typestyle::style_flags,
                )
                .map_err(failed)?;
            if region.typeset.get("weight").and_then(Value::as_str) == Some("medium") {
                style.medium = true;
            }
            let recorded_font = region.typeset.get("font");
            let matching_font = if native_fit {
                let expected_font = shaper
                    .font_proof(&style)
                    .map_err(failed)?
                    .map(|font| json!(font));
                recorded_font == expected_font.as_ref()
            } else {
                recorded_font.is_none()
            };
            if !matching_font {
                errors += 1;
                let detail = if status == Some("external") {
                    "External lettering carries a native font receipt. Rerun typeset."
                } else {
                    "Lettering font proof is missing or out of date. Rerun typeset."
                };
                findings.push(json!({
                    "code": MISSING_TYPESET_PROOF,
                    "page": page.id,
                    "region": region.id,
                    "detail": detail,
                }));
            }
            let mut opaque_ink = true;
            if let (Some(alpha), Some(final_page), Some(ink)) =
                (&alpha, &rendered, region.typeset.get("ink_box"))
            {
                let ink: Rect = serde_json::from_value(ink.clone()).map_err(failed)?;
                if final_page.dimensions() == clean.dimensions()
                    && final_page.dimensions() == alpha.dimensions()
                    && let Ok(ink) = ink.checked(alpha.dimensions())
                {
                    let pixels = || {
                        (ink.y()..ink.bottom())
                            .flat_map(|y| (ink.x()..ink.right()).map(move |x| (x, y)))
                    };
                    opaque_ink = pixels().all(|(x, y)| alpha.get_pixel(x, y)[0] == 255);
                    if pixels().any(|(x, y)| {
                        alpha.get_pixel(x, y)[0] == 128
                            && clean.get_pixel(x, y) != final_page.get_pixel(x, y)
                    }) {
                        errors += 1;
                        findings.push(json!({"code":"low-contrast", "page":page.id, "region":region.id,
                            "detail":"Review the partially transparent lettering on its intended background."}));
                    }
                }
            }
            if let Some(final_page) = &rendered
                && native_fit
                && matching_font
            {
                let angle_deg = region
                    .typeset
                    .get("angle_deg")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as f32;
                let rotated = angle_deg.abs() >= revayat_vision::typestyle::MIN_ROTATION_DEG;
                let cosmetic_effect = region
                    .typeset
                    .get("outline_px")
                    .and_then(Value::as_u64)
                    .is_some_and(|radius| {
                        (1..=u64::from(revayat_vision::typestyle::MAX_OUTLINE_RADIUS))
                            .contains(&radius)
                    })
                    || style.shadow;
                let missing = if rotated {
                    let placement =
                        serde_json::from_value(json!(region.typeset)).map_err(failed)?;
                    qa::rotated_native_contrast(
                        &mut shaper,
                        &region.target_text,
                        &placement,
                        &style,
                        &clean,
                        final_page,
                        rtl_target,
                    )
                    .map(|contrast| {
                        if cosmetic_effect && opaque_ink {
                            native_contrast.push((region.id.as_str(), contrast));
                        }
                        0
                    })
                } else {
                    let lines = region
                        .typeset
                        .get("lines")
                        .cloned()
                        .map_or_else(|| Ok(Vec::new()), serde_json::from_value)
                        .map_err(failed)?;
                    let size = region
                        .typeset
                        .get("font_size")
                        .and_then(Value::as_f64)
                        .unwrap_or_default() as f32;
                    let missing = qa::missing_clusters_in_direction(
                        &mut shaper,
                        &region.target_text,
                        &lines,
                        size,
                        &style,
                        &clean,
                        final_page,
                        rtl_target,
                    );
                    if cosmetic_effect
                        && opaque_ink
                        && matches!(missing, Ok(0))
                        && let Ok(contrast) = qa::native_contrast_in_direction(
                            &mut shaper,
                            &region.target_text,
                            &lines,
                            size,
                            &style,
                            (&clean, final_page),
                            rtl_target,
                        )
                    {
                        native_contrast.push((region.id.as_str(), contrast));
                    }
                    missing
                };
                if !matches!(missing, Ok(0)) {
                    errors += 1;
                    findings.push(json!({"code":MISSING_GLYPH_COVERAGE, "page":page.id, "region":region.id, "detail":missing.map_or_else(|err| err.to_string(), |count| format!("{count} shaped clusters have no matching ink"))}));
                }
            }
            regions.push(qa::QaRegion {
                id: &region.id,
                target: &region.target_text,
                balloon: resolve_balloon(&image, region, &panels, &neighbors, None)?,
                ink_box: region
                    .typeset
                    .get("ink_box")
                    .map(|b| serde_json::from_value(b.clone()))
                    .transpose()
                    .map_err(failed)?,
                font_size: region
                    .typeset
                    .get("font_size")
                    .and_then(Value::as_f64)
                    .map(|n| n as f32),
                line_height: region
                    .typeset
                    .get("line_height")
                    .and_then(Value::as_f64)
                    .map(|n| n as f32),
            });
        }
        let acknowledged = page
            .regions
            .iter()
            .map(review::acknowledged)
            .collect::<Vec<_>>();
        let spans = page
            .regions
            .iter()
            .map(review::acknowledged_spans)
            .collect::<Vec<_>>();
        let reviews = page
            .regions
            .iter()
            .enumerate()
            .map(|(index, region)| qa::QaTextReview {
                region: &region.id,
                acknowledged: &acknowledged[index],
                spans: spans[index].as_deref(),
            })
            .collect::<Vec<_>>();
        let mut result = qa::run_strict_qa_with_alpha(
            qa::QaPage {
                original: visible_original.as_ref().unwrap_or(&image),
                cleaned: &clean,
                final_image: rendered.as_ref().unwrap_or(&clean),
                authorized: &mask,
                regions: &regions,
            },
            &reviews,
            page.extra.get("optical_clearance").and_then(Value::as_bool) == Some(true),
            alpha.as_ref(),
        )
        .map_err(failed)?;
        for (region, contrast) in native_contrast {
            result.apply_native_contrast(region, contrast);
        }
        let excluded = excluded_balloon_regions(page, document.policy(), source_lang)?;
        for finding in &mut result.findings {
            if finding.code != "balloon-ink-survives" {
                continue;
            }
            let Some(balloon) = regions
                .iter()
                .find(|region| finding.region.as_deref() == Some(region.id))
                .and_then(|region| region.balloon)
            else {
                continue;
            };
            let original = visible_original.as_ref().unwrap_or(&image);
            let interior = revayat_vision::qachecks::balloon_cleanup_interior(original, balloon)
                .map_err(failed)?;
            let Some(ink) = remaining_excluded_balloon_ink(
                original,
                &clean,
                interior,
                &excluded,
                balloon.dark,
            ) else {
                continue;
            };
            if ink == 0 {
                finding.code.clear();
                result.errors -= 1;
            } else {
                finding.detail = format!("{ink} ink pixels remain in the cleared balloon");
            }
        }
        result.findings.retain(|finding| !finding.code.is_empty());
        if native_changed > result.artwork_pixels_changed {
            errors += 1;
            findings.push(json!({"code":"artwork-changed","page":page.id,"detail":format!("{native_changed} pixels changed outside authorized masks, including native precision and alpha")}));
        }
        errors += result.errors;
        warnings += result.warnings;
        changed += native_changed;
        findings.extend(
            result
                .findings
                .into_iter()
                .map(|finding| json!({"page":page.id,"finding":finding})),
        );
    }
    Ok(
        json!({"ok":errors == 0 && (!strict || warnings == 0),"errors":errors,"warnings":warnings,"artwork_pixels_changed":changed,"findings":findings}),
    )
}

// Only reconsider an existing finding if the exclusions removed safe pixels.
// Measure both paper references in the same remaining interior: removing bright
// paper can make faint surviving ink blend into a candidate-only paper mean.
fn remaining_excluded_balloon_ink(
    original: &RgbImage,
    clean: &RgbImage,
    mut interior: masks::RegionMask,
    excluded: &[Rect],
    dark: bool,
) -> Option<usize> {
    let before = interior.pixels.iter().filter(|&&m| m != 0).count();
    interior.exclude(excluded);
    if before == interior.pixels.iter().filter(|&&m| m != 0).count() {
        return None;
    }
    let b = interior.bounds;
    let gray = |image: &RgbImage| {
        let crop = image::imageops::crop_imm(image, b.x(), b.y(), b.width(), b.height()).to_image();
        masks::page_luminance(&crop)
    };
    let normalized = |p: u8| u64::from(if dark { 255 - p } else { p });
    let mean = |gray: &GrayImage| {
        let (sum, count) = gray
            .iter()
            .zip(interior.pixels.iter())
            .filter_map(|(&p, &m)| {
                let luma = normalized(p);
                (m != 0 && luma > 185).then_some(luma)
            })
            .fold((0u64, 0u64), |(sum, count), v| (sum + v, count + 1));
        sum.checked_div(count)
    };
    let candidate = gray(clean);
    let candidate_paper = mean(&candidate)?;
    let source_paper = mean(&gray(original));
    let ink_count = |paper: u64| {
        candidate
            .iter()
            .zip(interior.pixels.iter())
            .filter(|&(&p, &m)| m != 0 && paper.abs_diff(normalized(p)) >= 38)
            .count()
    };
    let ink = ink_count(candidate_paper);
    Some(source_paper.map_or(ink, |paper| ink.max(ink_count(paper))))
}

#[cfg(test)]
mod contract_tests {
    use super::*;

    #[test]
    fn source_words_keep_marks_that_nfc_does_not_compose() {
        assert_eq!(source_words("A\u{20dd}B"), ["a\u{20dd}b"]);
    }

    #[test]
    fn cli_qa_findings_have_documented_recovery_actions() {
        let guide = include_str!("../../../../skills/revayat-comic/SKILL.md");
        for code in [
            MISSING_GLYPH_COVERAGE,
            MISSING_TYPESET_PROOF,
            PENDING_REGION,
        ] {
            assert!(
                guide.contains(&format!("| `{code}` |")),
                "undocumented QA code: {code}"
            );
        }
    }

    #[test]
    fn exclusion_recheck_preserves_faded_ink_in_both_balloon_polarities() {
        for dark in [false, true] {
            let pixel = |v| image::Rgb([if dark { 255 - v } else { v }; 3]);
            let original = RgbImage::from_fn(40, 40, |x, _| {
                pixel(if x >= 38 { 20 } else { 245 })
            });
            let cleaned = RgbImage::from_fn(40, 40, |x, _| {
                pixel(if x >= 38 { 205 } else { 245 })
            });
            let interior = || masks::RegionMask {
                bounds: Rect([0, 0, 40, 40]),
                pixels: GrayImage::from_pixel(40, 40, Luma([255])),
            };
            let exclude_paper = [Rect([0, 0, 35, 40])];
            let check = |source, candidate, exclusions: &[Rect]| {
                remaining_excluded_balloon_ink(source, candidate, interior(), exclusions, dark)
            };
            assert_eq!(check(&original, &cleaned, &exclude_paper), Some(80));
            let blank = RgbImage::from_pixel(40, 40, pixel(245));
            assert_eq!(check(&original, &blank, &exclude_paper), Some(0));
            assert_eq!(check(&original, &original, &[Rect([38, 0, 2, 40])]), Some(0));
            assert_eq!(check(&original, &cleaned, &[]), None);
            assert_eq!(check(&original, &cleaned, &[Rect([40, 0, 2, 40])]), None);
            assert_eq!(check(&original, &cleaned, &[Rect([0, 0, 40, 40])]), None);
            let no_paper = RgbImage::from_pixel(40, 40, pixel(20));
            assert_eq!(check(&original, &no_paper, &exclude_paper), None);
            assert_eq!(check(&no_paper, &cleaned, &exclude_paper), Some(0));
        }
    }
}
