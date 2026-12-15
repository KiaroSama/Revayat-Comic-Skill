use std::{fs, io::Read, path::Path};

use image::{Rgb, RgbImage};
use revayat_io::{
    ExportOptions, ImportOptions, export::export_document_with_review, export_review_docx,
    import_input, reviewdocx::export_review_document,
};
use revayat_ir::{ir, journal, workspace};
use serde_json::{Value, json};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn chapter() -> Value {
    json!({"version":1,"meta":{"title":"Issue 1"},"pages":[{
        "id":"p0001","width":32,"height":40,"regions":[{
            "id":"p0001_r001","kind":"speech","source_text":"A & B",
            "target_text":"می‌روم\t\tABC\n\nخانهٔ من","review":["\tLater\t"]
        }]
    }]})
}

#[test]
fn standalone_report_binds_both_files_and_preserves_word_tabs() -> Result {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("comic.json");
    let raw = serde_json::to_vec_pretty(&chapter())?;
    fs::write(&input, &raw)?;
    let out = dir.path().join("یادداشت من.DOCX");
    let receipt = export_review_document(&input, &out)?;
    assert!(receipt.review_only);
    assert_eq!(receipt.snapshot_sha256, ir::sha256_bytes(&raw));
    assert_eq!(receipt.sha256, ir::sha256_file(&out)?);
    assert_eq!((receipt.pages, receipt.regions), (1, 1));
    assert_eq!(receipt.path, out);
    let mut zip = zip::ZipArchive::new(fs::File::open(&out)?)?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    assert!(xml.contains(&receipt.snapshot_sha256));
    assert_eq!(xml.matches("<w:tab/>").count(), 4);
    assert!(!xml.contains('\t'));
    for value in ["می‌روم", "ABC", "خانهٔ من", "A &amp; B", "Later"] {
        assert!(xml.contains(value), "{value}");
    }
    assert_eq!(fs::read(&input)?, raw);
    Ok(())
}

#[test]
fn neither_standalone_entry_point_may_replace_an_editors_file() -> Result {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("comic.json");
    let doc = chapter();
    fs::write(&input, serde_json::to_vec(&doc)?)?;
    let out = dir.path().join("approved.docx");
    fs::write(&out, b"editor's notes")?;
    assert!(export_review_document(&input, &out).is_err());
    assert_eq!(fs::read(&out)?, b"editor's notes");
    assert!(export_review_docx(&doc, &out).is_err());
    assert_eq!(fs::read(&out)?, b"editor's notes");
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    let fresh = dir.path().join("fresh.docx");
    let report = export_review_docx(&doc, &fresh)?;
    assert_eq!(report.sha256, ir::sha256_file(&fresh)?);
    assert_eq!(
        report.snapshot_sha256,
        ir::sha256_bytes(&serde_json::to_vec(&doc)?)
    );
    Ok(())
}

#[test]
fn standalone_waits_for_an_idle_workspace_and_never_recovers_a_journal() -> Result {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("comic.json");
    let raw = serde_json::to_vec(&chapter())?;
    fs::write(&input, &raw)?;
    let out = dir.path().join("new.docx");
    let lock = workspace::workspace_lock(dir.path(), "editing")?;
    assert!(export_review_document(&input, &out).is_err());
    assert!(lock.owns() && !out.exists());
    drop(lock);
    let claim = workspace::destination_claim(&out, &input)?;
    assert!(export_review_document(&input, &out).is_err());
    assert!(claim.owns() && !out.exists());
    drop(claim);
    let pending = journal::path_for(&input)?;
    fs::write(&pending, b"preserve recovery evidence")?;
    assert!(export_review_document(&input, &out).is_err());
    assert!(!out.exists());
    assert_eq!(fs::read(&pending)?, b"preserve recovery evidence");
    fs::remove_file(pending)?;
    export_review_document(&input, &out)?;
    assert_eq!(fs::read(input)?, raw);
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn relocated_worksheet_trees_are_protected_for_both_delivery_modes() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let scan = root.join("source.png");
    RgbImage::from_pixel(32, 40, Rgb([240; 3])).save(&scan)?;
    let work = root.join("chapter");
    let input = import_input(&scan, &work, &ImportOptions::default())?.document;
    let prior = root.join("issue.cbz");
    fs::write(&prior, b"previous issue")?;
    for location in [
        Path::new("پاسخ من").to_owned(),
        root.join("separate replies"),
    ] {
        let mut doc = ir::load_doc(&input)?;
        doc.meta.insert("worksheets".into(), json!(&location));
        ir::save_doc(&doc, &input)?;
        let before = fs::read(&input)?;
        let worksheets = work.join(&location);
        fs::create_dir(&worksheets)?;
        let review = worksheets.join("draft/notes.docx");
        assert!(export_review_document(&input, &review).is_err());
        let paired = |book: &Path, word: &Path| {
            export_document_with_review(
                &input,
                book,
                None,
                &ExportOptions::default(),
                Some(word),
                |_| Ok(()),
            )
        };
        assert!(paired(&prior, &review).is_err());
        let outside = root.join("outside.docx");
        assert!(paired(&worksheets.join("issue.cbz"), &outside).is_err());
        assert!(!outside.exists());
        assert_eq!(fs::read_dir(&worksheets)?.count(), 0);
        assert_eq!(fs::read(&prior)?, b"previous issue");
        assert_eq!(fs::read(&input)?, before);
        assert!(!journal::path_for(&input)?.exists());
    }
    Ok(())
}
