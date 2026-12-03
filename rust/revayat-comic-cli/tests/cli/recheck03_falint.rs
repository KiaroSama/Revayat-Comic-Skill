use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";
const LITERALS: &[&str] = &[
    "1e3.txt",
    "1e3-.txt",
    "1e3..txt",
    "12e3.abc",
    "1.0beta",
    "2026-12-build",
    "1.2.3-rc.1",
    "1.2.3+123",
    "1.2.3-rc.1+build.17",
    "1e3-beta",
    "123abc.ext",
    "123abc",
    "123_abc",
    "_id15",
    "https://example.test/1e3.txt?q=2e+3&n=١٥",
    "user12@example.test",
];

fn document(fixture: &Fixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap()
}

fn write_document(fixture: &Fixture, document: &Value) {
    fs::write(fixture.cwd.join(DOC), serde_json::to_vec(document).unwrap()).unwrap();
}

fn imported() -> Fixture {
    let fixture = Fixture::staged();
    RgbImage::from_fn(280, 180, |x, y| {
        Rgb([if (95..110).contains(&x) && (79..95).contains(&y) {
            20
        } else {
            245
        }; 3])
    })
    .save(fixture.cwd.join("source.png"))
    .unwrap();
    success(&fixture.run(
        &[
            "import",
            "source.png",
            "--out",
            "work",
            "--source-language",
            "en",
        ],
        b"",
    ));
    fixture
}

#[test]
fn falint_document_preserves_complete_literals_and_is_read_only_and_idempotent() {
    for (mode, numeric) in [
        (
            "persian",
            "عدد ۱۵ و ۲e+۳ و ۲e-۳ و ۲e+۳-۴e+۳ و ۰۰:۰۰ و ۳/۴ است. مقدار برابر است با ۲e۳.",
        ),
        (
            "latin",
            "عدد 15 و 2e+3 و 2e-3 و 2e+3-4e+3 و 00:00 و 3/4 است. مقدار برابر است با 2e3.",
        ),
        (
            "keep",
            "عدد 15 و 2e+3 و 2e-٣ و 2e+3-4e+3 و 00:00 و 3/4 است. مقدار برابر است با 2e3.",
        ),
    ] {
        let fixture = imported();
        let mut doc = document(&fixture);
        let mut targets = LITERALS
            .iter()
            .map(|literal| format!("این {literal} است."))
            .collect::<Vec<_>>();
        targets.push(
            "عدد 15 و 2e+3 و 2e-٣ و 2e+3-4e+3 و 00:00 و 3/4 است. مقدار برابر است با 2e3.".into(),
        );
        targets.push("این _كتاب است.".into());
        doc["pages"][0]["regions"] = Value::Array(targets.iter().enumerate().map(|(index, target)| {
            json!({"id": format!("r{index}"), "kind":"caption", "bbox":[30,30,220,120], "source_text":"Reference.", "target_text":target, "locked":true})
        }).collect());
        write_document(&fixture, &doc);
        let before = fs::read(fixture.cwd.join(DOC)).unwrap();
        let source = fs::read(fixture.cwd.join("source.png")).unwrap();
        let checked = fixture.run(&["falint", "check", "--doc", DOC, "--digits", mode], b"");
        assert_eq!(checked.status.code(), Some(1), "{mode}: {checked:?}");
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before);
        let report = json_stdout(&checked);
        for (index, literal) in LITERALS.iter().enumerate() {
            assert!(
                report["findings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|finding| finding["region"] != format!("r{index}")),
                "literal {literal} incorrectly flagged under {mode}: {report}"
            );
        }
        let fixed = fixture.run(&["falint", "fix", "--doc", DOC, "--digits", mode], b"");
        success(&fixed);
        targets[LITERALS.len()] = numeric.into();
        targets[LITERALS.len() + 1] = "این _کتاب است.".into();
        let fixed_doc = document(&fixture);
        for (region, expected) in fixed_doc["pages"][0]["regions"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&targets)
        {
            assert_eq!(region["target_text"], *expected, "{mode}: {}", region["id"]);
        }
        let repeated = fixture.run(&["falint", "fix", "--doc", DOC, "--digits", mode], b"");
        success(&repeated);
        assert_eq!(json_stdout(&repeated)["changed"], 0);
        assert_eq!(
            document(&fixture)["pages"][0]["regions"],
            fixed_doc["pages"][0]["regions"]
        );
        let before_check = fs::read(fixture.cwd.join(DOC)).unwrap();
        success(&fixture.run(&["falint", "check", "--doc", DOC, "--digits", mode], b""));
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), before_check);
        assert_eq!(fs::read(fixture.cwd.join("source.png")).unwrap(), source);
    }
}

#[test]
fn restored_canonical_literal_reaches_strict_qa_and_lossless_export() {
    let fixture = imported();
    let source = fs::read(fixture.cwd.join("source.png")).unwrap();
    let mut doc = document(&fixture);
    doc["pages"][0]["regions"] = json!([{
        "id":"file", "kind":"caption", "bbox":[30,30,220,120],
        "source_text":"Open file 1e3.txt.",
        "target_text":"فایل ۱e۳.\u{2067}txt را باز کن.\u{2069}", "locked":true
    }]);
    write_document(&fixture, &doc);
    // Recover from the trusted target, not by guessing the old identifier's spelling.
    let canonical = "فایل 1e3.txt را باز کن.";
    doc["pages"][0]["regions"][0]["target_text"] = json!(canonical);
    write_document(&fixture, &doc);
    let fixed = fixture.run(&["falint", "fix", "--doc", DOC], b"");
    success(&fixed);
    assert_eq!(json_stdout(&fixed)["changed"], 0);
    assert_eq!(
        document(&fixture)["pages"][0]["regions"][0]["target_text"],
        canonical
    );
    for stage in ["mask", "clean", "typeset"] {
        success(&fixture.run(&[stage, "--doc", DOC], b""));
    }
    success(&fixture.run(&["qa", "check", "--doc", DOC, "--strict"], b""));
    success(&fixture.run(&["export", "--doc", DOC, "--out", "delivered.pdf"], b""));
    success(&fixture.run(
        &["qa", "package", "--doc", DOC, "--package", "delivered.pdf"],
        b"",
    ));
    assert_eq!(
        document(&fixture)["pages"][0]["regions"][0]["target_text"],
        canonical
    );
    assert_eq!(fs::read(fixture.cwd.join("source.png")).unwrap(), source);
    let imported_source = document(&fixture)["pages"][0]["image"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        fs::read(fixture.cwd.join("work").join(imported_source)).unwrap(),
        source
    );
}
