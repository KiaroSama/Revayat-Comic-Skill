use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";

#[test]
fn identical_cleanup_pages_keep_distinct_editions_after_moving() {
    let fixture = Fixture::staged();
    RgbImage::from_pixel(32, 24, Rgb([92, 130, 170]))
        .save(fixture.cwd.join("source.png"))
        .unwrap();
    success(&fixture.run(&["import", "source.png", "--out", "work"], b""));
    success(&fixture.run(&["mask", "--doc", DOC], b""));
    success(&fixture.run(&["clean", "--doc", DOC, "--capture-editions"], b""));

    let mut reports = Vec::new();
    for (edition, out, moved) in [
        ("balloons", "balloons.pdf", "moved-balloons.pdf"),
        ("all-lettering", "all.pdf", "moved-all.pdf"),
    ] {
        let export = fixture.run(
            &[
                "export",
                "--doc",
                DOC,
                "--out",
                out,
                "--cleanup-edition",
                edition,
            ],
            b"",
        );
        success(&export);
        reports.push(json_stdout(&export));
        fs::rename(fixture.cwd.join(out), fixture.cwd.join(moved)).unwrap();
    }
    assert_eq!(reports[0]["manifest"], reports[1]["manifest"]);
    assert_ne!(reports[0]["package_sha256"], reports[1]["package_sha256"]);
    for moved in ["moved-balloons.pdf", "moved-all.pdf"] {
        success(&fixture.run(&["qa", "package", "--doc", DOC, "--package", moved], b""));
    }
}

#[test]
fn exports_both_cleanup_editions_with_independent_evidence() {
    let fixture = Fixture::staged();
    fs::create_dir(fixture.cwd.join("source")).unwrap();
    let source = RgbImage::from_fn(96, 80, |x, y| {
        let on_art = (30..66).contains(&x) && (28..52).contains(&y);
        Rgb([if on_art {
            15
        } else if (x + 2 * y) % 5 < 2 {
            187
        } else {
            246
        }; 3])
    });
    source.save(fixture.cwd.join("source/0.png")).unwrap();
    let unchanged = RgbImage::from_pixel(41, 52, Rgb([92, 130, 170]));
    unchanged.save(fixture.cwd.join("source/1.png")).unwrap();
    success(&fixture.run(
        &[
            "import",
            "source",
            "--out",
            "work",
            "--source-language",
            "en",
        ],
        b"",
    ));
    let document = fixture.cwd.join(DOC);
    let read = || -> Value { serde_json::from_slice(&fs::read(&document).unwrap()).unwrap() };
    let mut doc = read();
    doc["meta"]["sfx_policy"] = json!("translate");
    doc["pages"][0]["regions"] = json!([{
        "id": "art-title", "kind": "sfx", "bbox": [0, 0, 96, 80],
        "source_text": "TITLE", "target_text": "عنوان", "locked": true,
    }]);
    fs::write(&document, serde_json::to_vec(&doc).unwrap()).unwrap();
    let immutable = fixture
        .cwd
        .join("work")
        .join(doc["pages"][0]["image"].as_str().unwrap());
    let original_bytes = fs::read(&immutable).unwrap();
    success(&fixture.run(&["mask", "--doc", DOC, "--free-lettering", "glyph"], b""));
    let fresh_mask = read();
    let mut stale_mask = fresh_mask.clone();
    stale_mask["pages"][0]["regions"][0]["bbox"] = json!([4, 4, 48, 48]);
    fs::write(&document, serde_json::to_vec(&stale_mask).unwrap()).unwrap();
    assert!(
        !fixture
            .run(&["clean", "--doc", DOC, "--capture-editions"], b"")
            .status
            .success()
    );
    fs::write(&document, serde_json::to_vec(&fresh_mask).unwrap()).unwrap();

    let export = |edition, out| {
        fixture.run(
            &[
                "export",
                "--doc",
                DOC,
                "--out",
                out,
                "--cleanup-edition",
                edition,
            ],
            b"",
        )
    };
    success(&fixture.run(
        &[
            "clean",
            "--doc",
            DOC,
            "--capture-editions",
            "--bubbles-only",
        ],
        b"",
    ));
    assert!(!export("all-lettering", "all.pdf").status.success());
    assert!(!fixture.cwd.join("all.pdf").exists());
    success(&export("balloons", "balloons.pdf"));
    let first = fixture.cwd.join("balloons.pdf");
    let first_bytes = fs::read(&first).unwrap();

    success(&fixture.run(&["clean", "--doc", DOC, "--capture-editions"], b""));
    success(&export("all-lettering", "all.pdf"));
    let complete = read();
    let editions = &complete["pages"][0]["cleanup_editions"];
    let snapshot = |key: &str| {
        image::open(
            fixture
                .cwd
                .join("work")
                .join(editions[key]["image"].as_str().unwrap()),
        )
        .unwrap()
        .into_rgb8()
    };
    assert_eq!(snapshot("balloons"), source);
    let all = snapshot("all-lettering");
    assert_eq!(all.dimensions(), source.dimensions());
    assert_ne!(all.get_pixel(45, 37), source.get_pixel(45, 37));
    assert_eq!(all.get_pixel(0, 0), source.get_pixel(0, 0));
    for key in ["balloons", "all-lettering"] {
        let untouched = &complete["pages"][1]["cleanup_editions"][key]["image"];
        let untouched = image::open(fixture.cwd.join("work").join(untouched.as_str().unwrap()))
            .unwrap()
            .into_rgb8();
        assert_eq!(untouched, unchanged);
    }
    assert_eq!(fs::read(&first).unwrap(), first_bytes);
    for filename in ["balloons.pdf", "all.pdf"] {
        success(&fixture.run(&["qa", "package", "--doc", DOC, "--package", filename], b""));
    }
    fs::copy(&first, fixture.cwd.join("copied.pdf")).unwrap();
    success(&fixture.run(
        &["qa", "package", "--doc", DOC, "--package", "copied.pdf"],
        b"",
    ));
    assert_eq!(fs::read(immutable).unwrap(), original_bytes);

    let mask = fixture
        .cwd
        .join("work")
        .join(complete["pages"][0]["mask"].as_str().unwrap());
    let good_mask = fs::read(&mask).unwrap();
    fs::write(&mask, b"tampered").unwrap();
    assert!(!export("balloons", "balloons.pdf").status.success());
    fs::write(mask, good_mask).unwrap();

    let mut swapped = complete.clone();
    swapped["pages"][0]["cleanup_editions"]["balloons"] = editions["all-lettering"].clone();
    fs::write(&document, serde_json::to_vec(&swapped).unwrap()).unwrap();
    assert!(!export("balloons", "balloons.pdf").status.success());

    let mut stale = complete.clone();
    stale["pages"][0]["pdf_points"] = json!([150, 234]);
    fs::write(&document, serde_json::to_vec(&stale).unwrap()).unwrap();
    assert!(!export("balloons", "balloons.pdf").status.success());

    let mut stale = complete;
    stale["pages"][0]["regions"][0]["source_text"] = json!("CHANGED SOURCE");
    fs::write(&document, serde_json::to_vec(&stale).unwrap()).unwrap();
    assert!(!export("balloons", "balloons.pdf").status.success());
    assert_eq!(fs::read(first).unwrap(), first_bytes);
}

