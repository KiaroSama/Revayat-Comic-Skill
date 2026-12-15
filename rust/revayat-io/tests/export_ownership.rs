use std::{fs, path::Path};

use image::{Rgb, RgbImage};
use revayat_io::{
    ExportOptions, ImportOptions, IoError, export::export_document_with_review, import_input,
};
use revayat_ir::{ir, journal, workspace};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn the_token_alone_cannot_authorize_writes_or_claim_removal() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let stage = root.join("new.docx.revayat-part");
    let mut claim = workspace::destination_claim(&root.join("new.docx"), &root.join("comic.json"))?;
    claim.remember_staging(&stage)?;
    assert!(claim.owns());
    let path = claim.path().to_owned();
    let mut foreign = workspace::read_claim(&path)?;
    foreign.document = Some(root.join("other.json"));
    ir::write_bytes(&path, &ir::json_bytes(&foreign)?)?;
    assert!(!claim.owns());
    assert!(claim.remember_staging(&stage).is_err());
    drop(claim);
    assert_eq!(workspace::read_claim(&path)?, foreign);
    Ok(())
}

fn refuse_pair(
    root: &Path,
    change: impl FnOnce(&Path) -> std::result::Result<(), IoError>,
) -> Result {
    let scan = root.join("source.png");
    RgbImage::from_pixel(24, 30, Rgb([210, 220, 230])).save(&scan)?;
    let input = import_input(&scan, &root.join("work"), &ImportOptions::default())?.document;
    let comic = root.join("issue.cbz");
    let review = root.join("notes.docx");
    fs::write(&comic, b"previous issue")?;
    fs::write(&review, b"editor notes")?;
    let mut after_qa = None;
    let result = export_document_with_review(
        &input,
        &comic,
        None,
        &ExportOptions::default(),
        Some(&review),
        |chapter| {
            change(chapter)?;
            after_qa = Some(fs::read(chapter)?);
            Ok(())
        },
    );
    assert!(result.is_err());
    assert_eq!(
        fs::read(&input)?,
        after_qa.ok_or("preflight did not finish")?
    );
    assert_eq!(fs::read(&comic)?, b"previous issue");
    assert_eq!(fs::read(&review)?, b"editor notes");
    assert!(!journal::path_for(&input)?.exists());
    for path in [&comic, &review] {
        for suffix in [".revayat-claim", ".revayat-part", ".revayat-kept"] {
            assert!(!workspace::suffix(path, suffix)?.exists());
        }
    }
    Ok(())
}

#[test]
fn paired_export_preserves_a_changed_workspace_owner() -> Result {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("work/.revayat-lock");
    refuse_pair(temp.path(), |_| {
        let mut foreign = workspace::read_claim(&path)?;
        foreign.host.push_str("-replacement");
        ir::write_bytes(&path, &ir::json_bytes(&foreign)?)?;
        Ok(())
    })?;
    assert!(workspace::read_claim(&path)?.host.ends_with("-replacement"));
    Ok(())
}

#[test]
fn paired_export_requires_the_exact_chapter_seen_by_qa() -> Result {
    let temp = tempfile::tempdir()?;
    refuse_pair(temp.path(), |chapter| {
        let mut raw = fs::read(chapter)?;
        raw.push(b'\n');
        fs::write(chapter, raw)?;
        Ok(())
    })?;
    assert!(!temp.path().join("work/.revayat-lock").exists());
    Ok(())
}

#[test]
fn paired_export_rejects_a_same_size_replacement_of_the_original() -> Result {
    let temp = tempfile::tempdir()?;
    refuse_pair(temp.path(), |chapter| {
        let doc = ir::load_doc(chapter)?;
        let page = ir::doc_dir(chapter).join(&doc.pages[0].image);
        RgbImage::from_pixel(24, 30, Rgb([7, 8, 9])).save(page)?;
        Ok(())
    })?;
    assert!(!temp.path().join("work/.revayat-lock").exists());
    Ok(())
}

#[test]
fn oversized_chapters_never_reach_application_qa() -> Result {
    let temp = tempfile::tempdir()?;
    let input = temp.path().join("comic.json");
    fs::File::create(&input)?.set_len((64 << 20) + 1)?;
    let result = export_document_with_review(
        &input,
        &temp.path().join("issue.cbz"),
        None,
        &ExportOptions::default(),
        Some(&temp.path().join("notes.docx")),
        |_| panic!("QA received an oversized chapter"),
    );
    assert!(result.is_err());
    assert!(!temp.path().join(".revayat-lock").exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn paired_export_detects_a_retargeted_chapter_even_with_matching_bytes() -> Result {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let scan = root.join("source.png");
    RgbImage::from_pixel(24, 30, Rgb([210, 220, 230])).save(&scan)?;
    let doc = import_input(&scan, &root.join("work"), &ImportOptions::default())?.document;
    let alias = root.join("current.json");
    let second = root.join("second.json");
    let raw = fs::read(&doc)?;
    fs::write(&second, &raw)?;
    symlink(&doc, &alias)?;
    let out = root.join("issue.cbz");
    let review = root.join("notes.docx");
    let result = export_document_with_review(
        &alias,
        &out,
        None,
        &ExportOptions::default(),
        Some(&review),
        |_| {
            fs::remove_file(&alias)?;
            symlink(&second, &alias)?;
            Ok(())
        },
    );
    assert!(result.is_err());
    assert_eq!(fs::read_link(alias)?, second);
    assert_eq!(fs::read(&doc)?, raw);
    assert_eq!(fs::read(second)?, raw);
    assert!(!out.exists() && !review.exists());
    assert!(!journal::path_for(&doc)?.exists());
    Ok(())
}
