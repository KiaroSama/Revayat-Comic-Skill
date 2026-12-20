//! Persian mechanics and the bundled terminology banks.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::sync::{LazyLock, OnceLock};
use textcore_rs::port::{CODE, FENCE, LATIN_FILENAME, SEMVER_BUILD, URL};
pub use textcore_rs::typography::Digits;
use textcore_rs::typography::{EMAIL, prose_digits};

use fancy_regex::{Captures, Regex};
use serde::Serialize;

const PL: &str = "ء-يٮ-ەۺ-ۼۿ";
const PLD: &str = "ء-يٮ-ەۺ-ۼۿ\u{064b}-\u{0652}\u{0670}";
const AR: &str = "ء-يٮ-ەۺ-ۼۿ۰-۹٠-٩\u{200c}";
static PROTECT: LazyLock<Result<Regex, fancy_regex::Error>> = LazyLock::new(|| {
    Regex::new(&format!(
        r"{FENCE}|{CODE}|(?m:^(?: {{4,}}|\t)\S[^\r\n]*(?=\r?$))|{URL}|{EMAIL}|{SEMVER_BUILD}|(?P<filename>{LATIN_FILENAME})|\bv\d+(?:\.\d+)+\b|\b\d+\.\d+\.\d+\b|\x00"
    ))
});
const IDIOMS: &str =
    include_str!("../../../skills/revayat-comic/references/voice/persian/scripts/data/idioms.tsv");
const GLOSSARY: &str = include_str!(
    "../../../skills/revayat-comic/references/voice/persian/scripts/data/glossary.tsv"
);

type Pattern = LazyLock<Result<Regex, fancy_regex::Error>>;
type Rules = Vec<(&'static str, Regex, &'static str)>;

