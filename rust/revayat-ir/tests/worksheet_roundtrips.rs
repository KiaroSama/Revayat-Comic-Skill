use revayat_ir::{ComicDocument, IrError, PageRecord, ir, replies, worksheet};
use std::{fs, path::Path};

fn chapter(root: &Path) -> Result<ComicDocument, IrError> {
    let doc = ComicDocument {
        pages: (1..=2)
            .map(|i| PageRecord {
                id: format!("p{i:04}"),
                width: 64,
                height: 64,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    ir::save_doc(&doc, root.join("comic.json"))?;
    Ok(doc)
}

fn page_one() -> Vec<String> {
    vec!["p0001".into()]
}

fn reply(page: &PageRecord) -> String {
    format!(
        "# fingerprint: {}\n# scheme: 2\n@@ +new speech horizontal\nbox: 1 2 30 24\nsrc: Hello\nfa: سلام\nnote: retain this",
        ir::page_fingerprint(page)
    )
}

#[test]
fn bind_replayed_review_contract() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = chapter(tmp.path())?;
    let path = tmp.path().join("comic.json");
    let file = tmp.path().join("worksheets/p0001.done.txt");
    let raw = format!(
        "{}\nreviewed: zwnj-review , quotation-review\nnote: keep this",
        reply(&doc.pages[0])
    )
    .replace('\n', "\r\n");
    ir::write_text(&file, &raw)?;
    let merge = || worksheet::merge_document(&path, None, Some(&page_one()), false);
    assert_eq!(merge()?, ["p0001"]);
    let saved = fs::read(&path)?;
    let stamped = fs::read_to_string(&file)?;
    assert!(stamped.contains("@@ +new speech horizontal\r\n"));
    assert!(stamped.contains("reviewed: zwnj-review@"));
    assert!(stamped.contains(" , quotation-review@"));
    assert!(stamped.ends_with("\r\nnote: keep this"));
    assert!(merge()?.is_empty());
    ir::write_text(&file, &raw.replace("fa: سلام", "fa: درود"))?;
    assert_eq!(merge().unwrap_err().code(), "stale-worksheets");
    assert_eq!(fs::read(&path)?, saved);
    ir::write_text(&file, &raw)?;
    assert!(merge()?.is_empty());
    assert_eq!(fs::read(&path)?, saved);
    assert_eq!(fs::read_to_string(&file)?, stamped);
    ir::write_text(&file, &stamped.replace("fa: سلام", "fa: درود"))?;
    assert_eq!(merge()?, ["p0001"]);
    let revised = ir::load_doc(&path)?;
    assert!(!revayat_ir::review::settled(
        &revised.pages[0].regions[0],
        "zwnj-review"
    ));
    let fresh = fs::read_to_string(&file)?;
    let old = fresh
        .lines()
        .find(|line| line.starts_with("reviewed:"))
        .ok_or_else(|| IrError::refused("fixture", "missing reviewed"))?;
    ir::write_text(&file, &fresh.replace(old, "reviewed: zwnj-review"))?;
    assert_eq!(merge()?, ["p0001"]);
    assert!(revayat_ir::review::settled(
        &ir::load_doc(&path)?.pages[0].regions[0],
        "zwnj-review"
    ));
    Ok(())
}

#[test]
fn low_confidence_contract() -> Result<(), IrError> {
    let mut doc = ComicDocument::default();
    let mut page = PageRecord {
        id: "p0001".into(),
        width: 64,
        height: 64,
        ..Default::default()
    };
    for (id, kind, detector, confidence) in [
        ("free", "sfx", "free", 0.35),
        ("speech", "speech", "speech", 0.85),
        ("added", "sfx", "worksheet", 0.35),
    ] {
        let mut region = ir::new_region(
            id,
            [1., 2., 10., 10.],
            kind,
            "horizontal",
            detector,
            confidence,
        )?;
        region.source_text = "Hello".into();
        region.target_text = "سلام".into();
        page.regions.push(region);
    }
    doc.pages.push(page);
    let draft = worksheet::page_worksheet(&doc, &doc.pages[0])?;
    let cue = "# LOW CONFIDENCE: review this detection against the source.\n";
    assert!(draft.contains(&format!("@@ free sfx horizontal\n{cue}")));
    assert_eq!(draft.matches(cue).count(), 1);
    let reply = worksheet::parse(&draft)?;
    let old = worksheet::parse(&draft.replace(cue, ""))?;
    assert_eq!(reply, old);
    assert_eq!(replies::reply_digest(&reply)?, replies::reply_digest(&old)?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn canonical_chapter_contract() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("chapter");
    fs::create_dir(&root)?;
    let doc = chapter(&root)?;
    let path = root.join("comic.json");
    let alias = tmp.path().join("alias.json");
    std::os::unix::fs::symlink(&path, &alias)?;
    let claim = revayat_ir::workspace::workspace_lock(&root, "test")?;
    assert_eq!(
        worksheet::build_document(&alias, None, Some(&page_one()), false)
            .unwrap_err()
            .code(),
        "workspace_busy"
    );
    drop(claim);
    let draft = worksheet::build_document(&alias, None, Some(&page_one()), false)?;
    assert_eq!(
        draft,
        [fs::canonicalize(root.join("worksheets/p0001.txt"))?]
    );
    let file = root.join("worksheets/p0001.done.txt");
    ir::write_text(&file, &reply(&doc.pages[0]))?;
    assert_eq!(
        worksheet::merge_document(&alias, None, Some(&page_one()), false)?,
        ["p0001"]
    );
    assert_eq!(
        worksheet::reconcile_document(&alias, None, &page_one())?,
        ["p0001"]
    );
    let entries = tmp.path().join("terms.json");
    ir::write_text(&entries, r#"{"Hello": "سلام"}"#)?;
    assert_eq!(revayat_ir::glossary::apply_file(&alias, &entries)?, 1);
    assert!(alias.is_symlink());
    assert!(ir::load_doc(&path)?.glossary["entries"]["Hello"].is_object());
    assert!(!tmp.path().join("worksheets").exists());
    Ok(())
}

#[test]
fn status_validates_the_selection_before_reading_any_reply() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = chapter(tmp.path())?;
    let path = tmp.path().join("comic.json");
    let before = fs::read(&path)?;
    let dir = tmp.path().join("external");
    ir::write_text(dir.join("p0001.done.txt"), &reply(&doc.pages[0]))?;
    fs::write(dir.join("p0002.done.txt"), [0xff])?;
    let status = |ids: &[String]| worksheet::status_selected(&path, Some(&dir), Some(ids));
    let selected = status(&["p0001".into(), "p0001".into()])?;
    assert_eq!(selected.completed, ["p0001"]);
    assert!(selected.pending.is_empty());
    assert_eq!(status(&[])?, worksheet::WorksheetStatus::default());
    assert_eq!(
        status(&["p0003".into()]).unwrap_err().code(),
        "unknown_pages"
    );
    assert!(worksheet::status(&path, Some(&dir)).is_err());
    assert_eq!(
        fs::read_to_string(dir.join("p0001.done.txt"))?,
        reply(&doc.pages[0])
    );
    assert_eq!(fs::read(dir.join("p0002.done.txt"))?, [0xff]);
    fs::remove_file(dir.join("p0002.done.txt"))?;
    fs::remove_file(dir.join("p0001.done.txt"))?;
    let reversed = status(&["p0002".into(), "p0001".into(), "p0002".into()])?;
    assert_eq!(reversed.pending, ["p0001", "p0002"]);
    assert_eq!(worksheet::status(&path, Some(&dir))?, reversed);
    assert_eq!(fs::read(&path)?, before);
    Ok(())
}

#[test]
fn accepted_line_endings_survive_replay_and_reconciliation() -> Result<(), IrError> {
    for ending in ["\r", "\r\n", "\n"] {
        for prefix in ["", "\u{feff}"] {
            let tmp = tempfile::tempdir()?;
            let doc = chapter(tmp.path())?;
            let path = tmp.path().join("comic.json");
            let file = tmp.path().join("worksheets/p0001.done.txt");
            let body = "@@ +new speech horizontal\r\nbox: 1 2 30 24\nsrc: Hello\rfa: سلام\r\n\\# fingerprint: literal\nnote: retain this";
            let raw = format!(
                "{prefix}#\tfingerprint: {}{ending}#  scheme: 2{ending}{body}",
                ir::page_fingerprint(&doc.pages[0])
            );
            ir::write_text(&file, &raw)?;
            let merge = || worksheet::merge_document(&path, None, Some(&page_one()), false);
            assert_eq!(merge()?, ["p0001"]);
            let stamped = fs::read_to_string(&file)?;
            assert!(stamped.starts_with(&format!("{prefix}# fingerprint: ")));
            assert!(stamped.ends_with(&format!("# scheme: 2{ending}{body}")));
            let parsed = worksheet::parse(&stamped)?;
            assert_eq!(parsed.blocks.len(), 1);
            assert_eq!(
                parsed.blocks[0].value("fa"),
                Some("سلام\n# fingerprint: literal")
            );
            assert_eq!(parsed.blocks[0].notes, ["retain this"]);
            assert_eq!(worksheet::status(&path, None)?.merged, ["p0001"]);
            let saved = fs::read(&path)?;
            assert!(merge()?.is_empty());
            ir::write_text(&file, &raw)?;
            assert!(merge()?.is_empty());
            assert_eq!(fs::read_to_string(&file)?, stamped);
            ir::write_text(&file, &raw)?;
            worksheet::reconcile_document(&path, None, &page_one())?;
            assert_eq!(fs::read_to_string(&file)?, stamped);
            assert_eq!(fs::read(&path)?, saved);
        }
    }
    Ok(())
}

#[test]
fn cr_only_legacy_reply_never_loses_the_translated_body() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = chapter(tmp.path())?;
    let path = tmp.path().join("comic.json");
    let file = tmp.path().join("worksheets/p0001.done.txt");
    let raw = reply(&doc.pages[0]).replace('\n', "\r");
    ir::write_text(&file, &raw)?;
    worksheet::merge_document(&path, None, Some(&page_one()), false)?;
    let output = fs::read_to_string(&file)?;
    assert!(output.ends_with(raw.split_once("@@ ").unwrap().1));
    assert!(!output.contains('\n'));
    assert_eq!(worksheet::status(&path, None)?.merged, ["p0001"]);
    Ok(())
}

#[test]
fn later_invalid_page_cannot_commit_an_earlier_header_repair() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = chapter(tmp.path())?;
    let path = tmp.path().join("comic.json");
    let file = tmp.path().join("worksheets/p0001.done.txt");
    let raw = reply(&doc.pages[0]);
    ir::write_text(&file, &raw)?;
    worksheet::merge_document(&path, None, Some(&page_one()), false)?;
    let before = fs::read(&path)?;
    let stamped = fs::read_to_string(&file)?;
    ir::write_text(&file, &raw)?;
    let err = worksheet::merge_document(&path, None, None, false).unwrap_err();
    assert_eq!(err.code(), "missing_outputs");
    assert_eq!(fs::read_to_string(&file)?, raw);
    assert_eq!(fs::read(&path)?, before);
    ir::write_text(
        tmp.path().join("worksheets/p0002.done.txt"),
        &reply(&doc.pages[1]),
    )?;
    assert_eq!(
        worksheet::merge_document(&path, None, None, false)?,
        ["p0002"]
    );
    assert_eq!(fs::read_to_string(file)?, stamped);
    Ok(())
}

#[test]
fn unchanged_merge_remembers_an_explicit_relocated_directory() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = chapter(tmp.path())?;
    let path = tmp.path().join("comic.json");
    let old = tmp.path().join("original");
    let moved = tmp.path().join("برگه ها");
    ir::write_text(old.join("p0001.done.txt"), &reply(&doc.pages[0]))?;
    let merge = |dir: &Path| worksheet::merge_document(&path, Some(dir), Some(&page_one()), false);
    assert_eq!(merge(&old)?, ["p0001"]);
    fs::rename(&old, &moved)?;
    let before = ir::load_doc(&path)?;
    assert!(merge(&moved)?.is_empty());
    assert_eq!(worksheet::status(&path, None)?.merged, ["p0001"]);
    assert_eq!(ir::load_doc(&path)?.pages, before.pages);
    let once = fs::read(&path)?;
    assert!(merge(&moved)?.is_empty());
    assert!(worksheet::merge_document(&path, Some(&old), Some(&[]), false)?.is_empty());
    assert_eq!(fs::read(&path)?, once);
    Ok(())
}

