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
