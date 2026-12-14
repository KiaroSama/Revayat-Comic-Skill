use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

use image::{ImageEncoder, Rgb, RgbImage, codecs::png::PngEncoder};
use revayat_io::{
    ExportOptions, ImportOptions, export_document, import_input, package::check_package,
};
use serde_json::{Value, json};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn pixels() -> RgbImage {
    RgbImage::from_fn(11, 7, |x, y| {
        Rgb([(x * 17) as u8, (y * 23) as u8, (x + y) as u8])
    })
}

fn exif(tag: u8) -> Vec<u8> {
    let mut tiff = b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    tiff.extend([tag, 0, 0, 0, 0, 0, 0, 0]);
    tiff
}

fn scanned_png(path: &Path, tag: u8) -> Result {
    let image = pixels();
    let mut enc = PngEncoder::new(fs::File::create(path)?);
    enc.set_exif_metadata(exif(tag))?;
    enc.write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(())
}

fn expected_pixels(tag: u8) -> RgbImage {
    let input = pixels();
    let (w, h) = input.dimensions();
    let (width, height) = if tag >= 5 { (h, w) } else { (w, h) };
    RgbImage::from_fn(width, height, |x, y| {
        let (sx, sy) = match tag {
            1 => (x, y),
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            8 => (w - 1 - y, x),
            _ => unreachable!(),
        };
        *input.get_pixel(sx, sy)
    })
}

#[test]
fn eight_scan_orientations_preserve_archives_and_display_pdf_samples() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let src = root.join("scans");
    fs::create_dir(&src)?;
    for tag in 1..=8 {
        scanned_png(&src.join(format!("{tag}.png")), tag)?;
    }
    let work = root.join("work");
    let book = import_input(&src, &work, &ImportOptions::default())?;
    let archive = root.join("book.cbz");
    let pdf = root.join("book.pdf");
    for dest in [&archive, &pdf] {
        export_document(&book.document, dest, None, &ExportOptions::default())?;
        assert!(check_package(dest, &book.document)?.ok);
    }
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    let restored = root.join("roundtrip");
    let plain = import_input(&pdf, &restored, &ImportOptions::default())?;
    for (index, page) in book.pages.iter().enumerate() {
        let tag = u8::try_from(index + 1)?;
        let expected = expected_pixels(tag);
        assert_eq!(
            (page.width, page.height),
            expected.dimensions(),
            "orientation {tag}"
        );
        let bytes = fs::read(src.join(format!("{tag}.png")))?;
        assert_eq!(fs::read(work.join(&page.image))?, bytes);
        let mut member = Vec::new();
        zip.by_name(&format!("{tag:04}.png"))?
            .read_to_end(&mut member)?;
        assert_eq!(member, bytes);
        assert_eq!(
            image::open(restored.join(&plain.pages[index].image))?.to_rgb8(),
            expected,
            "orientation {tag}"
        );
    }
    Ok(())
}

#[test]
fn legacy_oriented_coordinates_require_fresh_import_before_replacing_a_book() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let src = root.join("flipped.png");
    scanned_png(&src, 2)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    let actual = root.join("previous.pdf");
    export_document(&doc, &actual, None, &ExportOptions::default())?;
    let mut old: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    old["pages"][0]
        .as_object_mut()
        .ok_or("page")?
        .remove("source_orientation");
    let bytes = serde_json::to_vec_pretty(&old)?;
    fs::write(&doc, &bytes)?;
    assert!(
        check_package(&actual, &doc)?
            .findings
            .iter()
            .any(|f| f.code == "archive-evidence")
    );
    let source_path = root
        .join("work")
        .join(old["pages"][0]["image"].as_str().ok_or("source image")?);
    let detached = root.join("retained-scan.png");
    fs::rename(&source_path, &detached)?;
    let report = check_package(&actual, &doc)?;
    assert!(report.ok && report.findings.is_empty());
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].severity, "warning");
    assert_eq!(report.warnings[0].code, "archive-evidence");
    scanned_png(&source_path, 1)?;
    assert_eq!(check_package(&actual, &doc)?.warnings.len(), 1);
    fs::remove_file(&source_path)?;
    fs::rename(&detached, &source_path)?;
    let mut invalid = old.clone();
    invalid["pages"][0]["source_orientation"] = json!(9);
    fs::write(&doc, serde_json::to_vec(&invalid)?)?;
    assert!(!check_package(&actual, &doc)?.ok);
    fs::write(&doc, &bytes)?;
    let pdf = root.join("existing.pdf");
    fs::write(&pdf, b"original delivery")?;
    let error = export_document(
        &doc,
        &pdf,
        None,
        &ExportOptions {
            draft: true,
            ..Default::default()
        },
    )
    .expect_err("legacy coordinates must be preserved");
    assert!(error.to_string().contains("re-import"), "{error}");
    assert_eq!(fs::read(&pdf)?, b"original delivery");
    assert_eq!(fs::read(&doc)?, bytes);
    Ok(())
}