#[test]
fn generated_fields_preserve_literal_spacing_and_escape_markers() -> Result<(), IrError> {
    for text in [
        "  hello  ",
        "  \\first\n \\second  ",
        "متن\n  \nkeep: yes\n@@ +more\n# note",
        "\n\n",
        " \t ",
    ] {
        let raw = format!("@@ p0001_r001\n{}", replies::field_lines("fa", text));
        let parsed = worksheet::parse(&raw)?;
        assert_eq!(parsed.blocks.len(), 1);
        assert_eq!(parsed.blocks[0].value("fa"), Some(text));
        assert!(!parsed.blocks[0].affirmative("keep"));
    }
    Ok(())
}

#[test]
fn removing_metadata_keeps_the_blank_line_between_two_persian_lines() -> Result<(), IrError> {
    for before in ["\r", "\n", "\r\n"] {
        for after in ["\r", "\n", "\r\n"] {
            let tmp = tempfile::tempdir()?;
            let doc = chapter(tmp.path())?;
            let path = tmp.path().join("comic.json");
            let file = tmp.path().join("worksheets/p0001.done.txt");
            let raw = format!(
                "@@ +new speech horizontal\nbox: 1 2 30 24\nfa: سلام{before}# fingerprint: {}\n{after}دوباره\nnote: retain this",
                ir::page_fingerprint(&doc.pages[0])
            );
            let parsed = worksheet::parse(&raw)?;
            assert_eq!(parsed.blocks[0].value("fa"), Some("سلام\n\nدوباره"));
            ir::write_text(&file, &raw)?;
            let merge = || worksheet::merge_document(&path, None, Some(&page_one()), false);
            assert_eq!(merge()?, ["p0001"]);
            let stamped = fs::read_to_string(&file)?;
            assert_eq!(worksheet::parse(&stamped)?.blocks, parsed.blocks);
            let saved = fs::read(&path)?;
            let chapter = ir::load_doc(&path)?;
            let region = &chapter.pages[0].regions[0];
            assert_eq!(region.target_text, "سلام\n\nدوباره");
            assert_eq!(region.review, ["retain this"]);
            assert_eq!(worksheet::status(&path, None)?.merged, ["p0001"]);
            assert!(merge()?.is_empty());
            assert_eq!(fs::read_to_string(&file)?, stamped);
            ir::write_text(&file, &raw)?;
            worksheet::reconcile_document(&path, None, &page_one())?;
            assert_eq!(fs::read_to_string(&file)?, stamped);
            assert_eq!(fs::read(&path)?, saved);
        }
    }
    Ok(())
}

