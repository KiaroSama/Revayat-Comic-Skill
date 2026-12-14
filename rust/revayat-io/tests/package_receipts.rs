use std::{fs, path::Path};

use image::{Rgb, RgbImage};
use revayat_io::{
    ExportOptions, ImportOptions, export_document, import_input, package::check_package,
};
use serde_json::{Value, json};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn reject(doc: &Path, out: &Path, chapter: &Value) -> Result {
    let bytes = serde_json::to_vec(chapter)?;
    fs::write(doc, &bytes)?;
    let report = check_package(out, doc)?;
    assert!(!report.ok, "{}", out.display());
    assert!(report.findings.iter().any(|f| f.code == "archive-evidence"));
    assert_eq!(fs::read(doc)?, bytes);
    Ok(())
}

#[test]
fn file_delivery_needs_a_whole_package_digest_even_with_intact_pages() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = root.join("scan.png");
    RgbImage::new(14, 8).save(&src)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    for name in ["comic.cbz", "comic.pdf"] {
        let out = root.join(name);
        let export = export_document(&doc, &out, None, &ExportOptions::default())?;
        let original = fs::read(&doc)?;
        let mut chapter: Value = serde_json::from_slice(&original)?;
        // Also exercise the single-edition receipt used before the editions map.
        chapter["stages"]["export"] = json!(export);
        fs::write(&doc, serde_json::to_vec(&chapter)?)?;
        assert!(check_package(&out, &doc)?.ok);
        chapter["stages"]["export"]
            .as_object_mut()
            .ok_or("export")?
            .remove("package_sha256");
        reject(&doc, &out, &chapter)?;
        for invalid in [Value::Null, json!(42)] {
            chapter["stages"]["export"]["package_sha256"] = invalid;
            reject(&doc, &out, &chapter)?;
        }
        let mut bytes = fs::read(&out)?;
        bytes.extend_from_slice(b"\n% revised\n");
        fs::write(&out, &bytes)?;
        reject(&doc, &out, &chapter)?;
        assert_eq!(fs::read(&out)?, bytes);
        fs::write(&doc, &original)?;
        let report = check_package(&out, &doc)?;
        assert!(!report.ok && report.findings[0].code == "archive-package-bytes");
    }
    Ok(())
}

#[test]
fn explicit_chapter_paper_must_match_the_selected_pdf_receipt() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = root.join("cover.png");
    RgbImage::new(14, 8).save(&src)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    let out = root.join("cover.pdf");
    let mut chapter: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    chapter["pages"][0]["pdf_points"] = json!([513.125, 731.75]);
    fs::write(&doc, serde_json::to_vec(&chapter)?)?;
    export_document(&doc, &out, None, &ExportOptions::default())?;
    let good = fs::read(&doc)?;
    assert!(check_package(&out, &doc)?.ok);
    chapter = serde_json::from_slice(&good)?;
    for invalid in [
        json!([513.126, 731.75]),
        json!([731.75, 513.125]),
        json!([-1, 8]),
        json!([1]),
        Value::Null,
    ] {
        chapter["pages"][0]["pdf_points"] = invalid;
        reject(&doc, &out, &chapter)?;
    }
    fs::write(&doc, good)?;
    assert!(check_package(&out, &doc)?.ok);
    Ok(())
}

#[test]
fn declared_counts_indices_and_ids_must_agree_across_formats() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let source = root.join("scans");
    fs::create_dir(&source)?;
    for i in 0..2 {
        RgbImage::from_pixel(14, 8, Rgb([1, 2, i])).save(source.join(format!("{i}.png")))?;
    }
    let doc = import_input(&source, &root.join("work"), &ImportOptions::default())?.document;
    for name in ["comic.cbz", "comic.pdf", "pages"] {
        let out = root.join(name);
        export_document(&doc, &out, None, &ExportOptions::default())?;
        let good = fs::read(&doc)?;
        assert!(check_package(&out, &doc)?.ok);
        let chapter: Value = serde_json::from_slice(&good)?;
        let mut wrong = chapter.clone();
        wrong["pages"][1]["index"] = json!(0);
        reject(&doc, &out, &wrong)?;
        // Change both IDs so a pairwise comparison alone cannot detect the duplicate.
        let mut repeated = chapter.clone();
        repeated["pages"][1]["id"] = chapter["pages"][0]["id"].clone();
        let mut count = chapter;
        for edition in repeated["stages"]["export"]["editions"]
            .as_object_mut()
            .ok_or("editions")?
            .values_mut()
        {
            edition["manifest"][1]["page"] = edition["manifest"][0]["page"].clone();
        }
        reject(&doc, &out, &repeated)?;
        for edition in count["stages"]["export"]["editions"]
            .as_object_mut()
            .ok_or("editions")?
            .values_mut()
        {
            edition["pages"] = json!(3);
        }
        reject(&doc, &out, &count)?;
        fs::write(&doc, good)?;
    }
    Ok(())
}

#[test]
fn moved_copies_allow_omitted_counts_but_never_an_explicit_null() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = root.join("scan.png");
    RgbImage::new(14, 8).save(&src)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    for name in ["comic.cbz", "pages", "comic.pdf"] {
        let out = root.join(name);
        let receipt = export_document(&doc, &out, None, &ExportOptions::default())?;
        let saved = fs::read(&doc)?;
        let mut chapter: Value = serde_json::from_slice(&saved)?;
        let mut legacy = json!(receipt);
        legacy.as_object_mut().ok_or("receipt")?.remove("pages");
        chapter["stages"]["export"]["editions"] = json!({"a":legacy, "b":receipt});
        fs::write(&doc, serde_json::to_vec(&chapter)?)?;
        assert!(check_package(&out, &doc)?.ok);
        for (first, second) in [("a", "b"), ("b", "a")] {
            let editions = &mut chapter["stages"]["export"]["editions"];
            editions[first] = legacy.clone();
            editions[second]["pages"] = Value::Null;
            reject(&doc, &out, &chapter)?;
        }
        fs::write(&doc, saved)?;
    }
    Ok(())
}

#[test]
fn empty_delivery_fails_even_if_the_receipt_and_chapter_are_empty() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = root.join("scan.png");
    RgbImage::new(14, 8).save(&src)?;
    let doc = import_input(&src, &root.join("work"), &ImportOptions::default())?.document;
    let out = root.join("pages");
    let mut receipt = export_document(&doc, &out, None, &ExportOptions::default())?;
    fs::rename(
        out.join(&receipt.manifest[0].name),
        root.join("removed.png"),
    )?;
    receipt.manifest.clear();
    receipt.pages = 0;
    let mut chapter: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    chapter["pages"] = json!([]);
    chapter["stages"]["export"] = json!(receipt);
    fs::write(&doc, serde_json::to_vec(&chapter)?)?;
    let report = check_package(&out, &doc)?;
    assert!(!report.ok && report.findings.iter().any(|f| f.code == "archive-invalid"));
    Ok(())
}
