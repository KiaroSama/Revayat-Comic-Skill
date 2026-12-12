use super::*;

#[test]
fn mixed_sentences() {
    let text = "Dr. Asano گفت: `x. y?` https://ex.org/a.b. Oslo رسید.";
    let fixed =
        "\u{2067}Dr. Asano گفت: `x. y?` https://ex.org/a.b.\u{2069} \u{2067}Oslo رسید.\u{2069}";
    assert_eq!(ensure_rli_pdi(text.into()).as_deref(), Ok(fixed));
    assert_eq!(ensure_rli_pdi(fixed.into()).as_deref(), Ok(fixed));
    assert_eq!(
        starts_with_latin_in_persian("\x1c『A رسید』".into()),
        Ok(true)
    );
    assert_eq!(starts_with_latin_in_persian("É جا".into()), Ok(false));
}

#[test]
fn isolates_preserve_embedded_direction_and_reattach_strays() {
    assert_eq!(
        ensure_rli_pdi("Tokyo گفت \u{2066}OK.\u{2069} همین الان.".into()).as_deref(),
        Ok("\u{2067}Tokyo گفت \u{2066}OK.\u{2069} همین الان.\u{2069}")
    );
    assert_eq!(
        ensure_rli_pdi("Tokyo\u{2067}رسید.".into()).as_deref(),
        Ok("\u{2067}Tokyo رسید.\u{2069}")
    );
    assert_eq!(
        ensure_rli_pdi("\u{2067}\u{2067}Tokyo رسید.\u{2069}\u{2069}".into()).as_deref(),
        Ok("\u{2067}Tokyo رسید.\u{2069}")
    );
}

#[test]
fn fences_close_only_on_the_same_marker_and_enough_of_it() {
    for marker in ['`', '~'] {
        let short = format!(
            "{marker}{marker}{marker}{marker}\nTokyo رسید.\n{marker}{marker}{marker}\nKyoto رسید."
        );
        assert_eq!(ensure_rli_pdi(short.clone()), Ok(short.clone()));
        assert_eq!(ensure_rlm_rli_pdi(short.clone()), Ok(short));
        let block =
            format!("{marker}{marker}{marker}\nTokyo رسید.\n{marker}{marker}{marker}{marker}\n");
        let input = block.clone() + "Kyoto رسید.";
        assert_eq!(
            ensure_rli_pdi(input.clone()),
            Ok(block.clone() + "\u{2067}Kyoto رسید.\u{2069}")
        );
        assert_eq!(
            ensure_rlm_rli_pdi(input),
            Ok(block + "\u{200f}\u{2067}Kyoto رسید.\u{2069}")
        );
    }
}

#[test]
fn normalization_protects_code_addresses_and_versions() {
    let input = "كتاب ها را ببین؛ مي رود. كي\u{2029}عدد ١٢? v1.2، `كي 12?` https://ex.org/ي12";
    let fixed = "کتاب‌ها را ببین؛ می‌رود. کی\nعدد ۱۲؟ v1.2، `كي 12?` https://ex.org/ي12";
    assert_eq!(normalize_persian_text(input.into()).as_deref(), Ok(fixed));
    assert_eq!(normalize_persian_text(fixed.into()).as_deref(), Ok(fixed));
}

fn wrap(words: &[i64], space: i64, bands: &[i64]) -> Result<Vec<Vec<usize>>, String> {
    balanced_wrap_lines(
        words.iter().copied().map(BigInt::from).collect(),
        space.into(),
        bands.iter().copied().map(BigInt::from).collect(),
    )
}

#[test]
fn fits_each_band_and_breaks_cost_ties_early() {
    assert_eq!(
        wrap(&[4, 4, 4], 1, &[10, 5]),
        Ok(vec![vec![0, 2], vec![2, 3]])
    );
    assert_eq!(
        wrap(&[4, 4, 4], 1, &[10, 10]),
        Ok(vec![vec![0, 1], vec![1, 3]])
    );
    assert_eq!(wrap(&[4, 4, 4], 1, &[3, 20]), Ok(vec![]));
    assert_eq!(wrap(&[], 0, &[0]), Ok(vec![]));
}

#[test]
fn rejects_invalid_widths_before_searching() {
    assert_eq!(
        wrap(&[0], 0, &[4]).as_deref(),
        Err(&"ValueError: word widths must be positive".into())
    );
    assert_eq!(
        wrap(&[1], -1, &[4]).as_deref(),
        Err(&"ValueError: space width must be non-negative".into())
    );
    assert_eq!(
        wrap(&[1], 0, &[-1]).as_deref(),
        Err(&"ValueError: band widths must be non-negative".into())
    );
    assert_eq!(
        wrap(&[], 0, &[]).as_deref(),
        Err(&"ValueError: band widths must not be empty".into())
    );
}

#[test]
fn arbitrary_precision_widths_keep_the_same_slices() {
    let big = BigInt::from(1) << 100;
    assert_eq!(
        balanced_wrap_lines(vec![big, 1.into()], 1.into(), vec![BigInt::from(1) << 101]),
        Ok(vec![vec![0, 2]]),
    );
}

#[test]
fn an_exponent_does_not_protect_a_preceding_list_of_plain_numbers() {
    // The last comma can be a decimal separator. No earlier pair has an exponent.
    let input = format!("عدد {}2e+3 5-7e3 1e3-2", "1,".repeat(32_000));
    let tokens: Vec<_> = NORMAL_PROTECTED
        .as_ref()
        .unwrap()
        .captures_iter(&input)
        .filter_map(|capture| {
            capture
                .unwrap()
                .name("scientific")
                .map(|span| span.as_str())
        })
        .collect();
    assert_eq!(tokens, ["1,2e+3", "5-7e3", "1e3-2"]);
}
