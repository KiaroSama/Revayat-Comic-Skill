use super::*;
use revayat_ir::{ir, journal};
use std::collections::BTreeMap;

#[test]
fn retry_finishes_a_prepared_review_with_equal_chapter_hashes()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::staged();
    let root = &fixture.cwd;
    image::RgbImage::from_pixel(24, 30, image::Rgb([210, 220, 230])).save(root.join("scan.png"))?;
    let source = fs::read(root.join("scan.png"))?;
    let chapter = "work/comic.json";
    let doc = root.join(chapter);
    success(&fixture.run(&["import", "scan.png", "--out", "work"], b""));
    let export = [
        "export",
        "--doc",
        chapter,
        "--draft",
        "--out",
        "book.cbz",
        "--review-docx",
        "notes.docx",
    ];
    success(&fixture.run(&export, b""));

    // Leave a prepared pair on disk as if the first run had stopped before promotion.
    let book = root.join("book.cbz");
    let notes = root.join("notes.docx");
    let stage = root.join("book.cbz.revayat-part");
    let companion = root.join("notes.docx.revayat-part");
    fs::rename(&book, &stage)?;
    fs::rename(&notes, &companion)?;
    let record = journal::write(
        &doc,
        &book,
        BTreeMap::from([
            ("book.cbz".into(), ir::sha256_file(&stage)?),
            (journal::REVIEW_ENTRY.into(), ir::sha256_file(&companion)?),
        ]),
        json!({"format":"cbz", "review_destination":notes}),
        json!({}),
        &ir::load_doc(&doc)?,
        BTreeMap::new(),
    )?;
    assert_eq!(record.document, record.document_after);

    success(&fixture.run(&export, b""));
    assert!(!journal::path_for(&doc)?.exists() && !stage.exists() && !companion.exists());
    assert!(fs::read(&notes)?.starts_with(b"PK"));
    success(&fixture.run(
        &["qa", "package", "--doc", chapter, "--package", "book.cbz"],
        b"",
    ));
    assert_eq!(source, fs::read(root.join("scan.png"))?);
    Ok(())
}

#[test]
fn rotated_scans_keep_the_same_cleaning_and_lettering_coordinates()
-> Result<(), Box<dyn std::error::Error>> {
    use image::{ImageEncoder, Rgb, RgbImage, codecs::png::PngEncoder, imageops};

    let original = RgbImage::from_fn(500, 400, |x, y| {
        if (183..317).contains(&x) && (140..156).contains(&y) {
            Rgb([25; 3])
        } else if x < 20 && y > 360 {
            Rgb([31, 74, 173])
        } else {
            Rgb([245; 3])
        }
    });
    let mut controls = Vec::new();
    for rotated in [false, true] {
        let fixture = Fixture::staged();
        let root = &fixture.cwd;
        let source = root.join("scan.png");
        if rotated {
            let stored = imageops::rotate270(&original);
            let mut encoder = PngEncoder::new(File::create(&source)?);
            encoder.set_exif_metadata(
                b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec(),
            )?;
            encoder.write_image(stored.as_raw(), 400, 500, image::ExtendedColorType::Rgb8)?;
        } else {
            original.save(&source)?;
        }
        let raw = fs::read(&source)?;
        let doc = "work/comic.json";
        let path = root.join(doc);
        success(&fixture.run(
            &[
                "import",
                "scan.png",
                "--out",
                "work",
                "--source-language",
                "en",
            ],
            b"",
        ));
        success(&fixture.run(&["detect", "--doc", doc], b""));
        let mut chapter: Value = serde_json::from_slice(&fs::read(&path)?)?;
        let boxes: Vec<_> = chapter["pages"][0]["regions"]
            .as_array()
            .ok_or("regions")?
            .iter()
            .map(|r| r["bbox"].clone())
            .collect();
        chapter["pages"][0]["regions"] = json!([{
            "id":"caption","kind":"caption","bbox":[50,40,400,300],
            "source_text":"That night","target_text":"آن شب","locked":true
        }]);
        fs::write(&path, serde_json::to_vec(&chapter)?)?;
        for command in ["mask", "clean", "typeset"] {
            success(&fixture.run(&[command, "--doc", doc], b""));
        }
        let result: Value = serde_json::from_slice(&fs::read(path)?)?;
        let mut stages = Vec::new();
        for field in ["clean", "final"] {
            let file = result["pages"][0][field].as_str().ok_or("stage")?;
            let output = image::open(root.join("work").join(file))?.to_rgb8();
            assert_eq!(output.dimensions(), original.dimensions());
            for (x, y, pixel) in output.enumerate_pixels() {
                if !(50..450).contains(&x) || !(40..340).contains(&y) {
                    assert_eq!(pixel, original.get_pixel(x, y));
                }
            }
            stages.push(output);
        }
        assert_ne!(stages[0], stages[1]);
        assert_eq!(fs::read(source)?, raw);
        controls.push((boxes, stages));
    }
    assert_eq!(controls[0], controls[1]);
    Ok(())
}