static KASHIDA: Pattern = LazyLock::new(|| Regex::new(r"(?m)(?:(?<=\s)|^)ـ+(?=\s|$)"));
static LIST_MARKER: Pattern = LazyLock::new(|| Regex::new(r"^\s*\d+[.)]\s"));
static PERCENT: Pattern = LazyLock::new(|| Regex::new(r"(?<=[۰-۹])%"));
static QUOTES: Pattern = LazyLock::new(|| Regex::new(r#""([^"\n]*)"|“([^“”\n]*)”"#));
static BEFORE_PUNCT: Pattern = LazyLock::new(|| Regex::new(r"(?<=\S)[ \t]+([.!:،؛؟»])"));
static AFTER_BANG: Pattern = LazyLock::new(|| Regex::new(r"!(?=[^\s»)\]\x00،؛؟!.…])"));
static PUNCTUATION: LazyLock<Result<Rules, fancy_regex::Error>> = LazyLock::new(|| {
    compile_rules([
        ("comma_to_persian", r"(?!(?<=[0-9۰-۹]),(?=[0-9۰-۹])),", "،"),
        ("semicolon_to_persian", ";", "؛"),
        ("question_mark_to_persian", r"\?", "؟"),
    ])
});
static DOCUMENT_RULES: LazyLock<Result<Rules, fancy_regex::Error>> = LazyLock::new(|| {
    let ellipsis = format!(r"(?<=[{PL}‌])\.[.]{{2,}}");
    let mi = format!(r"(?<![{PL}‌])(نمی|می)[ \t]+(?=[{PL}])");
    let plural = format!(
        r"(?<=[{PLD}])[ \t]+(هایشان|هایتان|هایمان|هایی|هایم|هایت|هایش|های|ها)(?![{PL}]| و هوی)"
    );
    let superlative = format!(r"(?<=[{PLD}])[ \t]+(ترین)(?![{PL}])");
    let before = format!(r"(?<=[{AR}])[ \t]+([،؛؟»])");
    compile_rules([
        ("ellipsis", ellipsis.as_str(), "…"),
        ("zwnj_mi_prefix", mi.as_str(), "$1‌"),
        ("zwnj_plural_ha", plural.as_str(), "‌$1"),
        ("zwnj_superlative", superlative.as_str(), "‌$1"),
        ("space_before_punct", before.as_str(), "$1"),
        ("space_after_openquote", r"(«)[ \t]+", "$1"),
        (
            "space_after_punct",
            r"([،؛؟])(?=[^\s»)\]\x00،؛؟!.…])",
            "$1 ",
        ),
    ])
});
static HEH_ENCLITIC: Pattern = LazyLock::new(|| {
    Regex::new(&format!(
        r"([{PL}]*ه)[ \t]+(اند|ایم|اید|ام|ات|اش|ای)(?![{PL}])"
    ))
});
static COLLAPSED_SPACES: Pattern = LazyLock::new(|| Regex::new(r"(?<=\S)[ \t]{2,}(?=\S)"));
static TRAILING_SPACE: Pattern = LazyLock::new(|| Regex::new(r"[ \t]+(\r?\n|$)"));
static COMPARATIVE_TAR: Pattern =
    LazyLock::new(|| Regex::new(&format!(r"(?<=[{PLD}])[ \t]+تر(?![{PL}])")));
static GLUED_MI: Pattern = LazyLock::new(|| Regex::new(&format!(r"(?<![{PL}‌])ن?می[{PL}]+")));
static EM_DASH: Pattern = LazyLock::new(|| Regex::new("\u{2014}"));
static STYLE_PATTERNS: LazyLock<Result<Vec<Regex>, fancy_regex::Error>> = LazyLock::new(|| {
    STYLE_FLAGS
        .iter()
        .map(|(pattern, _)| Regex::new(pattern))
        .collect()
});

fn compile_rules<'a>(
    rules: impl IntoIterator<Item = (&'static str, &'a str, &'static str)>,
) -> Result<Rules, fancy_regex::Error> {
    #[cfg(test)]
    PATTERN_BUILDS.with(|count| count.set(count.get() + 1));
    rules
        .into_iter()
        .map(|(rule, pattern, replacement)| Ok((rule, Regex::new(pattern)?, replacement)))
        .collect()
}

#[derive(Debug, Serialize)]
pub struct LineChange {
    pub line: usize,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Serialize)]
pub struct Suggestion {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub hint: &'static str,
    pub context: String,
    #[serde(skip)]
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct LintReport {
    #[serde(skip)]
    pub fixed: String,
    pub stats: BTreeMap<&'static str, usize>,
    pub changes: Vec<LineChange>,
    #[serde(skip)]
    pub changed_lines: usize,
    pub suggestions: Vec<Suggestion>,
}

impl LintReport {
    pub fn check_status(&self) -> i32 {
        i32::from(!self.stats.is_empty() || !self.suggestions.is_empty())
    }
}

type Stats = BTreeMap<&'static str, usize>;

fn count(stats: &mut Stats, rule: &'static str, n: usize) {
    if n != 0 {
        *stats.entry(rule).or_default() += n;
    }
}

fn alter(
    text: &mut String,
    stats: &mut Stats,
    rule: &'static str,
    pattern: &Regex,
    mut change: impl FnMut(&Captures<'_, str>, &str) -> Option<String>,
) -> Result<(), fancy_regex::Error> {
    let mut result = String::new();
    let mut last = 0;
    for m in pattern.captures_iter(text.as_str()) {
        let m = m?;
        if let Some((whole, new)) = m.get(0).zip(change(&m, text)) {
            result.push_str(&text[last..whole.start()]);
            result.push_str(&new);
            last = whole.end();
            count(stats, rule, 1);
        }
    }
    if last != 0 {
        result.push_str(&text[last..]);
        *text = result;
    }
    Ok(())
}

fn mask(text: &str) -> Result<(String, Vec<&str>, String), fancy_regex::Error> {
    let mut spans = Vec::new();
    let mut masked = String::with_capacity(text.len());
    let mut language_context = String::with_capacity(text.len());
    let mut last = 0;
    for captures in PROTECT.as_ref().map_err(Clone::clone)?.captures_iter(text) {
        let captures = captures?;
        let hit = captures.get(0).expect("capture zero is the whole match");
        masked.push_str(&text[last..hit.start()]);
        language_context.push_str(&text[last..hit.start()]);
        // Protect the filename during editing while keeping its language signal.
        if captures.name("filename").is_some() {
            language_context.push_str(hit.as_str());
        }
        spans.push(hit.as_str());
        masked.push('\0');
        last = hit.end();
    }
    masked.push_str(&text[last..]);
    language_context.push_str(&text[last..]);
    Ok((masked, spans, language_context))
}

fn fa_letter(ch: char) -> bool {
    matches!(ch, 'ء'..='ي' | 'ٮ'..='ە' | 'ۺ'..='ۼ' | 'ۿ')
}

fn persian_majority(text: &str) -> bool {
    text.chars()
        .filter(|&ch| ch != 'ـ' && fa_letter(ch))
        .count()
        > text.bytes().filter(u8::is_ascii_alphabetic).count()
}

fn punctuation_in_persian(text: &str, start: usize, end: usize) -> bool {
    let barrier = |ch| {
        !matches!(
            ch,
            '\0' | '.' | '!' | '?' | '؟' | ';' | '؛' | ',' | '،' | ':'
        )
    };
    text[..start]
        .chars()
        .rev()
        .take_while(|&ch| barrier(ch))
        .find(|ch| ch.is_alphabetic())
        .or_else(|| {
            text[end..]
                .chars()
                .take_while(|&ch| barrier(ch))
                .find(|ch| ch.is_alphabetic())
        })
        .is_some_and(fa_letter)
}

fn edit_line_digits(
    text: &str,
    digits: Digits,
    localize_ascii: bool,
    stats: &mut Stats,
) -> Result<String, fancy_regex::Error> {
    let fixed = prose_digits(text, digits, localize_ascii)
        .map_err(fancy_regex::CompileError::UnexpectedGeneralError)?;
    let changed = text
        .chars()
        .zip(fixed.chars())
        .filter(|(before, after)| before != after)
        .count();
    count(
        stats,
        if digits == Digits::Latin {
            "digits_to_latin"
        } else {
            "digits_to_persian"
        },
        changed,
    );
    Ok(fixed.into_owned())
}

fn normalize(text: &str, digits: Digits) -> Result<(String, Stats), fancy_regex::Error> {
    let (mut masked, spans, language_context) = mask(text)?;
    let mut stats = Stats::new();
    for (from, to) in [('ي', 'ی'), ('ى', 'ی'), ('ك', 'ک'), ('ة', 'ه')] {
        count(
            &mut stats,
            "arabic_to_persian_letters",
            masked.matches(from).count(),
        );
        masked = masked.replace(from, &to.to_string());
    }
    alter(
        &mut masked,
        &mut stats,
        "kashida_dash_to_en_dash",
        KASHIDA.as_ref().map_err(Clone::clone)?,
        |_, _| Some("\u{2013}".into()),
    )?;
    count(&mut stats, "kashida_removed", masked.matches('ـ').count());
    masked = masked.replace('ـ', "");
    let doc_fa = persian_majority(&language_context);
    let list_marker = LIST_MARKER.as_ref().map_err(Clone::clone)?;
    let punctuation = PUNCTUATION.as_ref().map_err(Clone::clone)?;
    let lines = masked
        .split('\n')
        .zip(language_context.split('\n'))
        .map(|(original, context)| {
            let fa_line = persian_majority(context);
            let localize_ascii =
                fa_line || (doc_fa && !context.bytes().any(|b| b.is_ascii_alphabetic()));
            let start = list_marker.find(original)?.map_or(0, |marker| marker.end());
            let mut line = edit_line_digits(&original[..start], digits, false, &mut stats)?;
            line.push_str(&edit_line_digits(
                &original[start..],
                digits,
                localize_ascii,
                &mut stats,
            )?);
            alter(
                &mut line,
                &mut stats,
                "percent_to_persian",
                PERCENT.as_ref().map_err(Clone::clone)?,
                |_, _| Some("٪".into()),
            )?;
            for &(rule, ref pattern, substitute) in punctuation {
                alter(&mut line, &mut stats, rule, pattern, |m, text| {
                    let hit = m.get(0)?;
                    punctuation_in_persian(text, hit.start(), hit.end()).then(|| substitute.into())
                })?;
            }
            alter(
                &mut line,
                &mut stats,
                "quotes_to_guillemets",
                QUOTES.as_ref().map_err(Clone::clone)?,
                |m, _| {
                    let inner = m.get(1).or_else(|| m.get(2))?.as_str();
                    let mut letters = inner.chars().filter(|ch| ch.is_alphabetic()).peekable();
                    (letters.peek().is_some() && letters.all(fa_letter))
                        .then(|| format!("«{inner}»"))
                },
            )?;
            if fa_line {
                alter(
                    &mut line,
                    &mut stats,
                    "space_before_punct",
                    BEFORE_PUNCT.as_ref().map_err(Clone::clone)?,
                    |m, text| {
                        let hit = m.get(0)?;
                        punctuation_in_persian(text, hit.start(), hit.end()).then(|| m[1].into())
                    },
                )?;
                alter(
                    &mut line,
                    &mut stats,
                    "space_after_punct",
                    AFTER_BANG.as_ref().map_err(Clone::clone)?,
                    |m, text| {
                        let hit = m.get(0)?;
                        punctuation_in_persian(text, hit.start(), hit.end()).then(|| "! ".into())
                    },
                )?;
            }
            Ok(line)
        })
        .collect::<Result<Vec<_>, fancy_regex::Error>>()?;
    masked = lines.join("\n");
    for &(rule, ref pattern, replacement) in DOCUMENT_RULES.as_ref().map_err(Clone::clone)? {
        alter(&mut masked, &mut stats, rule, pattern, |m, _| {
            let mut out = String::new();
            m.expand(replacement, &mut out);
            Some(out)
        })?;
    }
    alter(
        &mut masked,
        &mut stats,
        "zwnj_heh_enclitic",
        HEH_ENCLITIC.as_ref().map_err(Clone::clone)?,
        |m, _| {
            let word = &m[1];
            (word != "ه"
                && ![
                    "که",
                    "چه",
                    "نه",
                    "به",
                    "سه",
                    "بله",
                    "آنچه",
                    "چنانچه",
                    "اگرچه",
                    "گرچه",
                ]
                .contains(&word))
            .then(|| format!("{word}‌{}", &m[2]))
        },
    )?;
    alter(
        &mut masked,
        &mut stats,
        "collapsed_spaces",
        COLLAPSED_SPACES.as_ref().map_err(Clone::clone)?,
        |_, _| Some(" ".into()),
    )?;
    alter(
        &mut masked,
        &mut stats,
        "trailing_space",
        TRAILING_SPACE.as_ref().map_err(Clone::clone)?,
        |m, _| Some(m[1].into()),
    )?;
    let mut pieces = masked.split('\0');
    let mut restored = pieces.next().unwrap_or_default().to_owned();
    for (span, next) in spans.into_iter().zip(pieces) {
        restored.push_str(span);
        restored.push_str(next);
    }
    let fixed = textcore_rs::port::ensure_rli_pdi(restored.clone())
        .map_err(fancy_regex::CompileError::UnexpectedGeneralError)?;
    count(
        &mut stats,
        "missing-rli-pdi",
        fixed
            .matches('\u{2067}')
            .count()
            .saturating_sub(restored.matches('\u{2067}').count())
            .max(usize::from(fixed != restored)),
    );
    Ok((fixed, stats))
}

const STYLE_FLAGS: &[(&str, &str)] = &[
    (r"می‌باشد|می‌باشند|میباشد", "«می‌باشد» -> «است / هستند»"),
    (r"می‌گردد|می‌گردند", "Use an active verb or «می‌شود»."),
    (
        r"مورد\s+\S+\s+قرار\s+(?:می‌گیرد|گرفت|گرفته|داد|می‌دهد)",
        "Use a plain verb, such as «استفاده می‌شود».",
    ),
    (r"\bدارای\b", "«دارای X است» -> «X دارد»"),
    (
        r"\bتوسط\b",
        "Use an active sentence when the actor is known.",
    ),
    (
        r"\bبه عنوان\b|\bبه‌عنوان\b",
        "«به عنوان» often copies English 'as'; try dropping it.",
    ),
    (
        r"\bبه منظور\b|\bبه‌منظور\b|\bدر راستای\b|\bدر جهت\b",
        "Use «برای» where it fits.",
    ),
    (
        r"لازم به ذکر است|شایان ذکر است|قابل ذکر است|قابل توجه است که",
        "Drop the announcement and state the point.",
    ),
    (
        r"نه تنها .{0,60}? بلکه",
        "Try a plain sentence instead of «نه تنها … بلکه».",
    ),
    (
        r"\bدر نهایت\b|\bدر پایان\b|\bبه طور کلی\b|\bدر مجموع\b",
        "Check whether the summary connector adds anything.",
    ),
    (
        r"\bاین امر\b|\bاین موضوع\b|\bاین مسئله\b",
        "Name the subject directly.",
    ),
    (
        r"\bایفا می‌کند\b|\bنقش (?:مهم|کلیدی|حیاتی)",
        "Say what the subject does.",
    ),
    (
        r"\bیک\s+\S+ی?\s+است\b",
        "«یک X است» -> «Xی است» or «X است» where appropriate.",
    ),
];

const MI_WORDS: &str = "میز میزان میزبان میان میانه میانگین میانبر میدان میوه میهن میهمان میمون میل میلاد میلادی میلیون میلیارد میله میخ میت میثاق میراث میکروب میکرو مینا مینو میش میگو میکده میکس میثم میرزا میر میگرن میناکاری میخانه میخک میدانی میلی میکروفون میکروسکوپ میکروفر میلیمتر میلی‌متر میانی میدانها میوه‌ها میزها میلها میخها میسر میکائیل میناب میامی میگل میلان میکل میکی میترا میثاق‌نامه";

pub fn suggestions(text: &str, style: bool) -> Result<Vec<Suggestion>, fancy_regex::Error> {
    let (masked, _, _) = mask(text)?;
    let mut out = Vec::new();
    let mut gather = |pattern: &Regex,
                      kind,
                      hint,
                      before: usize,
                      after: usize|
     -> Result<(), fancy_regex::Error> {
        for hit in pattern.find_iter(&masked) {
            let hit = hit?;
            let term = hit.as_str().trim();
            if kind == "maybe_glued_mi" {
                let word = term.strip_prefix('ن').unwrap_or(term);
                if MI_WORDS
                    .split_whitespace()
                    .any(|value| value == word || value == word.trim_end_matches('ی'))
                {
                    continue;
                }
            }
            let start = masked[..hit.start()]
                .char_indices()
                .rev()
                .nth(before - 1)
                .map_or(0, |(i, _)| i);
            let end = masked[hit.end()..]
                .char_indices()
                .nth(after)
                .map_or(masked.len(), |(i, _)| hit.end() + i);
            out.push(Suggestion {
                kind,
                hint,
                message: format!("{term}: {hint}"),
                context: masked[start..end].replace(['\n', '\0'], " "),
            });
        }
        Ok(())
    };
    gather(
        COMPARATIVE_TAR.as_ref().map_err(Clone::clone)?,
        "maybe_comparative_tar",
        "Join «تر» with ZWNJ if comparative; leave it separate if it means 'wet'.",
        12,
        3,
    )?;
    gather(
        GLUED_MI.as_ref().map_err(Clone::clone)?,
        "maybe_glued_mi",
        "If «می» is a verb prefix, insert ZWNJ.",
        3,
        3,
    )?;
    gather(
        EM_DASH.as_ref().map_err(Clone::clone)?,
        "em_dash",
        "Rephrase or use a spaced en dash if a dash is needed.",
        12,
        12,
    )?;
    if style {
        for (pattern, &(_, hint)) in STYLE_PATTERNS
            .as_ref()
            .map_err(Clone::clone)?
            .iter()
            .zip(STYLE_FLAGS)
        {
            gather(pattern, "style", hint, 15, 15)?;
        }
    }
    Ok(out)
}

pub fn lint_persian(
    text: &str,
    digits: Digits,
    style: bool,
) -> Result<LintReport, fancy_regex::Error> {
    let (fixed, stats) = normalize(text, digits)?;
    let changes: Vec<_> = text
        .split('\n')
        .zip(fixed.split('\n'))
        .enumerate()
        .filter(|(_, (before, after))| before != after)
        .map(|(i, (before, after))| LineChange {
            line: i + 1,
            before: before.into(),
            after: after.into(),
        })
        .collect();
    let changed_lines = changes.len();
    Ok(LintReport {
        fixed,
        stats,
        changes,
        changed_lines,
        suggestions: suggestions(text, style)?,
    })
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct LexiconEntry {
    pub en: &'static str,
    pub fa: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Serialize)]
pub struct LexiconHits {
    pub idioms: Vec<LexiconEntry>,
    pub glossary: Vec<LexiconEntry>,
}

impl LexiconHits {
    pub fn brief(&self) -> String {
        let n = self.idioms.len() + self.glossary.len();
        if n == 0 {
            return "(no idiom / glossary terms found in source)\n".into();
        }
        let mut out = format!(
            "# Terminology brief ({n} {})\n\n",
            if n == 1 { "entry" } else { "entries" }
        );
        for (title, rows) in [
            ("IDIOMS", &self.idioms),
            ("GLOSSARY / COLLOCATIONS", &self.glossary),
        ] {
            if rows.is_empty() {
                continue;
            }
            let _ = writeln!(out, "## {title}");
            for row in rows {
                let _ = write!(out, "- {}  ->  {}", row.en, row.fa);
                if !row.note.is_empty() {
                    let _ = write!(out, "   ({})", row.note);
                }
                out.push('\n');
            }
            out.push('\n');
        }
        out
    }
}

struct Bank {
    rows: Vec<LexiconEntry>,
    forward: OnceLock<Result<regex::RegexSet, regex::Error>>,
}

impl Bank {
    fn new(tsv: &'static str) -> Self {
        let rows = tsv
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter_map(|line| {
                let mut fields = line.split('\t').map(str::trim);
                let (en, fa) = (fields.next()?, fields.next()?);
                (!en.is_empty() && !fa.is_empty()).then(|| LexiconEntry {
                    en,
                    fa,
                    note: fields.next().unwrap_or_default(),
                })
            })
            .collect();
        Self {
            rows,
            forward: OnceLock::new(),
        }
    }

    fn matches(&self, text: &str, reverse: bool) -> Result<Vec<LexiconEntry>, regex::Error> {
        let forward = if reverse {
            None
        } else {
            let patterns = self.forward.get_or_init(|| self.compile());
            Some(patterns.as_ref().map_err(Clone::clone)?.matches(text))
        };
        let mut seen = HashSet::new();
        Ok(self
            .rows
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, row)| {
                let matched = forward.as_ref().map_or_else(
                    || {
                        row.fa
                            .split('/')
                            .map(str::trim)
                            .any(|form| !form.is_empty() && text.contains(form))
                    },
                    |matches| matches.matched(index),
                );
                (matched && seen.insert(row.en)).then_some(row)
            })
            .collect())
    }

    fn compile(&self) -> Result<regex::RegexSet, regex::Error> {
        #[cfg(test)]
        PATTERN_BUILDS.with(|count| count.set(count.get() + 1));
        regex::RegexSet::new(self.rows.iter().map(|row| {
            let words = row
                .en
                .split_whitespace()
                .map(regex::escape)
                .collect::<Vec<_>>()
                .join(r"\s+");
            let last = row.en.split_whitespace().next_back().unwrap_or_default();
            let upper =
                last.chars().any(char::is_uppercase) && !last.chars().any(char::is_lowercase);
            let flag = if upper { "" } else { "(?i)" };
            let suffix = if !upper && last.chars().count() > 2 {
                "(?:es|s|ed|ing|d)?"
            } else {
                ""
            };
            format!(r"{flag}\b{words}{suffix}\b")
        }))
    }
}

#[cfg(test)]
thread_local! {
    static PATTERN_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[test]
fn voice_patterns_contract_reuses_matchers_across_lines_and_calls()
-> Result<(), Box<dyn std::error::Error>> {
    let text = "كتاب ها را مى خواند, خانه ام؟";
    let lexicon = "Our business partners use AI.";
    lint_persian(text, Digits::Persian, true)?;
    lookup_lexicon(lexicon, false)?;
    PATTERN_BUILDS.with(|count| count.set(0));
    for _ in 0..3 {
        lint_persian(&format!("{text}\n").repeat(5), Digits::Persian, true)?;
        lookup_lexicon(lexicon, false)?;
        lookup_lexicon("کتاب مصور", true)?;
    }
    PATTERN_BUILDS.with(|count| assert_eq!(count.get(), 0));
    Ok(())
}

pub fn lookup_lexicon(text: &str, reverse: bool) -> Result<LexiconHits, regex::Error> {
    static IDIOM_BANK: LazyLock<Bank> = LazyLock::new(|| Bank::new(IDIOMS));
    static GLOSSARY_BANK: LazyLock<Bank> = LazyLock::new(|| Bank::new(GLOSSARY));
    Ok(LexiconHits {
        idioms: IDIOM_BANK.matches(text, reverse)?,
        glossary: GLOSSARY_BANK.matches(text, reverse)?,
    })
}
