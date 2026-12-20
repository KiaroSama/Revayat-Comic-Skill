use std::{fs, path::Path};

use image::{Rgb, RgbImage};
use revayat_io::{
    ExportOptions, ImportOptions, IoError, export::export_document_with_review, export_review_docx,
    import_input, reviewdocx::export_review_document,
};
use revayat_ir::{ir, journal};
use serde_json::json;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn expect_overlap<T>(result: std::result::Result<T, IoError>) {
    assert!(
        matches!(result, Err(IoError::Invalid(reason)) if reason.contains("worksheet directory"))
    );
}

#[test]
fn in_memory_reviews_protect_absolute_folders_and_require_context_for_relative_ones() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let replies = root.join("پاسخ من");
    let mut doc = json!({"version": 1, "meta": {"worksheets": replies}, "pages": []});
    expect_overlap(export_review_docx(&doc, &replies.join("draft/notes.docx")));
    assert!(!replies.exists());
    let outside = root.join("outside.docx");
    export_review_docx(&doc, &outside)?;
    doc["meta"]["worksheets"] = json!("پاسخ من");
    let other = root.join("other.docx");
    assert!(
        matches!(export_review_docx(&doc, &other), Err(IoError::Invalid(reason)) if reason.contains("chapter path"))
    );
    assert!(!other.exists());
    let chapter = root.join("comic.json");
    fs::write(&chapter, serde_json::to_vec(&doc)?)?;
    export_review_document(&chapter, &other)?;
    Ok(())
}

fn check_missing_tree(root: &Path, recorded_parent: &Path) -> Result {
    let scan = root.join("source.png");
    RgbImage::from_pixel(24, 32, Rgb([235; 3])).save(&scan)?;
    let work = root.join("chapter");
    let chapter = import_input(&scan, &work, &ImportOptions::default())?.document;
    let mut doc = ir::load_doc(&chapter)?;
    doc.meta.insert(
        "worksheets".into(),
        json!(recorded_parent.join("book.cbz/notes.docx/پاسخ")),
    );
    ir::save_doc(&doc, &chapter)?;
    let original = fs::read(&chapter)?;
    let missing = root.join("missing");
    let cbz = missing.join("book.cbz");
    let docx = cbz.join("notes.docx");
    let replies = docx.join("پاسخ");
    let nested = replies.join("draft/review.docx");
    let prior = root.join("prior.cbz");
    fs::write(&prior, b"previous comic")?;
    let outside = root.join("missing-extra.docx");
    let count = fs::read_dir(root)?.count();
    let pair = |book: &Path, word: &Path| {
        export_document_with_review(
            &chapter,
            book,
            None,
            &ExportOptions::default(),
            Some(word),
            |_| Ok(()),
        )
    };
    for word in [&nested, &docx] {
        expect_overlap(export_review_document(&chapter, word));
        expect_overlap(pair(&prior, word));
    }
    for output in [missing.clone(), cbz, replies.join("issue.pdf")] {
        expect_overlap(pair(&output, &outside));
    }
    assert!(!missing.exists() && !outside.exists());
    assert_eq!(fs::read(&prior)?, b"previous comic");
    assert_eq!(fs::read(&chapter)?, original);
    assert!(!journal::path_for(&chapter)?.exists());
    assert!(!work.join(".revayat-lock").exists());
    assert_eq!(fs::read_dir(root)?.count(), count);
    export_review_document(&chapter, &outside)?;
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn missing_worksheet_parents_must_remain_available_for_directories() -> Result {
    let temp = tempfile::tempdir()?;
    check_missing_tree(temp.path(), Path::new("../missing"))
}

#[cfg(windows)]
#[test]
fn missing_worksheet_components_are_case_insensitive_on_windows() -> Result {
    let temp = tempfile::tempdir()?;
    check_missing_tree(temp.path(), &temp.path().join("MiSSiNG"))
}

#[cfg(unix)]
#[test]
fn a_relative_dangling_link_reserves_its_future_worksheet_tree() -> Result {
    let temp = tempfile::tempdir()?;
    std::os::unix::fs::symlink("missing", temp.path().join("alias"))?;
    check_missing_tree(temp.path(), Path::new("../alias"))?;
    assert_eq!(
        fs::read_link(temp.path().join("alias"))?,
        Path::new("missing")
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn linked_chapters_protect_both_the_actual_relative_tree_and_the_default_alias() -> Result {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let work = root.join("work");
    let scan = root.join("scan.png");
    RgbImage::from_pixel(24, 32, Rgb([235; 3])).save(&scan)?;
    let input = import_input(&scan, &work, &ImportOptions::default())?.document;
    let mut doc = ir::load_doc(&input)?;
    doc.meta.insert("worksheets".into(), json!("replies"));
    ir::save_doc(&doc, &input)?;
    let archive = root.join("archive");
    fs::create_dir(&archive)?;
    symlink("../archive", work.join("worksheets"))?;
    let chapter = root.join("alias.json");
    symlink("work/comic.json", &chapter)?;
    let drafts = revayat_ir::worksheet::build_document(&chapter, None, None, false)?;
    assert_eq!(drafts.len(), 1);
    let replies = work.join("replies");
    let legacy_replies = root.join("replies");
    assert_eq!(drafts[0].parent(), Some(replies.as_path()));
    let before = fs::read(&drafts[0])?;
    let original = fs::read(&chapter)?;
    expect_overlap(export_review_document(
        &chapter,
        &legacy_replies.join("notes.docx"),
    ));
    expect_overlap(export_review_document(
        &chapter,
        &archive.join("notes.docx"),
    ));
    assert!(!legacy_replies.exists());
    assert_eq!(fs::read_dir(archive)?.count(), 0);
    let blocked = replies.join("notes.docx");
    let book = root.join("previous.cbz");
    let safe = root.join("outside.docx");
    fs::write(&book, b"previous comic")?;
    let pair = |output: &Path, review: &Path| {
        export_document_with_review(
            &chapter,
            output,
            None,
            &ExportOptions::default(),
            Some(review),
            |_| Ok(()),
        )
    };
    expect_overlap(export_review_document(&chapter, &blocked));
    expect_overlap(pair(&book, &blocked));
    expect_overlap(pair(&replies.join("book.cbz"), &safe));
    expect_overlap(pair(&replies, &safe));
    expect_overlap(pair(&legacy_replies, &safe));
    assert!(!safe.exists());
    assert_eq!(fs::read(&book)?, b"previous comic");
    assert_eq!(fs::read(&chapter)?, original);
    assert_eq!(fs::read(&drafts[0])?, before);
    assert_eq!(fs::read_dir(&replies)?.count(), 1);
    assert!(!journal::path_for(&input)?.exists());
    export_review_document(&chapter, &safe)?;
    Ok(())
}
