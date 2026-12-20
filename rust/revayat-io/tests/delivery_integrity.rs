use std::{fs, path::Path};

use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, Rgba};
use revayat_io::{
    ExportFormat, ExportOptions, ExportPage, ImportOptions, export::export_document_with_review,
    export_document, import_input, package::check_package, writers::export_pdf,
};
use serde_json::Value;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn source(root: &Path) -> std::result::Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let page = root.join("page.png");
    RgbImage::from_pixel(24, 30, Rgb([210, 220, 230])).save(&page)?;
    Ok(import_input(&page, &root.join("work"), &ImportOptions::default())?.document)
}

#[test]
fn rejected_review_preserves_the_previous_delivery_and_chapter() -> Result {
    let dir = tempfile::tempdir()?;
    let doc = source(dir.path())?;
    let old = fs::read(&doc)?;
    let output = dir.path().join("already approved.cbz");
    fs::write(&output, b"old comic")?;
    let occupied = dir.path().join("occupied.docx");
    fs::create_dir(&occupied)?;
    for review in [
        dir.path().join("wrong.pdf"),
        occupied,
        output.join("review.docx"),
    ] {
        assert!(
            export_document_with_review(
                &doc,
                &output,
                None,
                &ExportOptions::default(),
                Some(&review),
                |_| Ok(())
            )
            .is_err()
        );
        assert_eq!(fs::read(&output)?, b"old comic");
        assert_eq!(fs::read(&doc)?, old);
        assert!(!revayat_ir::journal::path_for(&doc)?.exists());
        assert!(
            !dir.path()
                .join("already approved.cbz.revayat-part")
                .exists()
        );
    }
    Ok(())
}

#[test]
fn paired_review_matches_the_committed_snapshot_for_every_format() -> Result {
    let dir = tempfile::tempdir()?;
    let doc = source(dir.path())?;
    for name in ["issue.cbz", "issue.pdf", "pages out"] {
        let out = dir.path().join(name);
        let review = if name == "pages out" {
            out.join("notes.docx")
        } else {
            dir.path().join("notes.docx")
        };
        for _ in 0..2 {
            let (_, companion) = export_document_with_review(
                &doc,
                &out,
                None,
                &ExportOptions::default(),
                Some(&review),
                |_| Ok(()),
            )?;
            let companion = companion.ok_or("missing review")?;
            assert_eq!(companion.path, review);
            assert_eq!((companion.pages, companion.regions), (1, 0));
            assert!(companion.review_only);
            assert_eq!(companion.sha256, revayat_ir::ir::sha256_file(&review)?);
            assert_eq!(
                companion.snapshot_sha256,
                revayat_ir::ir::sha256_file(&doc)?
            );
            assert!(
                zip::ZipArchive::new(fs::File::open(&review)?)?
                    .by_name("word/document.xml")
                    .is_ok()
            );
            assert!(check_package(&out, &doc)?.ok);
        }
    }
    Ok(())
}

#[test]
fn occupied_review_stage_preserves_a_previous_pair_in_every_format() -> Result {
    use revayat_ir::{journal, workspace};

    for name in ["issue.cbz", "issue.pdf", "pages out"] {
        let dir = tempfile::tempdir()?;
        let chapter = source(dir.path())?;
        let output = dir.path().join(name);
        let review = if name == "pages out" {
            output.join("notes.docx")
        } else {
            dir.path().join("notes.docx")
        };
        let export = || {
            export_document_with_review(
                &chapter,
                &output,
                None,
                &ExportOptions::default(),
                Some(&review),
                |_| Ok(()),
            )
        };
        export()?;
        let before = fs::read(&chapter)?;
        let comic = if output.is_dir() {
            output.join("0001.png")
        } else {
            output.clone()
        };
        let previous = fs::read(&comic)?;
        fs::write(&review, b"editor's copy")?;
        let stage = workspace::suffix(&review, ".revayat-part")?;
        fs::write(&stage, b"foreign stage")?;
        assert!(export().is_err());
        assert_eq!(fs::read(&chapter)?, before);
        assert_eq!(fs::read(&comic)?, previous);
        assert_eq!(fs::read(&review)?, b"editor's copy");
        assert_eq!(fs::read(&stage)?, b"foreign stage");
        assert!(!journal::path_for(&chapter)?.exists());
        assert!(!workspace::suffix(&output, ".revayat-part")?.exists());
        for path in [&output, &review] {
            assert!(!workspace::suffix(path, ".revayat-claim")?.exists());
        }
        fs::remove_file(stage)?;
        export()?;
        assert!(fs::read(&review)?.starts_with(b"PK"));
    }
    Ok(())
}

