use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";

fn document(fixture: &Fixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap()
}

fn write_doc(fixture: &Fixture, doc: &Value) {
    fs::write(fixture.cwd.join(DOC), serde_json::to_vec(doc).unwrap()).unwrap();
}

fn setup(target: &str, estedad: bool) -> Fixture {
    setup_alpha(target, estedad, None)
}

fn setup_alpha(target: &str, estedad: bool, alpha: Option<u16>) -> Fixture {
    let fixture = Fixture::staged();
    fs::create_dir(fixture.cwd.join("source")).unwrap();
    let source = RgbImage::from_fn(500, 400, |x, y| {
        Rgb([if (183..317).contains(&x) && (140..156).contains(&y) {
            25
        } else {
            245
        }; 3])
    });
    let path = fixture.cwd.join("source/0.png");
    if let Some(alpha) = alpha {
        image::ImageBuffer::from_fn(source.width(), source.height(), |x, y| {
            let [r, g, b] = source.get_pixel(x, y).0.map(|v| u16::from(v) * 257);
            image::Rgba([r, g, b, alpha])
        })
        .save(path)
        .unwrap();
    } else {
        source.save(path).unwrap();
    }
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
    let mut doc = document(&fixture);
    doc["meta"]["sfx_policy"] = json!("translate");
    doc["pages"][0]["regions"] = json!([{
        "id":"caption", "kind":"caption", "bbox":[50,40,400,300],
        "source_text":"That night", "target_text":target, "locked":true,
        "style":if estedad { "font-estedad, outline" } else { "outline" },
        "outline_px":12, "outline_alpha":255, "angle":0
    }]);
    write_doc(&fixture, &doc);
    for command in ["mask", "clean"] {
        success(&fixture.run(&[command, "--doc", DOC], b""));
    }
    fixture
}

fn typeset(fixture: &Fixture) {
    success(&fixture.run(&["typeset", "--doc", DOC], b""));
}

fn check(fixture: &Fixture) -> Output {
    fixture.run(&["qa", "check", "--doc", DOC, "--strict"], b"")
}

fn has_finding(report: &Value, code: &str) -> bool {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["code"] == code || finding["finding"]["code"] == code)
}

fn normal_export(fixture: &Fixture) {
    success(&fixture.run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b""));
    success(&fixture.run(
        &["qa", "package", "--doc", DOC, "--package", "delivered.cbz"],
        b"",
    ));
}

fn image(fixture: &Fixture, path: &Value) -> RgbImage {
    image::open(fixture.cwd.join("work").join(path.as_str().unwrap()))
        .unwrap()
        .into_rgb8()
}

fn replace_final(fixture: &Fixture, edited: &RgbImage) {
    let mut doc = document(fixture);
    let path = fixture.cwd.join("work/rendered/outline-negative.png");
    edited.save(&path).unwrap();
    let digest = revayat_ir::ir::sha256_file(&path).unwrap();
    let relative = format!("rendered/outline-negative-{digest}.png");
    let destination = fixture.cwd.join("work").join(&relative);
    if destination.exists() {
        fs::remove_file(&path).unwrap();
    } else {
        fs::rename(&path, destination).unwrap();
    }
    doc["pages"][0]["final"] = json!(relative);
    doc["pages"][0]["delivery"]["final"] = json!(digest);
    write_doc(fixture, &doc);
}

