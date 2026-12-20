use std::{fs, path::Path};

use image::{Rgb, RgbImage};
use revayat_io::{
    ExportOptions, ImportOptions, IoError, export::export_document_with_review, import_input,
};
use revayat_ir::{ir, journal, workspace};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn protect_export_inputs_contract() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let scan = root.join("scan.png");
    RgbImage::from_pixel(24, 30, Rgb([210, 220, 230])).save(&scan)?;
    let chapter = import_input(&scan, &root.join("work"), &ImportOptions::default())?.document;
    let work = chapter.parent().ok_or("workspace")?;
    let mut doc = ir::load_doc(&chapter)?;
    let custom = work.join("custom");
    fs::create_dir(&custom)?;
    let original = custom.join("0001.png");
    fs::copy(&scan, &original)?;
    let rendered = work.join("separate.png");
    RgbImage::from_pixel(24, 30, Rgb([211, 222, 233])).save(&rendered)?;
    doc.pages[0].image = "custom/0001.png".into();
    doc.pages[0].rendered = Some("separate.png".into());
    ir::save_doc(&doc, &chapter)?;
    let before = fs::read(&chapter)?;
    let options = ExportOptions {
        draft: true,
        ..Default::default()
    };
    let failure = revayat_io::export_document(&chapter, &custom, None, &options).unwrap_err();
    assert!(
        failure.to_string().contains("recorded page input"),
        "{failure}"
    );
    assert_eq!(fs::read(&chapter)?, before);
    assert_eq!(fs::read(&original)?, fs::read(&scan)?);
    assert!(!workspace::suffix(&custom, ".revayat-part")?.exists());
    for reserved in [
        journal::path_for(&chapter)?,
        workspace::suffix(&chapter, journal::PROGRESS_SUFFIX)?,
    ] {
        assert!(revayat_io::export_document(&chapter, &reserved, None, &options).is_err());
        assert!(!reserved.exists());
    }
    revayat_io::export_document(&chapter, &work.join("edition"), None, &options)?;

    #[cfg(unix)]
    {
        let alias = root.join("work-alias");
        std::os::unix::fs::symlink(work, &alias)?;
        let error = revayat_io::export_document(&chapter, &alias.join("custom"), None, &options)
            .unwrap_err();
        assert!(error.to_string().contains("recorded page input"), "{error}");
    }

    let review = work.join("page-evidence.docx");
    fs::copy(&rendered, &review)?;
    doc = ir::load_doc(&chapter)?;
    doc.pages[0].rendered = Some("page-evidence.docx".into());
    ir::save_doc(&doc, &chapter)?;
    let out = work.join("previous.cbz");
    fs::write(&out, b"previous")?;
    let error =
        export_document_with_review(&chapter, &out, None, &options, Some(&review), |_| Ok(()))
            .unwrap_err();
    assert!(error.to_string().contains("recorded page input"), "{error}");
    assert_eq!(fs::read(&out)?, b"previous");
    assert_eq!(fs::read(&review)?, fs::read(&rendered)?);

    use revayat_io::cleanup_editions::{self, CleanupEdition};
    let cleanup_image = custom.join("balloons.pdf");
    fs::copy(&scan, &cleanup_image)?;
    image::GrayImage::new(24, 30).save(custom.join("mask.png"))?;
    cleanup_editions::capture(
        work,
        &mut doc.pages[0],
        CleanupEdition::Balloons,
        "custom/balloons.pdf".into(),
        "custom/mask.png".into(),
    )?;
    cleanup_editions::seal(work, &mut doc)?;
    ir::save_doc(&doc, &chapter)?;
    let options = ExportOptions {
        cleanup_edition: Some(CleanupEdition::Balloons),
        ..Default::default()
    };
    let error = revayat_io::export_document(&chapter, &cleanup_image, None, &options).unwrap_err();
    assert!(error.to_string().contains("recorded page input"), "{error}");
    assert_eq!(fs::read(&cleanup_image)?, fs::read(&scan)?);
    Ok(())
}

#[test]
fn chapter_size_contract() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let scan = root.join("scan.png");
    RgbImage::new(8, 9).save(&scan)?;
    let chapter = import_input(&scan, &root.join("work"), &ImportOptions::default())?.document;
    let out = root.join("old.cbz");
    let notes = root.join("notes.docx");
    fs::write(&out, b"previous comic")?;
    fs::write(&notes, b"previous companion")?;
    let mut doc = ir::load_doc(&chapter)?;
    let empty = ir::json_bytes(&doc)?.len();
    doc.extra.insert(
        "padding".into(),
        serde_json::json!("x".repeat((64 << 20) - empty - 30)),
    );
    let raw = ir::json_bytes(&doc)?;
    assert!(raw.len() < 64 << 20);
    ir::write_bytes(&chapter, &raw)?;
    drop(doc);
    let old_chapter_hash = ir::sha256_file(&chapter)?;
    drop(raw);
    let error = export_document_with_review(
        &chapter,
        &out,
        None,
        &ExportOptions::default(),
        Some(&notes),
        |_| Ok(()),
    )
    .unwrap_err();
    assert!(error.to_string().contains("resulting chapter"), "{error}");
    assert_eq!(ir::sha256_file(&chapter)?, old_chapter_hash);
    assert_eq!(fs::read(&out)?, b"previous comic");
    assert_eq!(fs::read(&notes)?, b"previous companion");
    assert!(!journal::path_for(&chapter)?.exists());
    assert!(!workspace::suffix(&out, ".revayat-part")?.exists());
    Ok(())
}

#[test]
fn recover_legacy_stage_contract() -> Result {
    use std::collections::BTreeMap;

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let scan = root.join("scan.png");
    RgbImage::new(8, 9).save(&scan)?;
    let chapter = import_input(&scan, &root.join("work"), &ImportOptions::default())?.document;
    let mut doc = ir::load_doc(&chapter)?;
    for normalize in [true, false] {
        doc.meta.insert("stage_seq".into(), serde_json::json!(8));
        ir::save_doc(&doc, &chapter)?;
        let mut after = doc.clone();
        if normalize {
            revayat_ir::stages::stamp_stage(&mut after, "export", Default::default(), None, None)?;
        } else {
            after
                .stages
                .insert("export".into(), serde_json::json!({"legacy": true}));
        }
        let out = root.join("edition.cbz");
        fs::write(workspace::suffix(&out, ".revayat-part")?, b"new issue")?;
        journal::write(
            &chapter,
            &out,
            BTreeMap::from([("edition.cbz".into(), ir::sha256_bytes(b"new issue"))]),
            serde_json::json!({"format":"cbz"}),
            serde_json::json!({}),
            &after,
            BTreeMap::new(),
        )?;
        assert!(revayat_io::export::reconcile_pending(&chapter)?);
        assert_eq!(fs::read(&chapter)?, ir::json_bytes(&after)?);
        assert_eq!(fs::read(&out)?, b"new issue");
        assert!(!journal::path_for(&chapter)?.exists());
    }
    Ok(())
}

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