#[test]
fn reviewed_paper_is_explicit_and_bound_to_the_mask() {
    let fixture = Fixture::staged();
    RgbImage::from_fn(120, 100, |x, y| {
        Rgb([if (51..58).contains(&x) && (43..56).contains(&y) {
            0
        } else {
            250
        }; 3])
    })
    .save(fixture.cwd.join("open.png"))
    .unwrap();
    success(&fixture.run(&["import", "open.png", "--out", "work"], b""));
    let path = fixture.cwd.join(DOC);
    let read = || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    let write =
        |doc: &serde_json::Value| fs::write(&path, serde_json::to_vec(doc).unwrap()).unwrap();
    let mut doc = read();
    doc["pages"][0]["regions"] = json!([{
      "id":"p0001_r001","kind":"speech","bbox":[38,34,42,32],"locked":true,
      "source_text":"I","target_text":"من"
    }]);
    write(&doc);
    let mask = || fixture.run(&["mask", "--doc", DOC], b"");
    let clean = || {
        fixture.run(
            &[
                "clean",
                "--doc",
                DOC,
                "--bubbles-only",
                "--capture-editions",
            ],
            b"",
        )
    };
    success(&mask());
    assert!(!clean().status.success());
    let review = json!({"text_bounds":[38,34,42,32],"points":[[38,17],[84,17],[98,32],[98,70],[84,86],[38,86],[24,70],[24,32]]});
    doc = read();
    doc["pages"][0]["regions"][0]["reviewed_paper"] = review;
    write(&doc);
    assert!(!clean().status.success());
    // The text center is inside a narrow inset, but the complete reviewed
    // balloon belongs to the surrounding panel. Masking must not clip to the inset.
    doc["pages"][0]["panels"] = json!([
        {"id":"outer","bbox":[0,0,120,100]},
        {"id":"inset","bbox":[55,42,8,12]}
    ]);
    write(&doc);
    success(&mask());
    success(&clean());
    doc = read();
    let approved_panels = doc["pages"][0]["panels"].clone();
    doc["pages"][0]["panels"] = json!([{"id":"inset","bbox":[55,42,8,12]}]);
    write(&doc);
    assert!(!mask().status.success());
    doc["pages"][0]["panels"] = approved_panels;
    doc["pages"][0]["regions"][0]["locked"] = json!(false);
    write(&doc);
    assert!(!mask().status.success());
}

