use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";

fn setup(language: &str, regions: Value) -> Fixture {
    let fixture = Fixture::staged();
    fs::create_dir(fixture.cwd.join("source")).unwrap();
    RgbImage::from_fn(280, 180, |x, y| {
        Rgb([if (95..177).contains(&x) && (79..100).contains(&y) {
            20
        } else {
            245
        }; 3])
    })
    .save(fixture.cwd.join("source/0.png"))
    .unwrap();
    success(&fixture.run(
        &[
            "import",
            "source",
            "--out",
            "work",
            "--source-language",
            language,
        ],
        b"",
    ));
    let mut doc = document(&fixture);
    doc["meta"]["sfx_policy"] = json!("translate");
    doc["pages"][0]["regions"] = regions;
    write_doc(&fixture, &doc);
    render(&fixture);
    fixture
}

fn document(fixture: &Fixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap()
}

fn write_doc(fixture: &Fixture, doc: &Value) {
    fs::write(fixture.cwd.join(DOC), serde_json::to_vec(doc).unwrap()).unwrap();
}

fn render(fixture: &Fixture) {
    for command in ["mask", "clean", "typeset"] {
        success(&fixture.run(&[command, "--doc", DOC], b""));
    }
}

fn check(fixture: &Fixture, strict: bool) -> Output {
    let mut args = vec!["qa", "check", "--doc", DOC];
    if strict {
        args.push("--strict");
    }
    fixture.run(&args, b"")
}

fn export(fixture: &Fixture) -> Output {
    fixture.run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b"")
}

fn finding(report: &Value, id: &str) -> bool {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["code"] == "dropped-source-text" && f["region"] == id)
}

#[test]
fn dropped_source_letters_require_resolution_in_every_source_script() {
    for (language, source) in [
        ("en-US", "爆発"),
        ("en-US", "ゴゴ Ω"),
        ("es", "Sí"),
        ("es", "Si\u{0301}"),
        ("ja", "止まれ"),
        ("zh", "停"),
        ("ru", "СТОП"),
        ("ar", "توقف"),
        ("en", "I"),
        ("en", "STOP"),
    ] {
        let fixture = setup(
            language,
            json!([{"id":"source", "kind":"caption", "bbox":[30,30,220,120], "source_text":source, "state":"dropped"}]),
        );
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let strict = check(&fixture, true);
        assert_eq!(strict.status.code(), Some(1), "{language}: {strict:?}");
        assert!(finding(&json_stdout(&strict), "source"), "{language}");
        let warning = check(&fixture, false);
        success(&warning);
        assert_eq!(json_stdout(&warning)["warnings"], 1, "{language}");
        let blocked = export(&fixture);
        assert_eq!(blocked.status.code(), Some(4), "{language}: {blocked:?}");
        assert!(!fixture.cwd.join("delivered.cbz").exists());
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);

        let mut doc = document(&fixture);
        doc["pages"][0]["regions"][0]["drop_reason"] = json!(
            "Reviewer confirmed this detection is part of a deliberately excluded scan credit"
        );
        write_doc(&fixture, &doc);
        success(&check(&fixture, true));
        success(&export(&fixture));
        assert!(fixture.cwd.join("delivered.cbz").is_file());
    }
}

#[test]
fn dropped_numeric_punctuation_and_protected_artwork_remain_exempt() {
    for (language, source) in [("en", "123"), ("ja", "...?!"), ("en-US", "ゴゴゴ")] {
        let fixture = setup(
            language,
            json!([{"id":"source", "kind":"caption", "bbox":[30,30,220,120], "source_text":source, "dropped":true}]),
        );
        let report = check(&fixture, true);
        success(&report);
        assert!(!finding(&json_stdout(&report), "source"));
        success(&export(&fixture));
    }
}

#[test]
fn partial_phrase_matches_cannot_waive_dropped_source_text() {
    for source in ["DO NOT OPEN", "OPEN WINDOW", "OPEN OPEN", "2 OPEN"] {
        let fixture = setup(
            "en",
            json!([
                {"id":"active", "kind":"caption", "bbox":[30,30,220,120], "source_text":"OPEN", "target_text":"باز کن", "locked":true, "angle":0},
                {"id":"dropped", "kind":"caption", "bbox":[30,30,220,120], "source_text":source, "dropped":true}
            ]),
        );
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let report = check(&fixture, true);
        assert_eq!(report.status.code(), Some(1), "{source}: {report:?}");
        assert!(finding(&json_stdout(&report), "dropped"));
        assert_eq!(export(&fixture).status.code(), Some(4));
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);

        // Restore the complete source and translation; the real duplicate is then covered.
        let mut doc = document(&fixture);
        doc["pages"][0]["regions"][0]["source_text"] = json!(source);
        doc["pages"][0]["regions"][0]["target_text"] = match source {
            "DO NOT OPEN" => json!("باز نکن"),
            "OPEN WINDOW" => json!("پنجره را باز کن"),
            "2 OPEN" => json!("دو تا را باز کن"),
            _ => json!("باز کن، باز کن"),
        };
        write_doc(&fixture, &doc);
        render(&fixture);
        success(&check(&fixture, true));
        success(&export(&fixture));
    }
}

