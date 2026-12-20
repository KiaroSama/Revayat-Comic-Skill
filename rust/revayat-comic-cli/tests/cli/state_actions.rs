use super::*;
use image::{Luma, Rgb, RgbImage};
use revayat_ir::{RegionRecord, RegionState, ir, regions};

const DOC: &str = "work/comic.json";

fn read_document(fixture: &Fixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap()
}

fn write_document(fixture: &Fixture, document: &Value) {
    fs::write(
        fixture.cwd.join(DOC),
        serde_json::to_vec_pretty(document).unwrap(),
    )
    .unwrap();
}

fn import_page(fixture: &Fixture, page: &RgbImage, regions: &[RegionRecord]) {
    fs::create_dir(fixture.cwd.join("source")).unwrap();
    page.save(fixture.cwd.join("source/page.png")).unwrap();
    success(&fixture.run(&["import", "source", "--out", "work"], b""));
    let mut document = read_document(fixture);
    document["pages"][0]["regions"] = json!(regions);
    write_document(fixture, &document);
}

fn region(id: &str, bbox: [f64; 4], kind: &str) -> RegionRecord {
    ir::new_region(id, bbox, kind, "horizontal", "manual", 1.0).unwrap()
}

fn free_page() -> RgbImage {
    let mut page = RgbImage::from_pixel(120, 100, Rgb([245; 3]));
    for y in 35..42 {
        for x in 40..46 {
            page.put_pixel(x, y, Rgb([20; 3]));
        }
    }
    page
}

#[test]
fn locked_state_only_watermark_uses_the_approved_solid_external_repair() {
    let fixture = Fixture::staged();
    let original = free_page();
    let mut watermark = region("p0001r001", [35., 30., 20., 20.], "watermark");
    watermark.state = Some(RegionState::Erased);
    watermark.locked = true;
    import_page(&fixture, &original, &[watermark]);
    let masked = fixture.run(&["mask", "--doc", DOC], b"");
    success(&masked);
    assert_eq!(json_stdout(&masked)["masks"], 1);
    let document = read_document(&fixture);
    let record = &document["pages"][0]["regions"][0];
    assert_eq!(record["mask_bounds"], json!([35, 30, 20, 20]));
    let mask = image::open(
        fixture
            .cwd
            .join("work")
            .join(record["mask"].as_str().unwrap()),
    )
    .unwrap()
    .into_luma8();
    assert_eq!(mask.dimensions(), (20, 20));
    assert!(mask.iter().all(|&p| p == 255));

    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let refused = fixture.run(&["clean", "--doc", DOC], b"");
    assert!(!refused.status.success(), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("approved external repair"));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
    fs::create_dir(fixture.cwd.join("external")).unwrap();
    let page_id = document["pages"][0]["id"].as_str().unwrap();
    let repair = fixture.cwd.join(format!("external/{page_id}.png"));
    let mut paper_only = original.clone();
    paper_only.put_pixel(45, 45, Rgb([235; 3]));
    for candidate in [&original, &paper_only] {
        candidate.save(&repair).unwrap();
        let rejected = fixture.run(
            &[
                "clean",
                "--doc",
                DOC,
                "--capture-editions",
                "--external-dir",
                "external",
            ],
            b"",
        );
        assert!(!rejected.status.success(), "{rejected:?}");
        assert!(String::from_utf8_lossy(&rejected.stderr).contains("No removable on-art ink"));
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
    }
    RgbImage::from_pixel(120, 100, Rgb([245; 3]))
        .save(repair)
        .unwrap();
    success(&fixture.run(
        &[
            "clean",
            "--doc",
            DOC,
            "--capture-editions",
            "--external-dir",
            "external",
        ],
        b"",
    ));
    let document = read_document(&fixture);
    assert_eq!(document["pages"][0]["regions"][0]["fill"], "external");
    let cleaned = image::open(
        fixture
            .cwd
            .join("work")
            .join(document["pages"][0]["clean"].as_str().unwrap()),
    )
    .unwrap()
    .into_rgb8();
    assert_eq!(cleaned.get_pixel(42, 38), &Rgb([245; 3]));
    for (x, y, pixel) in original.enumerate_pixels() {
        if !(35..55).contains(&x) || !(30..50).contains(&y) {
            assert_eq!(cleaned.get_pixel(x, y), pixel);
        }
    }
    success(&fixture.run(&["qa", "check", "--strict", "--doc", DOC], b""));
    success(&fixture.run(&["export", "--doc", DOC, "--out", "erased.cbz"], b""));
}