#[test]
fn directory_verification_checks_metadata_and_keeps_sidecars() -> Result {
    let dir = tempfile::tempdir()?;
    let doc = source(dir.path())?;
    let out = dir.path().join("book");
    export_document(&doc, &out, None, &ExportOptions::default())?;
    fs::write(out.join("translation-log.md"), "reviewed")?;
    assert!(check_package(&out, &doc)?.ok);
    let metadata = out.join("ComicInfo.xml");
    let original = fs::read(&metadata)?;
    for changed in [
        b"".as_slice(),
        b"<ComicInfo",
        b"<ComicInfo><PageCount>9</PageCount></ComicInfo>",
    ] {
        fs::write(&metadata, changed)?;
        assert!(
            check_package(&out, &doc)?
                .findings
                .iter()
                .any(|finding| finding.code == "archive-metadata")
        );
    }
    fs::write(metadata, original)?;
    assert!(check_package(&out, &doc)?.ok);
    let mut legacy: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    let stamp = &mut legacy["stages"]["export"];
    stamp
        .as_object_mut()
        .ok_or("stamp")?
        .remove("comic_info_sha256");
    for entry in stamp["editions"]
        .as_object_mut()
        .ok_or("editions")?
        .values_mut()
    {
        entry
            .as_object_mut()
            .ok_or("edition")?
            .remove("comic_info_sha256");
    }
    fs::write(&doc, serde_json::to_vec(&legacy)?)?;
    assert!(!check_package(&out, &doc)?.ok);
    export_document(&doc, &out, None, &ExportOptions::default())?;
    assert!(check_package(&out, &doc)?.ok);
    assert_eq!(
        fs::read_to_string(out.join("translation-log.md"))?,
        "reviewed"
    );
    Ok(())
}

#[test]
fn lossless_pdf_rejects_float_samples_and_keeps_integer_output() -> Result {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("prior.pdf");
    fs::write(&out, b"old pdf")?;
    for image in [
        DynamicImage::ImageRgb32F(ImageBuffer::from_pixel(8, 8, Rgb([0.5001, 0.5002, 0.5003]))),
        DynamicImage::ImageRgba32F(ImageBuffer::from_pixel(
            8,
            8,
            Rgba([0.5001, 0.5002, 0.5003, 0.8001]),
        )),
    ] {
        let path = dir.path().join("linear.tiff");
        image.save(&path)?;
        let page = ExportPage::new(&path);
        let options = ExportOptions {
            draft: true,
            ..Default::default()
        };
        let refusal = export_pdf(&[page], &out, &options).expect_err("float lossless PDF");
        assert!(refusal.to_string().contains("draft CBZ"));
        assert_eq!(fs::read(&out)?, b"old pdf");
        let converted = dir.path().join("selected-compression.pdf");
        let compressed = ExportOptions {
            quality: 80,
            ..options
        };
        let report = export_pdf(&[ExportPage::new(&path)], &converted, &compressed)?;
        assert!(report.manifest[0].lossy);
    }
    let doc = source(dir.path())?;
    export_document(
        &doc,
        &out,
        Some(ExportFormat::Pdf),
        &ExportOptions::default(),
    )?;
    assert!(check_package(&out, &doc)?.ok);
    Ok(())
}