#[test]
fn reviewed_ink_requires_current_binary_mask_and_repair() {
    let fixture = Fixture::staged();
    let path = fixture.cwd.join(DOC);
    let source = RgbImage::from_fn(72, 48, |x, y| {
        Rgb([if (30..40).contains(&x) && (16..32).contains(&y) {
            0
        } else {
            240
        }; 3])
    });
    source.save(fixture.cwd.join("ink.png")).unwrap();
    success(&fixture.run(&["import", "ink.png", "--out", "work"], b""));
    let dir = fixture.cwd.join("work/reviewed-masks");
    fs::create_dir(&dir).unwrap();
    let png = dir.join("r1.png");
    let mut pixels = image::GrayImage::from_fn(24, 24, |x, y| {
        image::Luma([if (6..16).contains(&x) && (4..20).contains(&y) {
            255
        } else {
            0
        }])
    });
    pixels.save(&png).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["pages"][0]["regions"] = json!([{"id":"r1","kind":"sign","bbox":[30,16,10,16],"locked":true,
        "source_text":"A","target_text":"آ","reviewed_ink":{"text_bounds":[30,16,10,16],
        "bounds":[24,12,24,24],"path":"reviewed-masks/r1.png","sha256":"wrong"}}]);
    let mask = |d: &serde_json::Value| {
        fs::write(&path, serde_json::to_vec(d).unwrap()).unwrap();
        fixture.run(&["mask", "--doc", DOC], b"")
    };
    assert!(!mask(&doc).status.success());
    doc["pages"][0]["regions"][0]["reviewed_ink"]["sha256"] =
        json!(revayat_ir::ir::sha256_file(&png).unwrap());
    success(&mask(&doc));
    assert!(!fixture.run(&["clean", "--doc", DOC], b"").status.success());
    fs::create_dir(fixture.cwd.join("repair")).unwrap();
    RgbImage::from_pixel(72, 48, Rgb([240; 3]))
        .save(fixture.cwd.join("repair/p0001.png"))
        .unwrap();
    success(&fixture.run(&["clean", "--doc", DOC, "--external-dir", "repair"], b""));
    let capture = || {
        fixture.run(
            &[
                "clean",
                "--doc",
                DOC,
                "--external-dir",
                "repair",
                "--capture-editions",
            ],
            b"",
        )
    };
    // A correctly restored dot screen has dark pixels under the old letters.
    let screen = RgbImage::from_fn(72, 48, |x, y| {
        Rgb([if x % 3 == 0 && y % 3 == 0 { 0 } else { 240 }; 3])
    });
    screen.save(fixture.cwd.join("repair/p0001.png")).unwrap();
    success(&mask(&doc));
    assert!(!capture().status.success());
    success(&fixture.run(&["clean", "--doc", DOC, "--external-dir", "repair"], b""));
    let trial: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let cleaned = image::open(
        fixture
            .cwd
            .join("work")
            .join(trial["pages"][0]["clean"].as_str().unwrap()),
    )
    .unwrap()
    .to_rgb8();
    let crop = image::imageops::crop_imm(&cleaned, 24, 12, 24, 24).to_image();
    let receipt = json!({"source_sha256":doc["pages"][0]["sha256"],
        "mask_sha256":revayat_ir::ir::sha256_file(&png).unwrap(),
        "rgb_sha256":revayat_ir::ir::sha256_bytes(crop.as_raw()),"reviewer":"fixture"});
    doc["pages"][0]["regions"][0]["reviewed_ink"]["restoration"] = receipt;
    success(&mask(&doc));
    success(&capture());
    success(&mask(&doc));
    RgbImage::from_pixel(72, 48, Rgb([255; 3]))
        .save(fixture.cwd.join("repair/p0001.png"))
        .unwrap();
    assert!(!capture().status.success());
    source.save(fixture.cwd.join("repair/p0001.png")).unwrap();
    doc["pages"][0]["regions"][0]["reviewed_ink"]["restoration"]["rgb_sha256"] =
        json!(revayat_ir::ir::sha256_bytes(
            image::imageops::crop_imm(&source, 24, 12, 24, 24)
                .to_image()
                .as_raw()
        ));
    success(&mask(&doc));
    assert!(!capture().status.success());
    doc["pages"][0]["regions"][0]["reviewed_ink"]
        .as_object_mut()
        .unwrap()
        .remove("restoration");
    pixels.put_pixel(5, 6, image::Luma([127]));
    pixels.save(&png).unwrap();
    doc["pages"][0]["regions"][0]["reviewed_ink"]["sha256"] =
        json!(revayat_ir::ir::sha256_file(&png).unwrap());
    assert!(!mask(&doc).status.success());
}