#[test]
fn legacy_receipt_field_names_work_for_packages_and_review_documents() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let src = root.join("mirrored.png");
    scanned_png(&src, 2)?;
    let work = root.join("work");
    let doc = import_input(&src, &work, &ImportOptions::default())?.document;
    let pdf = root.join("chapter.pdf");
    let cbz = root.join("chapter.cbz");
    let folder = root.join("pages out");
    for out in [&pdf, &cbz, &folder] {
        export_document(&doc, out, None, &ExportOptions::default())?;
    }
    let mut legacy: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    let version = legacy.as_object_mut().ok_or("chapter")?.remove("version");
    legacy["schema_version"] = version.ok_or("version")?;
    let page = legacy["pages"][0].as_object_mut().ok_or("page")?;
    page.remove("source_orientation");
    let image = page.remove("image").ok_or("image")?;
    let local = work.join(image.as_str().ok_or("image path")?);
    page.insert("source_path".into(), image.clone());
    let bytes = serde_json::to_vec_pretty(&legacy)?;
    fs::write(&doc, &bytes)?;

    let report = check_package(&pdf, &doc)?;
    assert!(!report.ok && report.warnings.is_empty());
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].code, "archive-evidence");
    for out in [&cbz, &folder] {
        assert!(check_package(out, &doc)?.ok);
    }
    let word = root.join("review.docx");
    let review = revayat_io::reviewdocx::export_review_document(&doc, &word)?;
    assert_eq!(review.snapshot_sha256, revayat_ir::ir::sha256_bytes(&bytes));
    fs::remove_file(local)?;
    let detached = check_package(&pdf, &doc)?;
    assert!(detached.ok && detached.findings.is_empty());
    assert_eq!(detached.warnings.len(), 1);
    assert_eq!(fs::read(&doc)?, bytes);

    legacy["pages"][0]["image"] = image;
    fs::write(&doc, serde_json::to_vec(&legacy)?)?;
    assert!(!check_package(&pdf, &doc)?.ok);
    let retained = fs::read(&word)?;
    for invalid in [
        json!({"version": 1, "schema_version": 1}),
        json!({"schema_version": 2}),
    ] {
        let mut bad = invalid;
        bad["pages"] = legacy["pages"].clone();
        fs::write(&doc, serde_json::to_vec(&bad)?)?;
        assert!(check_package(&pdf, &doc).is_err());
        assert!(revayat_io::reviewdocx::export_review_document(&doc, &word).is_err());
        assert_eq!(fs::read(&word)?, retained);
    }
    Ok(())
}

#[test]
fn mislabeled_scans_and_legacy_workspaces_deliver_the_original_encoding() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let src = root.join("scan.jpg");
    scanned_png(&src, 1)?;
    let work = root.join("work");
    let book = import_input(&src, &work, &ImportOptions::default())?;
    assert_eq!(
        book.pages[0].image.extension().and_then(|e| e.to_str()),
        Some("png")
    );
    let mut legacy: Value = serde_json::from_slice(&fs::read(&book.document)?)?;
    let old_name = "pages/legacy.jpg";
    fs::rename(work.join(&book.pages[0].image), work.join(old_name))?;
    legacy["pages"][0]["image"] = json!(old_name);
    fs::write(&book.document, serde_json::to_vec(&legacy)?)?;
    for name in ["delivery.cbz", "delivery.pdf", "pages out"] {
        let dest = root.join(name);
        let report = export_document(&book.document, &dest, None, &ExportOptions::default())?;
        assert!(check_package(&dest, &book.document)?.ok);
        if name != "delivery.pdf" {
            assert_eq!(report.manifest[0].name, "0001.png");
        }
        if dest.is_dir() {
            assert_eq!(fs::read(dest.join("0001.png"))?, fs::read(&src)?);
        }
    }
    Ok(())
}

#[test]
fn pdf_xobject_placement_ignores_embedded_camera_orientation() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let jpeg = root.join("raw.jpg");
    pixels().save(&jpeg)?;
    let original = fs::read(&jpeg)?;
    let work = root.join("work");
    let doc = import_input(&jpeg, &work, &ImportOptions::default())?.document;
    let output = root.join("raw.pdf");
    export_document(&doc, &output, None, &ExportOptions::default())?;
    let mut pdf = lopdf::Document::load(&output)?;
    let mut app = b"Exif\0\0".to_vec();
    app.extend(exif(6));
    let mut tagged = vec![0xff, 0xd8, 0xff, 0xe1];
    tagged.extend(u16::try_from(app.len() + 2)?.to_be_bytes());
    tagged.extend(app);
    tagged.extend(&original[2..]);
    let stream = pdf
        .objects
        .values_mut()
        .filter_map(|obj| obj.as_stream_mut().ok())
        .find(|s| s.dict.get(b"Filter").and_then(lopdf::Object::as_name).ok() == Some(b"DCTDecode"))
        .ok_or("JPEG")?;
    stream.set_content(tagged);
    pdf.save(&output)?;
    let other = root.join("imported");
    let book = import_input(&output, &other, &ImportOptions::default())?;
    assert_eq!(
        image::open(other.join(&book.pages[0].image))?.to_rgb8(),
        image::ImageReader::new(Cursor::new(original))
            .with_guessed_format()?
            .decode()?
            .to_rgb8()
    );
    Ok(())
}