#[test]
fn import_medians_use_both_middle_observations() -> Result {
    let dir = tempfile::tempdir()?;
    let pages = dir.path().join("pages");
    fs::create_dir(&pages)?;
    for (i, (w, h)) in [(81, 180), (120, 101), (94, 160)].into_iter().enumerate() {
        RgbImage::new(w, h).save(pages.join(format!("{i}.png")))?;
        let report = import_input(
            &pages,
            &dir.path().join(format!("work-{i}")),
            &ImportOptions::default(),
        )?;
        assert_eq!(
            report.median_size,
            [[81.0, 180.0], [100.5, 140.5], [94.0, 160.0]][i]
        );
    }
    Ok(())
}

#[test]
fn paired_journal_refuses_a_document_edited_during_staging() -> Result {
    use revayat_ir::{ir, journal};
    use serde_json::json;
    use std::collections::BTreeMap;

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let doc = source(root)?;
    let original = ir::sha256_file(&doc)?;
    let mut after = ir::load_doc(&doc)?;
    after.stages.insert("export".into(), json!({"tested":true}));
    let primary = root.join("book.cbz");
    let review = root.join("review notes.docx");
    fs::write(&primary, b"previous comic")?;
    fs::write(&review, b"previous review")?;
    fs::write(root.join("book.cbz.revayat-part"), b"new comic")?;
    fs::write(root.join("review notes.docx.revayat-part"), b"new review")?;

    let prepare = |before: &str, document: &revayat_ir::ComicDocument| {
        journal::write_for_generation(
            &doc,
            &primary,
            BTreeMap::from([
                ("book.cbz".into(), ir::sha256_bytes(b"new comic")),
                (
                    journal::REVIEW_ENTRY.into(),
                    ir::sha256_bytes(b"new review"),
                ),
            ]),
            json!({"format":"cbz","review_destination":review}),
            json!({}),
            (before, document),
            BTreeMap::new(),
        )
    };

    let mut edited = ir::load_doc(&doc)?;
    edited.meta.insert("title".into(), json!("External edit"));
    ir::save_doc(&edited, &doc)?;
    let edited_sha = ir::sha256_file(&doc)?;
    assert_eq!(
        prepare(&original, &after).err().map(|error| error.code()),
        Some("transaction_conflict")
    );
    assert_eq!(ir::sha256_file(&doc)?, edited_sha);
    assert_eq!(fs::read(&primary)?, b"previous comic");
    assert_eq!(fs::read(&review)?, b"previous review");
    assert!(!journal::path_for(&doc)?.exists());

    edited
        .stages
        .insert("export".into(), json!({"tested":true}));
    let record = prepare(&edited_sha, &edited)?;
    assert_eq!(record.document, edited_sha);
    assert_eq!(record.schema, 5);
    assert_eq!(record.review_destination(), Some(review.as_path()));
    Ok(())
}