#[test]
fn a_reviewed_gloss_can_only_touch_the_approved_gap_between_protected_strokes() {
    let fixture = Fixture::staged();
    let path = fixture.cwd.join(DOC);
    let source = RgbImage::from_fn(72, 48, |x, y| {
        Rgb([if (16..51).contains(&x) && (8..30).contains(&y) {
            0
        } else {
            245
        }; 3])
    });
    source.save(fixture.cwd.join("page.png")).unwrap();
    success(&fixture.run(&["import", "page.png", "--out", "work"], b""));
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let work = fixture.cwd.join("work");
    for name in ["reviewed-masks", "reviewed-keeps"] {
        fs::create_dir(work.join(name)).unwrap();
    }
    fs::create_dir(fixture.cwd.join("repair")).unwrap();
    RgbImage::from_pixel(72, 48, Rgb([245; 3]))
        .save(fixture.cwd.join("repair/p0001.png"))
        .unwrap();
    let ink = work.join("reviewed-masks/gloss.png");
    image::GrayImage::from_pixel(12, 12, image::Luma([255]))
        .save(&ink)
        .unwrap();
    let keep = work.join("reviewed-keeps/kana.png");
    image::GrayImage::from_fn(35, 22, |x, y| {
        image::Luma([
            if (16..31).contains(&x) && (3..17).contains(&y) && x != 20 {
                0
            } else {
                255
            },
        ])
    })
    .save(&keep)
    .unwrap();
    doc["meta"]["source_language"] = json!("en");
    doc["pages"][0]["regions"] = json!([
        {"id":"kana","kind":"sfx","source_text":"ドン","bbox":[16,8,35,22],"locked":true,"keep":true},
        {"id":"gloss","kind":"sign","bbox":[34,12,12,12],"locked":true,"source_text":"BOOM","target_text":"بوم",
         "reviewed_ink":{"text_bounds":[34,12,12,12],"bounds":[34,12,12,12],"path":"reviewed-masks/gloss.png","sha256":revayat_ir::ir::sha256_file(&ink).unwrap()}}
    ]);
    let mask = |d: &serde_json::Value| {
        fs::write(&path, serde_json::to_vec(d).unwrap()).unwrap();
        fixture.run(&["mask", "--doc", DOC], b"")
    };
    let clean = || {
        success(&fixture.run(&["clean", "--doc", DOC, "--external-dir", "repair"], b""));
        let after: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        image::open(work.join(after["pages"][0]["clean"].as_str().unwrap()))
            .unwrap()
            .to_rgb8()
    };
    success(&mask(&doc));
    assert_eq!(clean(), source);
    let review = json!({"text_bounds":[16,8,35,22],"path":"reviewed-keeps/kana.png",
      "sha256":revayat_ir::ir::sha256_file(&keep).unwrap(),"source_sha256":doc["pages"][0]["sha256"],
      "gloss_id":"gloss","ink_sha256":revayat_ir::ir::sha256_file(&ink).unwrap(),"reviewer":"fixture"});
    doc["pages"][0]["regions"][0]["reviewed_keep"] = review;
    success(&mask(&doc));
    let restored = clean();
    assert_eq!(restored.get_pixel(41, 18)[0], 245);
    for (x, y, pixel) in restored.enumerate_pixels() {
        if !(34..46).contains(&x) || !(12..24).contains(&y) || x == 36 {
            assert_eq!(pixel, source.get_pixel(x, y));
        }
    }
    let invalid = |key: &str| {
        let mut d = doc.clone();
        d["pages"][0]["regions"][0]["reviewed_keep"][key] = json!("");
        assert!(!mask(&d).status.success());
    };
    for key in [
        "reviewer",
        "sha256",
        "source_sha256",
        "ink_sha256",
        "gloss_id",
        "path",
    ] {
        invalid(key);
    }
    image::GrayImage::new(35, 22).save(&keep).unwrap();
    doc["pages"][0]["regions"][0]["reviewed_keep"]["sha256"] =
        json!(revayat_ir::ir::sha256_file(&keep).unwrap());
    assert!(!mask(&doc).status.success());
}