#[test]
fn unlocked_state_only_watermark_is_refused_without_committing_the_document() {
    let fixture = Fixture::staged();
    let mut watermark = region("p0001r001", [35., 30., 20., 20.], "watermark");
    watermark.state = Some(RegionState::Erased);
    import_page(&fixture, &free_page(), &[watermark]);
    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let refused = fixture.run(&["mask", "--doc", DOC], b"");
    assert!(!refused.status.success(), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("locked erase decision"));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
}

#[test]
fn capture_rejects_erasure_when_kept_art_blocks_its_entire_mask() {
    let fixture = Fixture::staged();
    let bounds = [35., 30., 20., 20.];
    let mut watermark = region("p0001r001", bounds, "watermark");
    watermark.state = Some(RegionState::Erased);
    watermark.locked = true;
    let mut kept = region("p0001r002", bounds, "caption");
    kept.keep = true;
    import_page(&fixture, &free_page(), &[watermark, kept]);
    success(&fixture.run(&["mask", "--doc", DOC], b""));

    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let refused = fixture.run(&["clean", "--doc", DOC, "--capture-editions"], b"");
    assert!(!refused.status.success(), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("No removable on-art ink"));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
}

#[test]
fn flat_balloon_capture_rejects_a_protected_glyph_even_when_paper_changes() {
    let fixture = Fixture::staged();
    let original = RgbImage::from_fn(200, 180, |x, y| {
        let radius =
            ((f64::from(x) - 100.0) / 60.0).powi(2) + ((f64::from(y) - 80.0) / 40.0).powi(2);
        let ink = (93..99).contains(&x) && (75..82).contains(&y);
        Rgb([if (x, y) == (110, 82) {
            249
        } else if radius < 0.9 && !ink {
            245
        } else if radius <= 1.0 {
            12
        } else {
            40
        }; 3])
    });
    let mut erased = region("p0001r001", [80., 68., 40., 25.], "speech");
    erased.erase = true;
    erased.locked = true;
    let mut kept = region("p0001r002", [92., 74., 8., 9.], "speech");
    kept.keep = true;
    import_page(&fixture, &original, &[erased, kept]);
    success(&fixture.run(&["mask", "--doc", DOC], b""));

    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let refused = fixture.run(
        &[
            "clean",
            "--doc",
            DOC,
            "--bubbles-only",
            "--capture-editions",
        ],
        b"",
    );
    assert!(!refused.status.success(), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("No removable balloon ink"));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);

    success(&fixture.run(&["clean", "--doc", DOC, "--bubbles-only"], b""));
    let document = read_document(&fixture);
    let page = &document["pages"][0];
    assert_eq!(page["regions"][0]["fill"], "flat");
    let cleaned = image::open(
        fixture
            .cwd
            .join("work")
            .join(page["clean"].as_str().unwrap()),
    )
    .unwrap()
    .into_rgb8();
    assert_eq!(cleaned.get_pixel(96, 78), original.get_pixel(96, 78));
    assert_ne!(cleaned.get_pixel(110, 82), original.get_pixel(110, 82));
}

#[test]
fn on_art_capture_requires_both_glyphs_removed_and_preserves_a_dark_outline() {
    let original = RgbImage::from_fn(120, 100, |x, y| {
        let glyph = ((40..46).contains(&x) || (53..59).contains(&x)) && (37..43).contains(&y);
        Rgb([if glyph || y == 32 { 20 } else { 245 }; 3])
    });
    for overlap in [false, true] {
        let fixture = Fixture::staged();
        let mut erased = region("p0001r001", [35., 30., 30., 22.], "title");
        erased.erase = true;
        erased.locked = true;
        let mut kept = region(
            "p0001r002",
            [if overlap { 39. } else { 84. }, 36., 8., 8.],
            "title",
        );
        kept.keep = true;
        import_page(&fixture, &original, &[erased, kept]);
        success(&fixture.run(&["mask", "--doc", DOC], b""));
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let captured = fixture.run(&["clean", "--doc", DOC, "--capture-editions"], b"");
        if overlap {
            assert!(!captured.status.success(), "{captured:?}");
            assert!(String::from_utf8_lossy(&captured.stderr).contains("No removable on-art ink"));
            assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
            success(&fixture.run(&["clean", "--doc", DOC], b""));
        } else {
            success(&captured);
        }
        let document = read_document(&fixture);
        let page = &document["pages"][0];
        assert!(matches!(
            page["regions"][0]["fill"].as_str(),
            Some("flat" | "inpaint")
        ));
        let root = fixture.cwd.join("work");
        let cleaned = image::open(root.join(page["clean"].as_str().unwrap()))
            .unwrap()
            .into_rgb8();
        let mask = image::open(root.join(page["clean_mask"].as_str().unwrap()))
            .unwrap()
            .into_luma8();
        assert_eq!(
            cleaned.get_pixel(42, 40),
            &Rgb([if overlap { 20 } else { 245 }; 3])
        );
        assert_eq!(cleaned.get_pixel(55, 40), &Rgb([245; 3]));
        for (x, y, pixel) in original.enumerate_pixels() {
            if y == 32 || mask.get_pixel(x, y)[0] == 0 {
                assert_eq!(cleaned.get_pixel(x, y), pixel, "{x}, {y}");
            }
        }
    }
}