#[test]
fn stamp_like_titles_stay_in_the_reply() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let mut doc = chapter(tmp.path())?;
    doc.meta.insert("title".into(), "scheme: Day 1".into());
    let path = tmp.path().join("comic.json");
    ir::save_doc(&doc, &path)?;
    let file = tmp.path().join("worksheets/p0001.done.txt");
    let mut raw = worksheet::page_worksheet(&doc, &doc.pages[0]).expect("valid glossary");
    raw.push_str("@@ +new speech horizontal\nbox: 1 2 30 24\nfa: سلام");
    ir::write_text(&file, &raw)?;
    worksheet::merge_document(&path, None, Some(&page_one()), false)?;
    let stamped = fs::read_to_string(&file)?;
    assert!(stamped.contains("# title: scheme: Day 1 | page p0001"));
    worksheet::reconcile_document(&path, None, &page_one())?;
    assert_eq!(fs::read_to_string(file)?, stamped);
    Ok(())
}

#[test]
fn dialogue_only_legacy_retry_requires_the_original_bytes_and_location() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let mut doc = chapter(tmp.path())?;
    doc.pages[0].regions.push(revayat_ir::RegionRecord {
        id: "p0001_r001".into(),
        kind: "speech".into(),
        orientation: "horizontal".into(),
        bbox: [1, 2, 30, 24],
        ..Default::default()
    });
    let path = tmp.path().join("comic.json");
    ir::save_doc(&doc, &path)?;
    let raw = format!(
        "# fingerprint: {}\r# scheme: 2\r@@ p0001_r001 speech horizontal\rfa: سلام",
        ir::page_fingerprint(&doc.pages[0])
    );
    let folder = tmp.path().join("worksheets");
    let file = folder.join("p0001.done.txt");
    let merge = |dir: &Path| worksheet::merge_document(&path, Some(dir), Some(&page_one()), false);
    ir::write_text(&file, &raw)?;
    assert_eq!(merge(&folder)?, ["p0001"]);
    let saved = fs::read(&path)?;
    let stamped = fs::read_to_string(&file)?;
    assert!(stamped.contains("# content-fingerprint: "));
    ir::write_text(&file, &format!("{raw}\r# new comment"))?;
    assert_eq!(merge(&folder).unwrap_err().code(), "stale-worksheets");
    ir::write_text(&file, &raw)?;
    let moved = tmp.path().join("new location");
    fs::rename(&folder, &moved)?;
    assert_eq!(merge(&moved).unwrap_err().code(), "stale-worksheets");
    fs::rename(&moved, &folder)?;
    assert_eq!(fs::read_to_string(&file)?, raw);
    assert_eq!(worksheet::status(&path, None)?.stale, ["p0001"]);
    assert!(merge(&folder)?.is_empty());
    assert_eq!(fs::read_to_string(&file)?, stamped);
    assert_eq!(worksheet::status(&path, None)?.merged, ["p0001"]);
    assert_eq!(fs::read(&path)?, saved);
    Ok(())
}