#[test]
fn interrupted_pair_recovers_both_outputs_or_rolls_back_both() -> Result {
    use revayat_ir::{ir, journal};
    use serde_json::json;
    use std::collections::BTreeMap;

    for (repeat, missing_companion_stage) in
        [(false, false), (false, true), (true, false), (true, true)]
    {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let doc = source(root)?;
        if repeat {
            export_document(
                &doc,
                &root.join("book.cbz"),
                None,
                &ExportOptions::default(),
            )?;
        }
        let original_doc = fs::read(&doc)?;
        let primary = root.join("book.cbz");
        let companion = root.join("notes.docx");
        fs::write(&primary, b"previous comic")?;
        fs::write(&companion, b"previous review")?;
        let primary_stage = root.join("book.cbz.revayat-part");
        let companion_stage = root.join("notes.docx.revayat-part");
        fs::write(&primary_stage, b"new comic")?;
        fs::write(&companion_stage, b"new review")?;
        let mut after = ir::load_doc(&doc)?;
        if !repeat {
            after.stages.insert("export".into(), json!({"tested":true}));
        }
        let record = journal::write(
            &doc,
            &primary,
            BTreeMap::from([
                ("book.cbz".into(), ir::sha256_file(&primary_stage)?),
                (
                    journal::REVIEW_ENTRY.into(),
                    ir::sha256_file(&companion_stage)?,
                ),
            ]),
            json!({"format":"cbz","review_destination":companion}),
            json!({}),
            &after,
            BTreeMap::new(),
        )?;
        assert_eq!(record.document == record.document_after, repeat);
        let backups = root.join("book.cbz.revayat-kept");
        fs::create_dir(&backups)?;
        fs::rename(&primary, backups.join("book.cbz"))?;
        fs::rename(&primary_stage, &primary)?;
        if missing_companion_stage {
            fs::remove_file(&companion_stage)?;
        }
        assert!(revayat_io::export::reconcile_pending(&doc)?);
        if missing_companion_stage {
            assert_eq!(fs::read(&primary)?, b"previous comic");
            assert_eq!(fs::read(&companion)?, b"previous review");
            assert_eq!(fs::read(&doc)?, original_doc);
        } else {
            assert_eq!(fs::read(&primary)?, b"new comic");
            assert_eq!(fs::read(&companion)?, b"new review");
            assert_eq!(fs::read(&doc)?, ir::json_bytes(&after)?);
        }
        assert!(!journal::path_for(&doc)?.exists());
        assert!(!companion_stage.exists());
        assert!(!backups.exists());
        assert!(!root.join("notes.docx.revayat-kept").exists());
    }
    Ok(())
}

#[test]
fn relocated_deliveries_select_matching_content_across_recorded_editions() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let input = root.join("source.png");
    RgbImage::from_fn(32, 32, |x, y| {
        Rgb([(x * 7) as u8, (y * 3) as u8, (x * y) as u8])
    })
    .save(&input)?;
    let doc = import_input(&input, &root.join("work"), &ImportOptions::default())?.document;

    // Same metadata, distinct page samples at two quality levels, and a duplicate of the first.
    let folders = ["low", "high", "low again", "draft"];
    for (name, quality) in folders.into_iter().zip([25, 95, 25, 95]) {
        export_document(
            &doc,
            &root.join(name),
            None,
            &ExportOptions {
                quality,
                draft: name == "draft",
                ..Default::default()
            },
        )?;
    }
    assert_ne!(
        fs::read(root.join("low/0001.jpg"))?,
        fs::read(root.join("high/0001.jpg"))?
    );
    assert_eq!(
        fs::read(root.join("low/ComicInfo.xml"))?,
        fs::read(root.join("high/ComicInfo.xml"))?
    );
    let copy = root.join("delivered");
    for name in folders {
        fs::rename(root.join(name), &copy)?;
        fs::write(copy.join("translation-log.md"), "reviewed")?;
        assert!(check_package(&copy, &doc)?.ok, "{name}");
        fs::rename(&copy, root.join(name))?;
    }

    // The draft metadata belongs to a different set of page bytes.
    fs::rename(root.join("low"), &copy)?;
    fs::copy(root.join("draft/ComicInfo.xml"), copy.join("ComicInfo.xml"))?;
    assert!(!check_package(&copy, &doc)?.ok);
    fs::remove_file(copy.join("ComicInfo.xml"))?;
    assert!(!check_package(&copy, &doc)?.ok);
    for ext in ["cbz", "pdf"] {
        // Both recorded destinations contain an equivalent complete proof.
        for dest in ["one", "two"] {
            export_document(
                &doc,
                &root.join(format!("{dest}.{ext}")),
                None,
                &ExportOptions::default(),
            )?;
        }
        let one = root.join(format!("one.{ext}"));
        let two = root.join(format!("two.{ext}"));
        assert_eq!(fs::read(&one)?, fs::read(two)?);
        let relocated = root.join(format!("delivered.{ext}"));
        fs::rename(one, &relocated)?;
        assert!(check_package(&relocated, &doc)?.ok, "{ext}");
    }
    Ok(())
}