#[test]
fn overlapping_on_art_regions_use_the_original_and_completed_page() {
    let fixture = Fixture::staged();
    let mut first = region("p0001r001", [35., 30., 20., 20.], "title");
    first.source_text = "A".into();
    first.state = Some(RegionState::Erased);
    first.locked = true;
    let mut second = first.clone();
    second.id = "p0001r002".into();
    import_page(&fixture, &free_page(), &[first, second]);
    success(&fixture.run(&["mask", "--doc", DOC], b""));
    success(&fixture.run(&["clean", "--doc", DOC, "--capture-editions"], b""));

    let document = read_document(&fixture);
    let page = &document["pages"][0];
    let cleaned = image::open(
        fixture
            .cwd
            .join("work")
            .join(page["clean"].as_str().unwrap()),
    )
    .unwrap()
    .into_rgb8();
    assert_eq!(cleaned.get_pixel(42, 40), &Rgb([245; 3]));
    assert!(page["cleanup_editions"]["all-lettering"].is_object());
}

#[test]
fn padded_on_art_repair_preserves_verified_balloon_pixels() {
    for capture in [false, true] {
        ordinary_overlap_contract(capture);
    }
}

fn ordinary_overlap_contract(capture: bool) {
    let fixture = Fixture::staged();
    let balloon_ink = |x, y| (101..104).contains(&x) && (75..82).contains(&y);
    let on_art_ink = |x, y| (116..123).contains(&x) && (75..82).contains(&y);
    let original = RgbImage::from_fn(200, 180, |x, y| {
        let radius =
            ((f64::from(x) - 100.0) / 60.0).powi(2) + ((f64::from(y) - 80.0) / 40.0).powi(2);
        Rgb(
            [if radius < 0.9 && !balloon_ink(x, y) && !on_art_ink(x, y) {
                245
            } else if radius <= 1.0 {
                12
            } else {
                40
            }; 3],
        )
    });
    let mut speech = region("p0001r001", [91., 70., 14., 20.], "speech");
    speech.source_text = "A".into();
    speech.state = Some(RegionState::Erased);
    speech.locked = true;
    let mut title = region("p0001r002", [105., 63., 30., 30.], "title");
    title.source_text = "B".into();
    title.state = Some(RegionState::Erased);
    title.locked = true;
    import_page(&fixture, &original, &[speech, title]);
    success(&fixture.run(&["mask", "--doc", DOC, "--free-lettering", "solid"], b""));
    let mask_bounds = &read_document(&fixture)["pages"][0]["regions"][1]["mask_bounds"];
    assert_eq!(mask_bounds, &json!([101, 59, 38, 38]));

    fs::create_dir(fixture.cwd.join("external")).unwrap();
    let repair = RgbImage::from_fn(200, 180, |x, y| {
        if on_art_ink(x, y) {
            Rgb([245; 3])
        } else {
            *original.get_pixel(x, y)
        }
    });
    repair.save(fixture.cwd.join("external/p0001.png")).unwrap();
    let mut args = vec!["clean", "--doc", DOC, "--external-dir", "external"];
    if capture {
        args.push("--capture-editions");
    }
    success(&fixture.run(&args, b""));
    let document = read_document(&fixture);
    if !capture {
        let path = document["pages"][0]["clean"].as_str().unwrap();
        let all = image::open(fixture.cwd.join("work").join(path))
            .unwrap()
            .into_rgb8();
        assert_eq!(all.get_pixel(103, 78), &Rgb([245; 3]));
        assert_eq!(all.get_pixel(119, 78), &Rgb([245; 3]));
        return;
    }
    let snapshots = &document["pages"][0]["cleanup_editions"];
    let open = |edition: &str| {
        image::open(
            fixture
                .cwd
                .join("work")
                .join(snapshots[edition]["image"].as_str().unwrap()),
        )
        .unwrap()
        .into_rgb8()
    };
    let balloons = open("balloons");
    let all = open("all-lettering");
    assert_eq!(balloons.get_pixel(103, 78), &Rgb([245; 3]));
    assert_eq!(all.get_pixel(103, 78), balloons.get_pixel(103, 78));
    assert_eq!(balloons.get_pixel(119, 78), original.get_pixel(119, 78));
    assert_eq!(all.get_pixel(119, 78), &Rgb([245; 3]));
}