#[test]
fn wide_native_outlines_pass_strict_qa_and_normal_export() {
    for estedad in [false, true] {
        for target in ["آن شب", "آن شب\nصدای باران"] {
            let fixture = setup(target, estedad);
            let source = image(&fixture, &document(&fixture)["pages"][0]["image"]);
            let original_bytes = fs::read(fixture.cwd.join("source/0.png")).unwrap();
            for radius in [6, 7, 12] {
                for angle in [0, 20] {
                    let mut doc = document(&fixture);
                    doc["pages"][0]["regions"][0]["outline_px"] = json!(radius);
                    doc["pages"][0]["regions"][0]["angle"] = json!(angle);
                    write_doc(&fixture, &doc);
                    typeset(&fixture);
                    let report = check(&fixture);
                    success(&report);
                    assert_eq!(json_stdout(&report)["artwork_pixels_changed"], 0);
                    let doc = document(&fixture);
                    let page = &doc["pages"][0];
                    let region = &page["regions"][0];
                    assert_eq!(region["target_text"], target);
                    assert_eq!(region["typeset"]["status"], "fit");
                    assert_eq!(region["typeset"]["outline_px"], radius);
                    assert_eq!(
                        region["typeset"]["lines"].as_array().unwrap().len(),
                        target.lines().count()
                    );
                    let rendered = image(&fixture, &page["final"]);
                    assert!(rendered.pixels().any(|p| p.0 == [0; 3]));
                    let allowed = image::open(
                        fixture
                            .cwd
                            .join("work")
                            .join(page["authorized_mask"].as_str().unwrap()),
                    )
                    .unwrap()
                    .into_luma8();
                    assert_eq!(
                        revayat_vision::qa::compare_outside_mask(&source, &rendered, &allowed)
                            .unwrap()
                            .changed,
                        0
                    );
                    assert_eq!(
                        fs::read(fixture.cwd.join("source/0.png")).unwrap(),
                        original_bytes
                    );
                }
            }
            normal_export(&fixture);
        }
    }
}

#[test]
fn wide_outline_low_contrast_and_missing_ink_refuse_export_then_recover() {
    for angle in [0, 20] {
        let fixture = setup("آن شب", true);
        let mut doc = document(&fixture);
        doc["pages"][0]["regions"][0]["angle"] = json!(angle);
        write_doc(&fixture, &doc);
        typeset(&fixture);
        success(&check(&fixture));

        let doc = document(&fixture);
        let page = &doc["pages"][0];
        let mut pale = image(&fixture, &page["final"]);
        for pixel in pale.pixels_mut() {
            if pixel.0.iter().any(|&value| value < 240) {
                *pixel = Rgb([220; 3]);
            }
        }
        replace_final(&fixture, &pale);
        let low_contrast = check(&fixture);
        assert_eq!(low_contrast.status.code(), Some(1));
        assert!(has_finding(&json_stdout(&low_contrast), "low-contrast"));
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        assert_eq!(
            fixture
                .run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b"")
                .status
                .code(),
            Some(4)
        );
        assert!(!fixture.cwd.join("delivered.cbz").exists());
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);

        typeset(&fixture);
        success(&check(&fixture));
        let doc = document(&fixture);
        let clean = image(&fixture, &doc["pages"][0]["clean"]);
        replace_final(&fixture, &clean);
        let missing = check(&fixture);
        assert_eq!(missing.status.code(), Some(1));
        assert!(has_finding(
            &json_stdout(&missing),
            "missing-glyph-coverage"
        ));
        typeset(&fixture);
        success(&check(&fixture));
        normal_export(&fixture);
    }
}

#[test]
fn native_contrast_waivers_preserve_partial_pale_and_no_effect_rejections() {
    for outlined in [false, true] {
        for angle in [0, 20] {
            let fixture = setup("آن شب", true);
            let mut doc = document(&fixture);
            let region = &mut doc["pages"][0]["regions"][0];
            region["angle"] = json!(angle);
            if !outlined {
                region["style"] = json!("font-estedad, no-outline");
            }
            write_doc(&fixture, &doc);
            typeset(&fixture);
            success(&check(&fixture));
            let doc = document(&fixture);
            let page = &doc["pages"][0];
            assert_eq!(
                page["regions"][0]["typeset"]["outline_px"]
                    .as_u64()
                    .unwrap_or(0),
                if outlined { 12 } else { 0 }
            );
            let rendered = image(&fixture, &page["final"]);
            // For black ink, these bounds identify alpha >= 64 on the opaque
            // white outline (255) or the unchanged pale paper (245).
            let limit = if outlined { 191 } else { 183 };
            let cores: Vec<_> = rendered
                .enumerate_pixels()
                .filter(|(_, _, p)| p[0] <= limit)
                .map(|(x, y, _)| (x, y))
                .collect();
            assert!(cores.len() > 100);
            for percent in [0, 12] {
                let keep = (cores.len() * percent).div_ceil(100);
                let retained: std::collections::BTreeSet<_> =
                    cores.iter().take(keep).copied().collect();
                let mut pale = rendered.clone();
                for (x, y, pixel) in pale.enumerate_pixels_mut() {
                    if pixel.0.iter().any(|&value| value < 240) {
                        *pixel = Rgb([if retained.contains(&(x, y)) { 0 } else { 220 }; 3]);
                    }
                }
                replace_final(&fixture, &pale);
                let report = check(&fixture);
                assert_eq!(
                    report.status.code(),
                    Some(1),
                    "outlined={outlined}, angle={angle}, retained={percent}%: {report:?}"
                );
                assert!(has_finding(&json_stdout(&report), "low-contrast"));
                assert_eq!(
                    fixture
                        .run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b"")
                        .status
                        .code(),
                    Some(4)
                );
                assert!(!fixture.cwd.join("delivered.cbz").exists());
            }
            typeset(&fixture);
            success(&check(&fixture));
            normal_export(&fixture);
        }
    }
}

