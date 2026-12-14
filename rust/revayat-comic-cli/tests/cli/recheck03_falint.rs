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

#[test]
fn document_and_voice_keep_the_same_literal_bytes_while_normalizing_surrounding_prose() {
    const LABELS: &str = "001.jpg و 1.0beta و 1.2.3+123 و v1.2.3+build.17 و 1e+3.txt و 1+2.txt و scan۱۲.png و scan١٢.png و scanكي۱۲.png و _scanكي۱۲.png و scanكي.png و ۱۲.txt و ١٢.txt و N۱۲ و user۱2@example.test و «https://example.test/search?q=O'Reilly&n=12»";
    const URL: &str = "https://example.test/O'Reilly?q=12";
    const CODE: &str = "`print(\"كي\",  12)` و ``echo `n`  12``";
    const FENCE: &str = "  ```py\r\nprint(\"كي\",  12)\r\n  ```  ";
    for (mode, normalized) in [
        ("persian", "۲e+۳-۴e+۳ و ۲e-۳ و ۱۲ و ۰۷:۳۰"),
        ("latin", "2e+3-4e+3 و 2e-3 و 12 و 07:30"),
        ("keep", "2e+3-4e+3 و 2e-٣ و 12 و 07:30"),
    ] {
        let fixture = imported();
        let source = fs::read(fixture.cwd.join("source.png")).unwrap();
        let prose_label = if mode == "persian" {
            "_۴۲کتاب"
        } else {
            "_42کتاب"
        };
        let examples = [
            (
                format!("این نام‌ها را کپی کن: {LABELS}."),
                format!("این نام‌ها را کپی کن: {LABELS}."),
            ),
            (
                format!("روی {URL} بزن و بعد _42كتاب را باز کن."),
                format!("روی {URL} بزن و بعد {prose_label} را باز کن."),
            ),
            (
                format!(
                    "این دستورها را عیناً بنویس: {CODE}، سپس 2e+3-4e+3 و 2e-٣ و 12 و 07:30 را بنویس."
                ),
                format!("این دستورها را عیناً بنویس: {CODE}، سپس {normalized} را بنویس."),
            ),
            (
                format!("{FENCE}\r\nدر ادامه برای نمونه 2e+3-4e+3 و 2e-٣ و 12 و 07:30 مورد داریم."),
                format!("{FENCE}\r\nدر ادامه برای نمونه {normalized} مورد داریم."),
            ),
            (
                "```x``` متن 2e+3-4e+3 و 2e-٣ و 12 و 07:30\nدر ادامه 2e+3-4e+3 و 2e-٣ و 12 و 07:30"
                    .into(),
                format!("```x``` متن {normalized}\nدر ادامه {normalized}"),
            ),
            (
                "  ~~~\nprintln!(\"كي  12\");  ".into(),
                "  ~~~\nprintln!(\"كي  12\");  ".into(),
            ),
        ];
        let mut doc = document(&fixture);
        doc["pages"][0]["regions"] = examples.iter().enumerate().map(|(i, (before, _))| {
            json!({"id": format!("lit{i}"), "kind":"caption", "bbox":[30,30,220,120], "source_text":"Reference.", "target_text":before, "locked":true})
        }).collect();
        write_document(&fixture, &doc);
        let original = fs::read(fixture.cwd.join(DOC)).unwrap();
        let check = fixture.run(&["falint", "check", "--doc", DOC, "--digits", mode], b"");
        assert!(matches!(check.status.code(), Some(0 | 1)), "{check:?}");
        assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), original);
        success(&fixture.run(&["falint", "fix", "--doc", DOC, "--digits", mode], b""));
        let after = document(&fixture);
        for (i, (before, expected)) in examples.iter().enumerate() {
            assert_eq!(
                after["pages"][0]["regions"][i]["target_text"],
                expected.replace("\r\n", "\n"),
                "falint {mode} input {before:?}"
            );
            let path = fixture.cwd.join("voice.txt");
            fs::write(&path, before).unwrap();
            let check = fixture.run(
                &["voice", "lint", "--check", "--digits", mode, "voice.txt"],
                b"",
            );
            assert!(matches!(check.status.code(), Some(0 | 1)), "{check:?}");
            assert_eq!(fs::read_to_string(&path).unwrap(), *before);
            success(&fixture.run(
                &["voice", "lint", "--fix", "--digits", mode, "voice.txt"],
                b"",
            ));
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                *expected,
                "voice {mode} input {before:?}"
            );
            let repeated = fixture.run(
                &["voice", "lint", "--fix", "--digits", mode, "voice.txt"],
                b"",
            );
            success(&repeated);
            assert_eq!(json_stdout(&repeated)["changes"], json!([]));
            let fixed = fs::read(&path).unwrap();
            success(&fixture.run(
                &["voice", "lint", "--check", "--digits", mode, "voice.txt"],
                b"",
            ));
            assert_eq!(fs::read(&path).unwrap(), fixed);
        }
        let mostly_latin = fixture.cwd.join("mostly-latin.txt");
        fs::write(&mostly_latin, "Use scanكي.png و ساعت 12.\r\n").unwrap();
        success(&fixture.run(
            &[
                "voice",
                "lint",
                "--fix",
                "--digits",
                mode,
                "mostly-latin.txt",
            ],
            b"",
        ));
        assert_eq!(
            fs::read_to_string(&mostly_latin).unwrap(),
            "\u{2067}Use scanكي.png و ساعت 12.\u{2069}\r\n"
        );
        let repeated = fixture.run(&["falint", "fix", "--doc", DOC, "--digits", mode], b"");
        success(&repeated);
        assert_eq!(json_stdout(&repeated)["changed"], 0);
        success(&fixture.run(&["falint", "check", "--doc", DOC, "--digits", mode], b""));
        assert_eq!(fs::read(fixture.cwd.join("source.png")).unwrap(), source);
    }
}

