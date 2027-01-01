use super::*;

pub fn fullpage(path: &Path, id: &str, model: String, all_regions: bool) -> Result<Value> {
    use fullpage_edit::{FullPageEditRequest, FullPageReplacement, RegionKind};
    let document = ir::load_doc(path).map_err(failed)?;
    let root = ir::doc_dir(path);
    let page = document
        .find_page(id)
        .ok_or_else(|| usage("unknown page"))?;
    let clean_path = page
        .cleaned
        .as_deref()
        .ok_or_else(|| failed("run clean --bubbles-only first"))?;
    let source = original(&root, page)?;
    if let Some(finding) = revayat_ir::certify::certify_cleaning(&root, page)
        .map_err(failed)?
        .first()
    {
        return Err(failed(format!("{}: {}", finding.code, finding.detail)));
    }
    let cleaned_page_path = asset(&root, clean_path)?;
    let cleaned = images::load_image(&cleaned_page_path, MAX_PAGE_PIXELS).map_err(failed)?;
    if (cleaned.width(), cleaned.height()) != (page.width, page.height) {
        return Err(failed(format!(
            "cleaned page dimensions do not match expected {}x{}; re-run clean",
            page.width, page.height
        )));
    }
    drop(cleaned);
    let panels = page_panels(page)?;
    let neighbors = on_art_bounds(page)?;
    let source_lang = document.meta.get("source_language").and_then(Value::as_str);
    let replacements = page
        .regions
        .iter()
        .filter(|r| {
            !protected_japanese(source_lang, r)
                && regions::translatable(r, document.policy())
                && !regions::uses_gloss(r, document.policy())
                && !r.target_text.trim().is_empty()
        })
        .map(|r| {
            let enclosed = resolve_balloon(&source, r, &panels, &neighbors, None)?.is_some();
            let bbox = bounds(r)?;
            Ok(
                (all_regions || (!enclosed && !bubble_kind(r))).then(|| FullPageReplacement {
                    id: r.id.clone(),
                    source_text: r.source_text.clone(),
                    target_persian: r.target_text.clone(),
                    bbox,
                    location_cue: format!(
                        "Region {}, reading position {}",
                        r.id,
                        if r.reading_order > 0 {
                            r.reading_order.to_string()
                        } else {
                            "unknown".to_owned()
                        }
                    ),
                    style_cue: r
                        .extra
                        .get("style")
                        .and_then(Value::as_str)
                        .unwrap_or("Match the weight and emphasis of the source lettering")
                        .to_owned(),
                    kind: match r.kind.as_str() {
                        "sfx" => RegionKind::Sfx,
                        "title" => RegionKind::Title,
                        _ if enclosed || bubble_kind(r) => RegionKind::Balloon,
                        _ => RegionKind::OnArt,
                    },
                }),
            )
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let request = FullPageEditRequest {
        page_id: id.into(),
        cleaned_page_path,
        original_page_path: asset(&root, &page.image)?,
        page_size: [page.width, page.height],
        model_id: model,
        replacements,
    };
    Ok(json!(
        fullpage_edit::build_fullpage_prompt(&request).map_err(failed)?
    ))
}
