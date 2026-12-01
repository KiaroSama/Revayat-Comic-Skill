use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";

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

fn setup(language: &str, source: &str) -> Fixture {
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
    doc["pages"][0]["regions"] = json!([
        {"id":"label", "kind":"caption", "bbox":[30,30,220,120], "source_text":source, "state":"dropped", "angle":0}
    ]);
    write_doc(&fixture, &doc);
    render(&fixture);
    fixture
}

fn check(fixture: &Fixture) -> Output {
    fixture.run(&["qa", "check", "--doc", DOC, "--strict"], b"")
}

fn export(fixture: &Fixture) -> Output {
    fixture.run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b"")
}

#[test]
fn dropped_han_with_kana_block_punctuation_requires_review() {
    for source in [
        "香港・北京",
        "香港゠北京",
        "香港゛北京",
        "香港ﾞ北京",
        "香港ﾟ北京",
    ] {
        let fixture = setup("en-US", source);
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let report = check(&fixture);
        assert_eq!(report.status.code(), Some(1), "{source}: {report:?}");
        assert!(
            json_stdout(&report)["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|finding| finding["code"] == "dropped-source-text"),
            "{source}: {report:?}"
        );
        assert_eq!(export(&fixture).status.code(), Some(4));
        assert!(!fixture.cwd.join("delivered.cbz").exists());
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);

        let mut doc = document(&fixture);
        doc["pages"][0]["regions"][0]["drop_reason"] =
            json!("Reviewer confirmed a false OCR detection on the synthetic geometric artwork");
        write_doc(&fixture, &doc);
        success(&check(&fixture));
        success(&export(&fixture));
        assert_eq!(
            document(&fixture)["pages"][0]["regions"][0]["source_text"],
            source
        );
    }

    for source in ["ゴ・ゴ", "ｺﾞｺﾞｺﾞ", "ﾊﾟ", "123・"] {
        let fixture = setup("en-US", source);
        success(&check(&fixture));
        success(&export(&fixture));
    }
}

#[test]
fn ambiguous_han_label_can_be_explicitly_translated_without_changing_its_source() {
    let source = "香港・北京";
    let fixture = setup("en-US", source);
    let built = fixture.run(&["worksheet", "build", "--doc", DOC], b"");
    success(&built);
    let draft = PathBuf::from(json_stdout(&built)["built"][0].as_str().unwrap());
    let text = fs::read_to_string(&draft).unwrap();
    assert!(text.contains("drop: yes\n"));
    let filled = text
        .replace("fa:\n", "fa: هنگ کنگ و پکن\n")
        .replace("drop: yes\n", "drop: no\n");
    fs::write(draft.with_file_name("p0001.done.txt"), filled).unwrap();
    success(&fixture.run(&["worksheet", "merge", "--doc", DOC], b""));
    render(&fixture);
    let before = fs::read(fixture.cwd.join(DOC)).unwrap();
    let report = check(&fixture);
    success(&report);
    assert_eq!(json_stdout(&report)["artwork_pixels_changed"], 0);
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
    success(&export(&fixture));
    let doc = document(&fixture);
    assert_eq!(doc["meta"]["source_language"], "en-US");
    assert_eq!(doc["pages"][0]["regions"][0]["source_text"], source);
    assert_eq!(
        doc["pages"][0]["regions"][0]["target_text"],
        "هنگ کنگ و پکن"
    );
    assert_eq!(doc["pages"][0]["regions"][0]["typeset"]["status"], "fit");
    assert!(fixture.cwd.join("delivered.cbz").is_file());
}
