pub use crate::replies::{Block, Reply, parse_worksheet as parse};
use crate::replies::{apply, field_lines, reply_digest, restamp};
mod reply_files;
use crate::worksheet_paths::worksheet_folder;
use crate::{
    ComicDocument, IrError, PageRecord, RegionRecord, ir, regions, review, stages, workspace,
};
use reply_files::ReplyFiles;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

pub const STAMP_SCHEME: &str = "2";

fn content_fingerprint(page: &PageRecord) -> String {
    let regions: Vec<_> = page
        .regions
        .iter()
        .map(|region| {
            json!({
                "id": region.id,
                "source": region.source_text,
                "source_revision": region.extra.get("source_revision"),
                "shown": region.target_text,
                "full": region.extra.get("target_full"),
                "speaker": region.speaker,
                "style": region.extra.get("style"),
                "polarity": region.extra.get("polarity"),
                "proposed": region.extra.get("proposed"),
                "actions": regions::actions(region),
                "notes": region.review,
                "review_ack": region.extra.get("review_ack"),
                "review_ack_text": region.extra.get("review_ack_text"),
                "review_ack_compression": region.extra.get("review_ack_compression"),
                "review_ack_spans": region.extra.get("review_ack_spans"),
            })
        })
        .collect();
    let mut content = json!({
        "geometry": ir::page_fingerprint(page),
        "size": [page.width, page.height],
        "regions": regions,
    });
    // Derived masks and lettering evidence do not change the worksheet content.
    content.sort_all_objects();
    ir::sha256_bytes(content.to_string().as_bytes())
}

