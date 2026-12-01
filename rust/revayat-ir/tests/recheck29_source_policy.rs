use revayat_ir::ir::{self, ForeignScriptGuard};

#[test]
fn punctuation_does_not_supply_kana_evidence_for_english_source_protection() {
    for source in [
        "香港・北京",
        "香港゠北京",
        "香港゛北京",
        "香港゜北京",
        "香港\u{3099}北京",
        "香港\u{309a}北京",
        "香港ﾞ北京",
        "香港ﾟ北京",
    ] {
        assert_eq!(
            ir::foreign_script_guard(Some("en-US"), source),
            ForeignScriptGuard::ReviewAmbiguousCjk,
            "punctuation and isolated voicing marks must not decide whether Han-only lettering is Japanese: {source}"
        );
    }
    for source in [
        "・", "゠", "゛", "゜", "ﾞ", "ﾟ", "\u{3099}", "\u{309a}", "123・",
    ] {
        assert_eq!(
            ir::foreign_script_guard(Some("en-US"), source),
            ForeignScriptGuard::Translatable,
            "punctuation and isolated voicing marks are not Japanese source evidence: {source}"
        );
    }
    for source in [
        "ゴ・ゴ",
        "゠ゴゴ",
        "ゴー",
        "ー",
        "ゝ",
        "ヽ",
        "か\u{3099}",
        "ｺﾞｺﾞｺﾞ",
        "ｺﾞ",
        "ﾊﾟ",
        "人々ゴゴ",
        "𠮷ゴゴ",
    ] {
        assert_eq!(
            ir::foreign_script_guard(Some("en-US"), source),
            ForeignScriptGuard::ProtectedJapanese,
            "actual kana and its marks must retain artwork protection: {source}"
        );
        assert_eq!(
            ir::foreign_script_guard(Some("ja"), source),
            ForeignScriptGuard::Translatable,
            "Japanese-source lettering still needs translation: {source}"
        );
    }
}