#[test]
fn completed_balloon_erasure_records_fill_and_reaches_strict_export() {
    for state_only in [false, true] {
        for bubbles_only in [false, true] {
            let fixture = Fixture::staged();
            let original = RgbImage::from_fn(200, 180, |x, y| {
                let radius = ((f64::from(x) - 100.0) / 60.0).powi(2)
                    + ((f64::from(y) - 80.0) / 40.0).powi(2);
                let ink = (93..99).contains(&x) && (75..82).contains(&y);
                Rgb([if radius < 0.9 && !ink {
                    245
                } else if radius <= 1.0 {
                    12
                } else {
                    40
                }; 3])
            });
            let mut kept = region("p0001r001", [10., 10., 20., 10.], "caption");
            kept.keep = true;
            let mut erased = region("p0001r002", [80., 68., 40., 25.], "speech");
            erased.locked = true;
            if state_only {
                erased.state = Some(RegionState::Erased);
            } else {
                erased.erase = true;
            }
            import_page(&fixture, &original, &[kept, erased]);
            success(&fixture.run(&["mask", "--doc", DOC], b""));
            let args = if bubbles_only {
                vec![
                    "clean",
                    "--doc",
                    DOC,
                    "--bubbles-only",
                    "--capture-editions",
                ]
            } else {
                vec!["clean", "--doc", DOC, "--capture-editions"]
            };
            success(&fixture.run(&args, b""));
            let document = read_document(&fixture);
            let records = &document["pages"][0]["regions"];
            assert_eq!(records[0]["fill"], "none");
            assert_eq!(records[1]["fill"], "flat");
            let erased: RegionRecord = serde_json::from_value(records[1].clone()).unwrap();
            assert_eq!(
                regions::region_state(&erased, "keep").unwrap(),
                RegionState::Erased
            );
            let root = fixture.cwd.join("work");
            let cleaned = image::open(root.join(document["pages"][0]["clean"].as_str().unwrap()))
                .unwrap()
                .into_rgb8();
            let mask = image::open(root.join(document["pages"][0]["clean_mask"].as_str().unwrap()))
                .unwrap()
                .into_luma8();
            assert_eq!(cleaned.get_pixel(96, 78), &Rgb([245; 3]));
            assert_eq!(mask.get_pixel(96, 78), &Luma([255]));
            for (x, y, pixel) in original.enumerate_pixels() {
                if mask.get_pixel(x, y)[0] == 0 {
                    assert_eq!(cleaned.get_pixel(x, y), pixel);
                }
            }
            success(&fixture.run(&["qa", "check", "--strict", "--doc", DOC], b""));
            success(&fixture.run(&["export", "--doc", DOC, "--out", "erased.cbz"], b""));
        }
    }
}