#[test]
fn duplicate_matching_preserves_accents_and_stored_transcription() {
    let decomposed = "Si\u{0301}";
    let fixture = setup(
        "es",
        json!([
            {"id":"active", "kind":"caption", "bbox":[30,30,220,120], "source_text":"Si", "target_text":"بله", "locked":true, "angle":0},
            {"id":"dropped", "kind":"caption", "bbox":[50,50,100,80], "source_text":decomposed, "state":"dropped"}
        ]),
    );
    let refused = check(&fixture, true);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(finding(&json_stdout(&refused), "dropped"));

    let mut doc = document(&fixture);
    doc["pages"][0]["regions"][0]["source_text"] = json!("Sí");
    write_doc(&fixture, &doc);
    render(&fixture);
    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    success(&check(&fixture, true));
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
    assert_eq!(
        document(&fixture)["pages"][0]["regions"][1]["source_text"],
        decomposed
    );
}

#[test]
fn explicit_duplicate_target_does_not_fall_back_to_another_region() {
    let fixture = setup(
        "en",
        json!([
            {"id":"active", "kind":"caption", "bbox":[30,30,220,120], "source_text":"Please open the door", "target_text":"لطفا در را باز کن", "locked":true, "angle":0},
            {"id":"kept", "kind":"caption", "bbox":[50,50,30,20], "source_text":"OPEN", "state":"kept"},
            {"id":"dropped", "kind":"caption", "bbox":[50,50,30,20], "source_text":"OPEN", "state":"dropped", "duplicate_of":"active"}
        ]),
    );
    success(&check(&fixture, true));

    let mut doc = document(&fixture);
    doc["pages"][0]["regions"][2]["drop_reason"] =
        json!("Reviewer confirmed a duplicate detection");
    for id in ["nonexistent", "kept", "dropped", ""] {
        doc["pages"][0]["regions"][2]["duplicate_of"] = json!(id);
        write_doc(&fixture, &doc);
        let refused = check(&fixture, true);
        assert_eq!(refused.status.code(), Some(1), "{id}: {refused:?}");
        assert!(finding(&json_stdout(&refused), "dropped"), "{id}");
    }
}

#[test]
fn duplicate_coverage_requires_complete_geometry_and_complete_word_sequence() {
    let fixture = setup(
        "en",
        json!([
            {"id":"active", "kind":"caption", "bbox":[30,30,160,120], "source_text":"Please OPEN the door", "target_text":"لطفا در را باز کن", "locked":true, "angle":0},
            {"id":"contained", "kind":"caption", "bbox":[50,50,100,80], "source_text":" open, THE door! ", "state":"dropped"},
            {"id":"partial", "kind":"caption", "bbox":[110,30,160,120], "source_text":"Please OPEN the door", "state":"dropped", "duplicate_of":"active"},
            {"id":"reordered", "kind":"caption", "bbox":[30,30,160,120], "source_text":"door the OPEN Please", "state":"dropped", "duplicate_of":"active"}
        ]),
    );
    let report = check(&fixture, true);
    assert_eq!(report.status.code(), Some(1), "{report:?}");
    let body = json_stdout(&report);
    assert!(!finding(&body, "contained"));
    assert!(finding(&body, "partial"));
    assert!(finding(&body, "reordered"));
    assert_eq!(export(&fixture).status.code(), Some(4));

    let mut doc = document(&fixture);
    for i in [2, 3] {
        let region = &mut doc["pages"][0]["regions"][i];
        region.as_object_mut().unwrap().remove("duplicate_of");
        region["drop_reason"] =
            json!("Reviewer checked the original and confirmed a duplicate detector box");
    }
    write_doc(&fixture, &doc);
    success(&check(&fixture, true));
    success(&export(&fixture));
}

#[test]
fn japanese_marks_and_supplementary_han_keep_english_edition_protection() {
    let fixture = setup(
        "en",
        json!([
            {"id":"iter", "kind":"sfx", "bbox":[30,30,80,40], "source_text":"人々ゴゴ", "state":"dropped"},
            {"id":"supp", "kind":"sfx", "bbox":[30,80,80,40], "source_text":"𠮷ゴゴ", "state":"dropped"}
        ]),
    );
    success(&check(&fixture, true));
}