#[test]
fn public_text_editors_preserve_unicode_paths_and_complete_scientific_quantities() {
    let fixture = imported();
    let filenames = r"كتاب12.png و كتاب12(1).png و جلد۲/صفحه١٢.png و C:\جلد١\章12.png و 001.jpg و scanكي۱۲.png و scan١٢.tar.gz و 3e+3.txt";
    let input =
        format!("این فایل‌ها را بخوان: {filenames}. سپس عدد 2e+3-4e+3 و 2e-٣ و 12 را ثبت کن.");
    let persian = input.replace("2e+3-4e+3 و 2e-٣ و 12", "۲e+۳-۴e+۳ و ۲e-۳ و ۱۲");
    let latin = input.replace("2e-٣", "2e-3");

    let normalized = fixture.run(&["normalize-persian"], input.as_bytes());
    success(&normalized);
    assert_eq!(normalized.stdout, persian.as_bytes());
    for (input, expected) in [
        ("عدد 2e+3,4e+5 عدد", "عدد ۲e+۳،۴e+۵ عدد"),
        ("عدد 2e+3،4e+5 عدد", "عدد ۲e+۳،۴e+۵ عدد"),
        ("عدد 2,5e3", "عدد ۲,۵e۳"),
        ("عددـ 2e+3", "عدد ۲e+۳"),
        ("2e+3 ـعدد", "۲e+۳ عدد"),
        ("عددـ `2e+3`", "عدد `2e+3`"),
        ("عدد 2e+3?", "عدد ۲e+۳؟"),
        ("عدد -2e+3.", "عدد -۲e+۳."),
        ("عدد −.5E+3.", "عدد −.۵E+۳."),
        ("عدد -2,5e+3-4,5e-1.", "عدد -۲,۵e+۳-۴,۵e-۱."),
        ("عدد 2e+3.txt.", "عدد 2e+3.txt."),
        ("Use 2e+3 here. سپس برو.", "Use 2e+3 here. سپس برو."),
    ] {
        let normalized = fixture.run(&["normalize-persian"], input.as_bytes());
        success(&normalized);
        assert_eq!(normalized.stdout, expected.as_bytes());
        let second = fixture.run(&["normalize-persian"], &normalized.stdout);
        success(&second);
        assert_eq!(second.stdout, normalized.stdout);
    }
    let repeated = fixture.run(&["normalize-persian"], &normalized.stdout);
    success(&repeated);
    assert_eq!(repeated.stdout, normalized.stdout);

    for (mode, expected) in [("persian", &persian), ("latin", &latin), ("keep", &input)] {
        let mut doc = document(&fixture);
        doc["pages"][0]["regions"] = json!([{
            "id": "file", "kind": "caption", "bbox": [30, 30, 220, 120],
            "source_text": "Reference.", "target_text": input, "locked": true
        }]);
        write_document(&fixture, &doc);
        success(&fixture.run(&["falint", "fix", "--doc", DOC, "--digits", mode], b""));
        assert_eq!(
            document(&fixture)["pages"][0]["regions"][0]["target_text"],
            expected.as_str()
        );
        let voice = fixture.cwd.join("voice.txt");
        fs::write(&voice, &input).unwrap();
        success(&fixture.run(
            &["voice", "lint", "--fix", "--digits", mode, "voice.txt"],
            b"",
        ));
        assert_eq!(fs::read_to_string(voice).unwrap(), *expected);
    }
}

#[test]
fn keeping_arabic_indic_digits_requires_review_of_the_exact_worksheet_text() {
    let fixture = imported();
    let mut doc = document(&fixture);
    let page = doc["pages"][0]["id"].as_str().unwrap().to_owned();
    let approved = "عدد ١٥";
    doc["pages"][0]["regions"] = json!([{
        "id":format!("{page}r001"), "kind":"caption", "bbox":[30,30,220,120],
        "source_text":"Number 15", "target_text":approved, "locked":true
    }]);
    write_document(&fixture, &doc);
    success(&fixture.run(&["falint", "fix", "--doc", DOC, "--digits", "keep"], b""));
    for stage in ["mask", "crops", "clean", "typeset"] {
        success(&fixture.run(&[stage, "--doc", DOC], b""));
    }
    let check = || fixture.run(&["qa", "check", "--doc", DOC, "--strict"], b"");
    let requires_review = || {
        let result = check();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&result.stdout).contains("arabic-forms"));
    };
    requires_review();
    let built = fixture.run(&["worksheet", "build", "--doc", DOC, "--force"], b"");
    success(&built);
    let draft = PathBuf::from(json_stdout(&built)["built"][0].as_str().unwrap());
    let text = fs::read_to_string(&draft).unwrap();
    assert!(text.contains(approved));
    fs::write(
        draft.with_file_name(format!("{page}.done.txt")),
        format!("{text}reviewed: arabic-forms\n"),
    )
    .unwrap();
    success(&fixture.run(&["worksheet", "merge", "--doc", DOC], b""));
    success(&check());
    success(&fixture.run(&["export", "--doc", DOC, "--out", "approved.cbz"], b""));
    let mut doc = document(&fixture);
    assert_eq!(doc["pages"][0]["regions"][0]["target_text"], approved);
    doc["pages"][0]["regions"][0]["target_text"] = json!("عدد ١٦");
    write_document(&fixture, &doc);
    success(&fixture.run(&["typeset", "--doc", DOC], b""));
    requires_review();
}