#[test]
fn native_outline_must_remain_distinguishable_from_its_glyphs_at_delivery() {
    for angle in [0, 20] {
        let fixture = setup("آن شب", false);
        let mut doc = document(&fixture);
        doc["pages"][0]["regions"][0]["angle"] = json!(angle);
        write_doc(&fixture, &doc);
        typeset(&fixture);
        success(&check(&fixture));
        let doc = document(&fixture);
        let page = &doc["pages"][0];
        let clean = image(&fixture, &page["clean"]);
        let original = image(&fixture, &page["final"]);
        assert!(original.pixels().any(|pixel| pixel.0 == [0; 3]));
        assert!(original.pixels().any(|pixel| pixel.0 == [255; 3]));

        // A dark silhouette has excellent contrast against the pale paper, even
        // when it removes the boundary between every glyph core and its halo.
        let mut silhouette = original.clone();
        for (pixel, paper) in silhouette.pixels_mut().zip(clean.pixels()) {
            if pixel != paper {
                *pixel = Rgb([0; 3]);
            }
        }
        let (edge_x, edge_y, _) = original
            .enumerate_pixels()
            .find(|&(x, y, pixel)| {
                pixel.0 == [255; 3] && x > 0 && original.get_pixel(x - 1, y)[0] < 245
            })
            .unwrap();
        for single_bright_edge in [false, true] {
            if single_bright_edge {
                silhouette.put_pixel(edge_x, edge_y, Rgb([255; 3]));
            }
            replace_final(&fixture, &silhouette);
            let report = check(&fixture);
            assert_eq!(
                report.status.code(),
                Some(1),
                "angle={angle}, speck={single_bright_edge}: {report:?}"
            );
            let findings = json_stdout(&report);
            assert_eq!(findings["artwork_pixels_changed"], 0);
            assert_eq!(findings["errors"], 1);
            assert!(has_finding(&findings, "low-contrast"));
            let saved = fs::read(fixture.cwd.join(DOC)).unwrap();
            assert_eq!(
                fixture
                    .run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b"")
                    .status
                    .code(),
                Some(4)
            );
            assert!(!fixture.cwd.join("delivered.cbz").exists());
            assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), saved);
        }
        typeset(&fixture);
        success(&check(&fixture));
        normal_export(&fixture);
    }
}

#[test]
fn alpha_visibility_contract() {
    for alpha in [0, 128, u16::MAX] {
        let fixture = setup_alpha("آن شب", false, Some(alpha));
        typeset(&fixture);
        let report = check(&fixture);
        let value = json_stdout(&report);
        match alpha {
            0 => assert!(has_finding(&value, "text-not-rendered"), "{value}"),
            128 => assert!(has_finding(&value, "low-contrast"), "{value}"),
            _ => success(&report),
        }
        assert_eq!(value["artwork_pixels_changed"], 0);
        let doc = document(&fixture);
        let page = &doc["pages"][0];
        let load = |key: &str| {
            image::open(fixture.cwd.join("work").join(page[key].as_str().unwrap())).unwrap()
        };
        let original = load("image").into_rgba16();
        let rendered = load("final").into_rgba16();
        let mask = load("authorized_mask").into_luma8();
        for (x, y, pixel) in original.enumerate_pixels() {
            assert_eq!(rendered.get_pixel(x, y)[3], pixel[3]);
            if mask.get_pixel(x, y)[0] == 0 {
                assert_eq!(rendered.get_pixel(x, y), pixel);
            }
        }
    }
}