#[test]
fn pre_orientation_archives_keep_raw_dimensions_only_for_the_original_scan() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let scans = root.join("scans");
    fs::create_dir(&scans)?;
    for tag in 5..=8 {
        scanned_png(&scans.join(format!("{tag}.png")), tag)?;
    }
    let work = root.join("work");
    let doc = import_input(&scans, &work, &ImportOptions::default())?.document;
    let outputs = [root.join("pages.cbz"), root.join("loose")];
    for out in &outputs {
        export_document(&doc, out, None, &ExportOptions::default())?;
    }
    let mut receipt: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    for page in receipt["pages"].as_array_mut().ok_or("pages")? {
        page["width"] = json!(11);
        page["height"] = json!(7);
    }
    for edition in receipt["stages"]["export"]["editions"]
        .as_object_mut()
        .ok_or("editions")?
        .values_mut()
    {
        for row in edition["manifest"].as_array_mut().ok_or("manifest")? {
            row["width"] = json!(11);
            row["height"] = json!(7);
        }
    }
    fs::write(&doc, serde_json::to_vec(&receipt)?)?;
    for out in &outputs {
        assert!(!check_package(out, &doc)?.ok);
    }
    for page in receipt["pages"].as_array_mut().ok_or("pages")? {
        page.as_object_mut()
            .ok_or("page")?
            .remove("source_orientation");
    }
    fs::write(&doc, serde_json::to_vec(&receipt)?)?;
    for out in &outputs {
        assert!(check_package(out, &doc)?.ok);
    }
    fs::rename(work.join("pages"), root.join("retained"))?;
    for out in &outputs {
        assert!(check_package(out, &doc)?.ok);
    }
    receipt["pages"][0]["sha256"] = json!("different source");
    fs::write(&doc, serde_json::to_vec(&receipt)?)?;
    for out in &outputs {
        assert!(!check_package(out, &doc)?.ok);
    }
    Ok(())
}

#[test]
fn mirror_marker_and_source_aliases_must_agree_with_the_receipt() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let src = root.join("mirror.png");
    scanned_png(&src, 2)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    let outputs = [
        root.join("book.pdf"),
        root.join("book.cbz"),
        root.join("loose"),
    ];
    for out in &outputs {
        export_document(&doc, out, None, &ExportOptions::default())?;
    }
    let word = root.join("review.docx");
    fs::write(&word, b"approved")?;
    let mut data: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    data["pages"][0]["source_orientation"] = json!(1);
    fs::write(&doc, serde_json::to_vec(&data)?)?;
    for out in &outputs {
        assert!(!check_package(out, &doc)?.ok);
    }
    data["pages"][0]["source_orientation"] = json!(2);
    data["pages"][0]["source_path"] = json!("pages/another.png");
    fs::write(&doc, serde_json::to_vec(&data)?)?;
    for out in &outputs {
        assert!(!check_package(out, &doc)?.ok);
    }
    assert!(revayat_io::reviewdocx::export_review_document(&doc, &word).is_err());
    assert_eq!(fs::read(word)?, b"approved");
    Ok(())
}

#[test]
fn archived_scans_and_normalized_copies_use_the_right_orientation_evidence() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let source = root.join("turned.png");
    scanned_png(&source, 6)?;
    let work = root.join("work");
    let doc = import_input(&source, &work, &ImportOptions::default())?.document;
    let originals = [root.join("raw.cbz"), root.join("raw")];
    let normalized = [root.join("small.cbz"), root.join("small")];
    for out in &originals {
        export_document(&doc, out, None, &ExportOptions::default())?;
    }
    for out in &normalized {
        let options = ExportOptions {
            quality: 85,
            ..Default::default()
        };
        export_document(&doc, out, None, &options)?;
    }
    let good = fs::read(&doc)?;
    let mut changed: Value = serde_json::from_slice(&good)?;
    changed["pages"][0]["source_orientation"] = json!(8);
    for out in originals.iter().chain(&normalized) {
        assert!(check_package(out, &doc)?.ok);
    }
    fs::write(&doc, serde_json::to_vec(&changed)?)?;
    for out in originals.iter().chain(&normalized) {
        let report = check_package(out, &doc)?;
        assert!(!report.ok && report.findings[0].code == "archive-evidence");
    }
    fs::rename(work.join("pages"), root.join("retained"))?;
    for out in &originals {
        assert!(!check_package(out, &doc)?.ok);
    }
    fs::write(&doc, good)?;
    for out in &originals {
        let report = check_package(out, &doc)?;
        assert!(report.ok && report.warnings.is_empty());
    }
    for out in &normalized {
        let report = check_package(out, &doc)?;
        assert!(report.ok && report.warnings.len() == 1);
    }
    Ok(())
}