fn header(text: &mut String, key: &str, value: &str) {
    let _ = writeln!(
        text,
        "# {key}: {}",
        value.replace(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'], " ")
    );
}

fn glossary_header(doc: &ComicDocument) -> Result<String, IrError> {
    let mut text = String::new();
    for decision in crate::glossary::locked_entries(doc)?.into_iter().take(40) {
        let mut line = format!("{} = {}", decision.term, decision.target);
        if decision.sources.len() > 1 {
            let _ = write!(line, " | aliases: {}", decision.sources[1..].join(", "));
        }
        if decision.targets.len() > 1 {
            let _ = write!(line, " | forms: {}", decision.targets[1..].join(", "));
        }
        header(&mut text, "glossary", &line);
    }
    Ok(text)
}

pub fn page_worksheet(doc: &ComicDocument, page: &PageRecord) -> Result<String, IrError> {
    Ok(render_page(doc, page, &glossary_header(doc)?))
}

fn render_page(doc: &ComicDocument, page: &PageRecord, glossary: &str) -> String {
    let title = doc
        .meta
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("comic");
    let mut text = format!(
        "# title: {title} | page {} ({} of {})\n# fingerprint: {}\n# content-fingerprint: {}\n# scheme: {STAMP_SCHEME}\n# Add Persian after fa: and keep the region IDs.\n",
        page.id,
        page.index.saturating_add(1),
        doc.pages.len(),
        ir::page_fingerprint(page),
        content_fingerprint(page),
        title = title.replace(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'], " ")
    );
    if let Some(path) = page.extra.get("overview").and_then(Value::as_str) {
        header(&mut text, "overview", path);
    }
    if let Some(sheets) = page.extra.get("sheets").and_then(Value::as_array) {
        let paths = sheets.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        header(&mut text, "sheets", &paths.join(", "));
    }
    if let Some(scale) = page.extra.get("overview_scale").and_then(Value::as_f64) {
        header(&mut text, "scale", &scale.to_string());
    }
    header(
        &mut text,
        "source_language",
        doc.meta
            .get("source_language")
            .and_then(Value::as_str)
            .unwrap_or("auto"),
    );
    header(
        &mut text,
        "reading_direction",
        doc.meta
            .get("reading_direction")
            .and_then(Value::as_str)
            .unwrap_or("rtl"),
    );
    header(&mut text, "sfx_policy", doc.policy());
    text.push_str(glossary);
    for region in regions::reading_order(page) {
        let _ = writeln!(
            text,
            "\n@@ {} {} {}",
            region.id, region.kind, region.orientation
        );
        if region.detector == "free" && region.confidence < 0.5 {
            text.push_str("# LOW CONFIDENCE: review this detection against the source.\n");
        }
        text.push_str(&field_lines("src", &region.source_text));
        text.push_str(&field_lines("fa", &region.target_text));
        for (field, value) in [
            (
                "fa_full",
                region.extra.get("target_full").and_then(Value::as_str),
            ),
            ("speaker", region.speaker.as_deref()),
            ("style", region.extra.get("style").and_then(Value::as_str)),
            (
                "polarity",
                region.extra.get("polarity").and_then(Value::as_str),
            ),
        ] {
            if let Some(value) = value.filter(|s| !s.is_empty()) {
                text.push_str(&field_lines(field, value));
            }
        }
        let [dropped, kept, erased] = regions::actions(region);
        for (enabled, field) in [(kept, "keep"), (erased, "erase"), (dropped, "drop")] {
            if enabled {
                text.push_str(&field_lines(field, "yes"));
            }
        }
        for note in &region.review {
            text.push_str(&field_lines("note", note));
        }
        let carried = review::carried_acknowledgements(region);
        if !carried.is_empty() {
            text.push_str(&field_lines("reviewed", &carried.join(", ")));
        }
    }
    text
}

fn addresses(reply: &Reply, page: &PageRecord) -> Result<(), IrError> {
    let mut addressed = BTreeSet::new();
    for block in &reply.blocks {
        let id = if let Some(slug) = block.id.strip_prefix('+') {
            let Some(region) = page
                .regions
                .iter()
                .find(|r| r.extra.get("added_as").and_then(Value::as_str) == Some(slug))
            else {
                continue;
            };
            &region.id
        } else {
            &block.id
        };
        if !addressed.insert(id.as_str()) {
            return Err(IrError::refused("duplicate_regions", id));
        }
    }
    let expected: BTreeSet<_> = page.regions.iter().map(|r| r.id.as_str()).collect();
    if let Some(id) = addressed.difference(&expected).next() {
        return Err(IrError::refused("unknown_regions", *id));
    }
    if let Some(id) = expected.difference(&addressed).next() {
        return Err(IrError::refused("missing_regions", *id));
    }
    Ok(())
}
fn check_stamp(
    reply: &Reply,
    page: &PageRecord,
    document_stamp: Option<&str>,
) -> Result<(), IrError> {
    let Some(stamp) = &reply.fingerprint else {
        return Err(IrError::refused(
            "stale-worksheets",
            format!("{}: missing fingerprint", page.id),
        ));
    };
    if (stamp == &ir::page_fingerprint(page) || document_stamp == Some(stamp))
        && reply
            .content_fingerprint
            .as_deref()
            .is_none_or(|content| content == content_fingerprint(page))
    {
        return Ok(());
    }
    Err(IrError::refused(
        "stale-worksheets",
        format!(
            "{}: worksheet fingerprint no longer matches the page content or geometry",
            page.id
        ),
    ))
}

pub fn merge_page(page: &mut PageRecord, reply: &Reply) -> Result<(), IrError> {
    merge(page, reply, "keep", "rtl", None, false)
}
fn merge(
    page: &mut PageRecord,
    reply: &Reply,
    policy: &str,
    direction: &str,
    document_stamp: Option<&str>,
    force: bool,
) -> Result<(), IrError> {
    if !force {
        check_stamp(reply, page, document_stamp)?;
    }
    addresses(reply, page)?;
    let mut revised = page.clone();
    let mut ordinal = page
        .regions
        .iter()
        .filter_map(|r| r.id.strip_prefix(&page.id))
        .filter_map(|s| s.trim_start_matches('_').strip_prefix('r'))
        .filter_map(|s| s.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    for block in &reply.blocks {
        let region = if let Some(slug) = block.id.strip_prefix('+') {
            if let Some(index) = revised
                .regions
                .iter()
                .position(|r| r.extra.get("added_as").and_then(Value::as_str) == Some(slug))
            {
                &mut revised.regions[index]
            } else {
                if block.geometry()?.is_none() {
                    return Err(IrError::refused(
                        "bad_added_regions",
                        format!("{}: missing box", block.id),
                    ));
                }
                ordinal = ordinal
                    .checked_add(1)
                    .ok_or_else(|| IrError::refused("bad_added_regions", "region IDs exhausted"))?;
                let mut region = RegionRecord {
                    id: ir::region_id_for(&page.id, ordinal),
                    kind: block.kind.as_deref().unwrap_or("unknown").into(),
                    orientation: block.orientation.as_deref().unwrap_or("horizontal").into(),
                    detector: "worksheet".into(),
                    reading_order: revised
                        .regions
                        .iter()
                        .map(|r| r.reading_order)
                        .max()
                        .unwrap_or(0)
                        .saturating_add(1),
                    ..RegionRecord::default()
                };
                region.extra.insert("added_as".into(), json!(slug));
                revised.regions.push(region);
                revised
                    .regions
                    .last_mut()
                    .ok_or_else(|| IrError::refused("bad_added_regions", slug))?
            }
        } else {
            revised
                .regions
                .iter_mut()
                .find(|r| r.id == block.id)
                .ok_or_else(|| IrError::refused("unknown_regions", &block.id))?
        };
        apply(region, block, page.width, page.height)?;
        if regions::translatable(region, policy) && region.target_text.trim().is_empty() {
            return Err(IrError::refused("empty_translation", &region.id));
        }
    }
    if revised.regions.len() != page.regions.len()
        || revised
            .regions
            .iter()
            .zip(&page.regions)
            .any(|(new, old)| new.bbox != old.bbox)
    {
        ir::assign_reading_order(&mut revised, direction, 0.35)?;
    }
    revised
        .extra
        .insert("worksheet_digest".into(), json!(reply_digest(reply)?));
    revised.extra.insert("worksheet_clean".into(), json!(true));
    revised.extra.insert(
        "worksheet_content".into(),
        json!(content_fingerprint(&revised)),
    );
    *page = revised;
    Ok(())
}

fn reply_path(folder: &Path, id: &str, suffix: &str) -> Result<PathBuf, IrError> {
    if !id.starts_with('p') || id.len() < 2 || !id.as_bytes()[1..].iter().all(u8::is_ascii_digit) {
        return Err(IrError::refused("invalid_page_id", id));
    }
    Ok(folder.join(format!("{id}.{suffix}")))
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksheetStatus {
    pub pending: Vec<String>,
    pub completed: Vec<String>,
    pub merged: Vec<String>,
    pub stale: Vec<String>,
}
fn already_applied(page: &PageRecord, reply: &Reply, digest: &str) -> bool {
    page.extra.get("worksheet_digest").and_then(Value::as_str) == Some(digest)
        && page.extra.get("worksheet_clean") == Some(&json!(true))
        && page
            .extra
            .get("worksheet_content")
            .and_then(Value::as_str)
            .map_or_else(
                || reply.content_fingerprint.is_none(),
                |content| content == content_fingerprint(page),
            )
}

// A legacy reply may have changed only the dialogue. Its geometry stamp
// still matches after a crash, even though its content stamp was never written.
fn missing_saved_stamp(page: &PageRecord, reply: &Reply) -> bool {
    reply.content_fingerprint.is_none()
        && page
            .extra
            .get("worksheet_receipt")
            .and_then(|receipt| receipt.get("content_after"))
            .is_some()
}

fn protected_japanese_error(id: &str) -> IrError {
    IrError::refused(
        "protected_japanese_artwork",
        format!("{id}: Japanese kana/SFX on an English-source edition must be kept untouched"),
    )
}

fn check_protected_japanese(
    page: &PageRecord,
    source_language: Option<&str>,
    policy: &str,
) -> Result<(), IrError> {
    for region in &page.regions {
        if ir::foreign_script_guard(source_language, &region.source_text)
            == ir::ForeignScriptGuard::ProtectedJapanese
            && (regions::translatable(region, policy)
                || !region.target_text.trim().is_empty()
                || region
                    .extra
                    .get("target_full")
                    .and_then(Value::as_str)
                    .is_some_and(|text| !text.trim().is_empty())
                || region.erase
                || region.state == Some(regions::RegionState::Erased))
        {
            return Err(protected_japanese_error(&region.id));
        }
    }
    Ok(())
}

fn block_region<'a>(page: &'a PageRecord, block: &Block) -> Option<&'a RegionRecord> {
    page.regions.iter().find(|region| {
        block
            .id
            .strip_prefix('+')
            .map_or(region.id == block.id, |slug| {
                region.extra.get("added_as").and_then(Value::as_str) == Some(slug)
            })
    })
}

fn matches_reply_path(receipt: &Value, path: &Path) -> bool {
    receipt["path"]
        .as_str()
        .map(Path::new)
        .filter(|saved| saved.is_absolute())
        .is_some_and(|saved| {
            saved == path
                || fs::canonicalize(saved)
                    .is_ok_and(|saved| fs::canonicalize(path).is_ok_and(|current| current == saved))
        })
}

fn stamp_reply(
    raw: &str,
    reply: &Reply,
    page: &PageRecord,
    geometry: &str,
    content: &str,
) -> String {
    let reviews = reply
        .blocks
        .iter()
        .filter_map(|block| {
            block.value("reviewed")?;
            let region = block_region(page, block)?;
            Some((
                block.id.clone(),
                crate::review::carried_acknowledgements(region),
            ))
        })
        .collect();
    restamp(raw, geometry, content, &reviews)
}

pub fn status(doc_path: &Path, worksheets: Option<&Path>) -> Result<WorksheetStatus, IrError> {
    status_selected(doc_path, worksheets, None)
}

pub fn status_selected(
    doc_path: &Path,
    worksheets: Option<&Path>,
    selection: Option<&[String]>,
) -> Result<WorksheetStatus, IrError> {
    let doc_path = &fs::canonicalize(doc_path)?;
    let doc = ir::load_doc(doc_path)?;
    let folder = worksheet_folder(doc_path, &doc, worksheets);
    let mut result = WorksheetStatus::default();
    let stamp = ir::fingerprint(&doc);
    for page in workspace::selected_pages(&doc, selection)? {
        let path = reply_path(&folder, &page.id, "done.txt")?;
        if !path.is_file() {
            result.pending.push(page.id.clone());
            continue;
        }
        let reply = parse(&fs::read_to_string(path)?)?;
        let accepted = already_applied(page, &reply, &reply_digest(&reply)?);
        if check_stamp(&reply, page, Some(&stamp)).is_err()
            || (accepted && missing_saved_stamp(page, &reply))
        {
            result.stale.push(page.id.clone());
        } else if accepted {
            result.merged.push(page.id.clone());
        } else {
            result.completed.push(page.id.clone());
        }
    }
    Ok(result)
}
pub fn build_document(
    doc_path: &Path,
    worksheets: Option<&Path>,
    pages: Option<&[String]>,
    force: bool,
) -> Result<Vec<PathBuf>, IrError> {
    let doc_path = &fs::canonicalize(doc_path)?;
    let claim = workspace::workspace_lock(ir::doc_dir(doc_path), "worksheet")?;
    let mut loaded = workspace::LoadedDocument::open(doc_path)?;
    let doc = &loaded.document;
    let folder = worksheet_folder(doc_path, doc, worksheets);
    let selected = workspace::selected_pages(doc, pages)?;
    let stamp = ir::fingerprint(doc);
    let glossary = glossary_header(doc)?;
    let mut drafts = Vec::new();
    for page in selected {
        let done = reply_path(&folder, &page.id, "done.txt")?;
        if done.exists() && !force {
            check_stamp(&parse(&fs::read_to_string(done)?)?, page, Some(&stamp))?;
        }
        drafts.push((
            reply_path(&folder, &page.id, "txt")?,
            render_page(doc, page, &glossary),
        ));
    }
    let result = drafts.iter().map(|(path, _)| path.clone()).collect();
    for (path, text) in drafts {
        if fs::read_to_string(&path).ok().as_deref() != Some(&text) {
            ir::write_text(path, &text)?;
        }
    }
    if worksheets.is_some() && pages.is_none_or(|selection| !selection.is_empty()) {
        let recorded = json!(std::path::absolute(&folder)?);
        if loaded.document.meta.get("worksheets") != Some(&recorded) {
            loaded.document.meta.insert("worksheets".into(), recorded);
            loaded.save_claimed(&claim)?;
        }
    }
    Ok(result)
}
pub fn merge_document(
    doc_path: &Path,
    worksheets: Option<&Path>,
    selection: Option<&[String]>,
    force: bool,
) -> Result<Vec<String>, IrError> {
    let doc_path = &fs::canonicalize(doc_path)?;
    let claim = workspace::workspace_lock(ir::doc_dir(doc_path), "merge")?;
    let mut loaded = workspace::LoadedDocument::open(doc_path)?;
    let doc = &mut loaded.document;
    let selected: BTreeSet<_> = workspace::selected_pages(doc, selection)?
        .into_iter()
        .map(|p| p.id.clone())
        .collect();
    let folder = worksheet_folder(doc_path, doc, worksheets);
    let policy = doc.policy().to_owned();
    let source_lang = doc
        .meta
        .get("source_language")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let direction = doc
        .meta
        .get("reading_direction")
        .and_then(Value::as_str)
        .unwrap_or("rtl")
        .to_owned();
    let stamp = ir::fingerprint(doc);
    let mut files = ReplyFiles::default();
    let mut changed = Vec::new();
    for page in &mut doc.pages {
        if !selected.contains(&page.id) {
            continue;
        }
        let path = reply_path(&folder, &page.id, "done.txt")?;
        if !path.is_file() {
            return Err(IrError::refused(
                "missing_outputs",
                path.display().to_string(),
            ));
        }
        let raw = fs::read_to_string(&path)?;
        let reply = parse(&raw)?;
        addresses(&reply, page)?;
        for block in &reply.blocks {
            crate::replies::validate(block)?;
            let stored = block_region(page, block).map_or("", |region| &region.source_text);
            let proposed = block.value("src").unwrap_or(stored);
            let protected = |source| {
                ir::foreign_script_guard(source_lang.as_deref(), source)
                    == ir::ForeignScriptGuard::ProtectedJapanese
            };
            let target = ["fa", "fa_full"].iter().any(|field| {
                block
                    .value(field)
                    .is_some_and(|text| !text.trim().is_empty())
            });
            if protected(stored)
                && (proposed.trim().is_empty()
                    || target
                    || block.affirmative("erase")
                    || (proposed != stored
                        && !block.affirmative("keep")
                        && !block.affirmative("drop")))
            {
                return Err(protected_japanese_error(&block.id));
            }
            // These actions clear targets before the persisted region is checked.
            if ["keep", "drop", "erase"]
                .iter()
                .any(|action| block.affirmative(action))
                && protected(proposed)
                && target
            {
                return Err(protected_japanese_error(&block.id));
            }
        }
        let digest = reply_digest(&reply)?;
        let before = ir::page_fingerprint(page);
        let content_before = content_fingerprint(page);
        if let Some(receipt) = page.extra.get("worksheet_receipt")
            && receipt.get("input_digest").and_then(Value::as_str) == Some(&digest)
            && receipt["raw"] == ir::sha256_bytes(raw.as_bytes())
            && matches_reply_path(receipt, &path)
            && receipt["after"] == before
            && receipt["content_after"] == content_before
        {
            let stamped = stamp_reply(&raw, &reply, page, &before, &content_before);
            let stamped_reply = parse(&stamped)?;
            let stamped_digest = reply_digest(&stamped_reply)?;
            if already_applied(page, &stamped_reply, &stamped_digest) {
                check_protected_japanese(page, source_lang.as_deref(), &policy)?;
                files.queue_stamped(path, raw, Some(stamped));
                continue;
            }
        }
        if already_applied(page, &reply, &digest) {
            check_protected_japanese(page, source_lang.as_deref(), &policy)?;
            if check_stamp(&reply, page, Some(&stamp)).is_err() || missing_saved_stamp(page, &reply)
            {
                let receipt = page
                    .extra
                    .get("worksheet_receipt")
                    .ok_or_else(|| IrError::refused("stale-worksheets", &page.id))?;
                if receipt["after"] != before
                    || receipt
                        .get("content_after")
                        .is_some_and(|content| content != &content_before)
                    || receipt["raw"] != ir::sha256_bytes(raw.as_bytes())
                    || receipt["digest"] != digest
                    || !matches_reply_path(receipt, &path)
                    || receipt
                        .get("accepted")
                        .or_else(|| receipt.get("before"))
                        .and_then(Value::as_str)
                        != reply.fingerprint.as_deref()
                    || receipt.get("accepted_content").and_then(Value::as_str)
                        != reply.content_fingerprint.as_deref()
                {
                    return Err(IrError::refused("stale-worksheets", &page.id));
                }
                // A later page can still fail validation. Do not repair this file yet.
                files.queue(path, raw, Some((before, content_before)));
            } else {
                files.queue(path, raw, None);
            }
            continue;
        }
        if missing_saved_stamp(page, &reply)
            && reply.blocks.iter().any(|block| {
                block
                    .value("reviewed")
                    .is_some_and(review::has_unbound_approval)
            })
        {
            return Err(IrError::refused(
                "stale-worksheets",
                format!(
                    "{}: rebuild the worksheet before reapproving changed words",
                    page.id
                ),
            ));
        }
        if !force
            && reply.content_fingerprint.is_none()
            && page.extra.get("worksheet_digest").and_then(Value::as_str) == Some(&digest)
            && page
                .extra
                .get("worksheet_content")
                .and_then(Value::as_str)
                .is_some_and(|content| content != content_before)
        {
            return Err(IrError::refused(
                "stale-worksheets",
                format!(
                    "{}: rebuild the worksheet before renewing changed content",
                    page.id
                ),
            ));
        }
        merge(page, &reply, &policy, &direction, Some(&stamp), force)?;
        check_protected_japanese(page, source_lang.as_deref(), &policy)?;
        let after = ir::page_fingerprint(page);
        let content_after = content_fingerprint(page);
        let stamped = stamp_reply(&raw, &reply, page, &after, &content_after);
        let stamped_digest = reply_digest(&parse(&stamped)?)?;
        page.extra
            .insert("worksheet_digest".into(), json!(stamped_digest));
        page.extra.insert(
            "worksheet_receipt".into(),
            json!({
                "path":std::path::absolute(&path)?, "raw":ir::sha256_bytes(raw.as_bytes()),
                "before":before, "after":after, "accepted":reply.fingerprint,
                "input_digest":digest, "digest":stamped_digest,
                "content_after":content_after, "accepted_content":reply.content_fingerprint,
            }),
        );
        changed.push(page.id.clone());
        files.queue_stamped(path, raw, Some(stamped));
    }
    let mut save = !changed.is_empty();
    if worksheets.is_some() && !selected.is_empty() {
        let recorded = json!(std::path::absolute(&folder)?);
        if doc.meta.get("worksheets") != Some(&recorded) {
            doc.meta.insert("worksheets".into(), recorded);
            save = true;
        }
    }
    if !changed.is_empty() {
        stages::stamp_stage(doc, "worksheet", Default::default(), None, Some(&changed))?;
    }
    files.verify()?;
    if save {
        loaded.save_claimed(&claim)?;
    }
    files.write_headers()?;
    Ok(changed)
}
pub fn reconcile_document(
    doc_path: &Path,
    worksheets: Option<&Path>,
    pages: &[String],
) -> Result<Vec<String>, IrError> {
    if pages.is_empty() {
        return Err(IrError::refused(
            "missing_pages",
            "reconciliation requires explicit page IDs",
        ));
    }
    let doc_path = &fs::canonicalize(doc_path)?;
    let _claim = workspace::workspace_lock(ir::doc_dir(doc_path), "reconcile")?;
    let doc = ir::load_doc(doc_path)?;
    let folder = worksheet_folder(doc_path, &doc, worksheets);
    let mut ids = Vec::new();
    let mut files = ReplyFiles::default();
    for page in workspace::selected_pages(&doc, Some(pages))? {
        let path = reply_path(&folder, &page.id, "done.txt")?;
        let raw = fs::read_to_string(&path)?;
        let reply = parse(&raw)?;
        addresses(&reply, page)?;
        for block in &reply.blocks {
            crate::replies::validate(block)?;
        }
        ids.push(page.id.clone());
        files.queue(
            path,
            raw,
            Some((ir::page_fingerprint(page), content_fingerprint(page))),
        );
    }
    files.verify()?;
    files.write_headers()?;
    Ok(ids)
}

#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn header_lists_workspace_metadata() -> Result<(), Box<dyn std::error::Error>> {
        let mut doc = ComicDocument::default();
        doc.meta.insert("source_language".into(), json!("ja"));
        doc.meta.insert("reading_direction".into(), json!("rtl"));
        doc.meta.insert("sfx_policy".into(), json!("annotate"));
        let mut page: PageRecord = serde_json::from_value(
            json!({"id":"p0000", "width":100, "height":100, "image":"pages/p0000.png"}),
        )?;
        page.extra
            .insert("overview".into(), json!("overviews/p0000.png"));
        page.extra
            .insert("sheets".into(), json!(["sheets/p0000-01.png"]));
        page.extra.insert("overview_scale".into(), json!(0.5));
        let text = page_worksheet(&doc, &page)?;
        for expected in [
            "overview: overviews/p0000.png",
            "sheets: sheets/p0000-01.png",
            "scale: 0.5",
            "source_language: ja",
            "reading_direction: rtl",
            "sfx_policy: annotate",
        ] {
            assert!(text.contains(expected), "missing {expected}: {text}");
        }
        Ok(())
    }
}