#[test]
fn dropped_state_cannot_supply_an_on_art_neighbor_clip() {
    let original = RgbImage::from_fn(200, 200, |x, y| {
        let paper = (40..80).contains(&x) && y >= 20;
        let ink = (48..53).contains(&x) && (45..50).contains(&y);
        Rgb([if paper && !ink { 245 } else { 30 }; 3])
    });
    let mut dropped_mask = None;
    for mode in ["live", "flag", "state"] {
        let fixture = Fixture::staged();
        let mut speech = region("p0001r001", [45., 40., 30., 20.], "speech");
        speech.erase = true;
        let mut neighbor = region("p0001r002", [45., 70., 30., 10.], "title");
        neighbor.dropped = mode == "flag";
        neighbor.state = (mode == "state").then_some(RegionState::Dropped);
        import_page(&fixture, &original, &[speech, neighbor]);
        success(&fixture.run(&["mask", "--doc", DOC], b""));
        let document = read_document(&fixture);
        let records = &document["pages"][0]["regions"];
        if mode == "live" {
            assert!(records[0].get("balloon").is_some());
        } else {
            assert!(records[0].get("balloon").is_none(), "{mode}: {records}");
            assert!(records[1]["mask"].is_null());
            let mask = image::open(
                fixture
                    .cwd
                    .join("work")
                    .join(document["pages"][0]["mask"].as_str().unwrap()),
            )
            .unwrap()
            .into_luma8();
            if let Some(expected) = &dropped_mask {
                assert_eq!(&mask, expected);
            } else {
                dropped_mask = Some(mask);
            }
        }
    }
}

#[test]
fn kept_dropped_and_conflicting_actions_do_not_authorize_erase_masks() {
    for mode in [
        "keep",
        "kept",
        "drop",
        "dropped",
        "erase+keep",
        "erase+drop",
    ] {
        let fixture = Fixture::staged();
        let mut record = region("p0001r001", [35., 30., 20., 20.], "title");
        record.keep = matches!(mode, "keep" | "erase+keep");
        record.dropped = matches!(mode, "drop" | "erase+drop");
        record.state = match mode {
            "kept" => Some(RegionState::Kept),
            "dropped" => Some(RegionState::Dropped),
            "erase+keep" | "erase+drop" => Some(RegionState::Erased),
            _ => None,
        };
        if mode.starts_with("erase+") {
            assert!(regions::region_state(&record, "keep").is_err());
        }
        import_page(&fixture, &free_page(), &[record]);
        let masked = fixture.run(&["mask", "--doc", DOC], b"");
        success(&masked);
        assert_eq!(json_stdout(&masked)["masks"], 0, "{mode}");
        let document = read_document(&fixture);
        assert!(document["pages"][0]["regions"][0]["mask"].is_null());
        let mask = image::open(
            fixture
                .cwd
                .join("work")
                .join(document["pages"][0]["mask"].as_str().unwrap()),
        )
        .unwrap()
        .into_luma8();
        assert!(mask.iter().all(|&p| p == 0), "{mode}");
    }
}

#[test]
fn watermark_approval_contract() {
    let fixture = Fixture::staged();
    let original = free_page();
    let mut mark = region("p0001r001", [35., 30., 20., 20.], "watermark");
    mark.state = Some(RegionState::Erased);
    mark.locked = true;
    let mut kept = region("p0001r002", [43., 37., 3., 5.], "caption");
    kept.keep = true;
    import_page(&fixture, &original, &[mark, kept]);
    success(&fixture.run(&["mask", "--doc", DOC], b""));
    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let refused = fixture.run(&["clean", "--doc", DOC], b"");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("approved external repair"));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
}

#[test]
fn stale_balloon_contract() {
    let fixture = Fixture::staged();
    let original = RgbImage::from_fn(200, 180, |x, y| {
        let radius =
            ((f64::from(x) - 100.0) / 60.0).powi(2) + ((f64::from(y) - 80.0) / 40.0).powi(2);
        let ink = (93..99).contains(&x) && (75..82).contains(&y);
        Rgb([if radius < 0.9 && !ink {
            245
        } else if radius <= 1.0 {
            12
        } else {
            40
        }; 3])
    });
    let mut speech = region("p0001r001", [80., 68., 40., 25.], "speech");
    speech.source_text = "Old".into();
    speech.erase = true;
    speech.locked = true;
    import_page(&fixture, &original, &[speech]);
    success(&fixture.run(&["mask", "--doc", DOC], b""));
    let mut work = read_document(&fixture);
    let region = &mut work["pages"][0]["regions"][0];
    assert!(region["balloon"].is_object());
    region["bbox"] = json!([93, 73, 24, 15]);
    region["polarity"] = json!("dark");
    write_document(&fixture, &work);
    for args in [
        vec!["clean", "--doc", DOC],
        vec!["clean", "--doc", DOC, "--capture-editions"],
        vec!["clean", "--doc", DOC, "--bubbles-only"],
    ] {
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let report = fixture.run(&args, b"");
        assert!(!report.status.success(), "{report:?}");
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
    }
}
