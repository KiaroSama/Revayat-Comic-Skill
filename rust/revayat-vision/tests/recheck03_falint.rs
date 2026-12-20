use revayat_vision::{Result, falint};

#[test]
fn complete_digit_prefixed_literals_remain_exact_in_persian_text() -> Result<()> {
    for literal in [
        "1e3.txt",
        "1e+3.txt",
        "1e3-.txt",
        "1e3..txt",
        "2.5e3.cfg",
        "12E3.ABC",
        "12e3.abc",
        "1.0beta",
        "2026-12-build",
        "1.2.3-rc.1",
        "1.2.3+123",
        "1.2.3+build.17",
        "1.2.3-rc.1+build.17",
        "v1.2.3+123",
        "1.2.3+metadata-",
        "2e+3-4e+3.txt",
        "1e3-beta",
        "123abc.ext",
        "123abc",
        "123_abc",
        "_id15",
        "__id15",
        "_42id15",
        "_15",
        "1e3beta",
        "https://example.test/1e3.txt?q=2e+3&n=١٥",
        "user12@example.test",
    ] {
        let text = format!("این {literal} است.");
        for digits in [
            falint::Digits::Persian,
            falint::Digits::Latin,
            falint::Digits::Keep,
        ] {
            let options = falint::Options {
                digits,
                ..Default::default()
            };
            assert!(
                falint::lint_with_digits(&text, &[], None, digits)?.is_empty(),
                "exact literal must not request a corrupting fix: {literal} ({digits:?})"
            );
            let fixed = falint::fix_text(&text, options)?;
            assert_eq!(
                fixed, text,
                "literal bytes or isolation changed: {literal} ({digits:?})"
            );
            assert_eq!(falint::fix_text(&fixed, options)?, text);
        }
    }
    Ok(())
}

#[test]
fn scientific_numbers_and_numeric_prose_keep_the_selected_digit_style() -> Result<()> {
    let source = "عدد 15 و 2e+3 و 2e-٣ و 2.5e3 و 2.5E-٣ و 2e−٣ و 2026-12-03 و 00:00 و 3/4 و 1-8 و 12.5 است. مقدار برابر است با 2e3.";
    for (digits, expected) in [
        (
            falint::Digits::Persian,
            "عدد ۱۵ و ۲e+۳ و ۲e-۳ و ۲.۵e۳ و ۲.۵E-۳ و ۲e−۳ و ۲۰۲۶-۱۲-۰۳ و ۰۰:۰۰ و ۳/۴ و ۱-۸ و ۱۲.۵ است. مقدار برابر است با ۲e۳.",
        ),
        (
            falint::Digits::Latin,
            "عدد 15 و 2e+3 و 2e-3 و 2.5e3 و 2.5E-3 و 2e−3 و 2026-12-03 و 00:00 و 3/4 و 1-8 و 12.5 است. مقدار برابر است با 2e3.",
        ),
        (falint::Digits::Keep, source),
    ] {
        let options = falint::Options {
            digits,
            ..Default::default()
        };
        let fixed = falint::fix_text(source, options)?;
        assert_eq!(fixed, expected, "numeric control: {digits:?}");
        assert!(falint::lint_with_digits(&fixed, &[], None, digits)?.is_empty());
        assert_eq!(falint::fix_text(&fixed, options)?, expected);
    }
    let arabic = "برای _كتاب و _42كتاب و 123كتاب 15 مورد داری؟ _id15 __id15 _42id15 _15";
    assert_eq!(
        falint::fix_text(arabic, Default::default())?,
        "برای _کتاب و _۴۲کتاب و ۱۲۳کتاب ۱۵ مورد داری؟ _id15 __id15 _42id15 _15"
    );
    Ok(())
}

#[test]
fn compact_scientific_ranges_keep_both_numeric_endpoints() -> Result<()> {
    let source = "مقدار 2e3-4e3 و 2e+3-4e+3 و 2.5e3-4.1e+٣ و 2e3-4 است.";
    for (digits, expected) in [
        (
            falint::Digits::Persian,
            "مقدار ۲e۳-۴e۳ و ۲e+۳-۴e+۳ و ۲.۵e۳-۴.۱e+۳ و ۲e۳-۴ است.",
        ),
        (
            falint::Digits::Latin,
            "مقدار 2e3-4e3 و 2e+3-4e+3 و 2.5e3-4.1e+3 و 2e3-4 است.",
        ),
        (falint::Digits::Keep, source),
    ] {
        let options = falint::Options {
            digits,
            ..Default::default()
        };
        let fixed = falint::fix_text(source, options)?;
        assert_eq!(fixed, expected, "{digits:?}");
        assert_eq!(falint::fix_text(&fixed, options)?, expected);
    }
    Ok(())
}

#[test]
fn script_lint_contract() -> Result<()> {
    let script_codes = |text, reviewed: &[&str]| -> Result<Vec<String>> {
        Ok(falint::lint_acknowledged(text, reviewed, None)?
            .into_iter()
            .map(|issue| issue.code)
            .filter(|code| matches!(code.as_str(), "untranslated" | "source-script-left"))
            .collect())
    };
    assert_eq!(script_codes("Привет", &[])?, ["untranslated"]);
    for text in ["𠀀", "ｶﾅ"] {
        assert_eq!(
            script_codes(text, &[])?,
            ["source-script-left", "untranslated"]
        );
    }
    assert!(script_codes("سلام・دنیا", &[])?.is_empty());
    assert!(script_codes("NASA", &["untranslated"])?.is_empty());
    assert!(script_codes("https://example.test/Manga", &[])?.is_empty());
    Ok(())
}
