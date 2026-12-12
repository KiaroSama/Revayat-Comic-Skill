//! Shared numeral policy for Persian document and prose editing.

use crate::port::{CODE, DIGIT_PREFIXED_IDENTIFIER, FENCE, LATIN_FILENAME, SEMVER_BUILD, URL};
use fancy_regex::Regex;
use std::{borrow::Cow, sync::LazyLock};

pub const EMAIL: &str = r"[\w.%+-]+@[\w-]+(?:\.[\w-]+)+";
pub const LATIN_TOKEN: &str = r"\b(?:[A-Za-z][\w.'’-]*|_[A-Za-z\d_.'’-]*)\b";
/// Numeric typography includes dates, fractions, decimals and scientific notation.
pub const NUMBER: &str = r"(?<![\w.,٫٬])[+\-−]?(?:\d+(?:[.,٫٬:/-]\d+)+(?:[eE][+\-−]?\d+)?|\d+[eE][+\-−]?\d+|[.,٫]\d+(?:[eE][+\-−]?\d+)?)(?!\d)";
const SIGNIFICAND: &str = r"[+\-−]?(?:\d+(?:[.,٫]\d+)?|[.,٫]\d+)";
const EXPONENT: &str = r"[eE][+\-−]?\d+";

fn range_endpoint() -> String {
    format!("{SIGNIFICAND}(?:{EXPONENT})?")
}

/// Require an exponent on the first or second endpoint. Looking for an E
/// across arbitrary separators would rescan the rest of a list at each comma.
pub(crate) fn scientific_quantity() -> String {
    let scientific = format!("{SIGNIFICAND}{EXPONENT}");
    let endpoint = range_endpoint();
    format!("(?:{scientific}(?:[-−]{endpoint})?|{SIGNIFICAND}[-−]{scientific})")
}

static NUMBER_TOKEN: LazyLock<Result<Regex, fancy_regex::Error>> = LazyLock::new(|| {
    let endpoint = range_endpoint();
    Regex::new(&format!(r"(?i)\A(?:{NUMBER}|{endpoint}[\-−]{endpoint})\z"))
});
static GUARDS: LazyLock<Result<Regex, fancy_regex::Error>> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i){FENCE}|{CODE}|{URL}|{EMAIL}|{SEMVER_BUILD}|{LATIN_FILENAME}|{LATIN_TOKEN}|{DIGIT_PREFIXED_IDENTIFIER}"
    ))
});

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Digits {
    Latin,
    #[default]
    Persian,
    Keep,
}

impl Digits {
    fn convert(self, ch: char, localize_ascii: bool) -> char {
        let value = match (self, ch) {
            (Self::Latin, '۰'..='۹') => ch as u32 - '۰' as u32,
            (Self::Latin | Self::Persian, '٠'..='٩') => ch as u32 - '٠' as u32,
            (Self::Persian, '0'..='9') if localize_ascii => ch as u32 - '0' as u32,
            _ => return ch,
        };
        let zero = if self == Self::Latin { '0' } else { '۰' };
        char::from_u32(zero as u32 + value).unwrap_or(ch)
    }
}

/// Convert prose quantities while retaining the exact bytes of technical strings.
/// Voice editing can limit ASCII localization to Persian prose and preserve list markers.
pub fn prose_digits(
    text: &str,
    digits: Digits,
    localize_ascii: bool,
) -> Result<Cow<'_, str>, String> {
    let convert = |ch| digits.convert(ch, localize_ascii);
    if !text.chars().any(|ch| convert(ch) != ch) {
        return Ok(Cow::Borrowed(text));
    }
    let guards = GUARDS.as_ref().map_err(ToString::to_string)?;
    let numbers = NUMBER_TOKEN.as_ref().map_err(ToString::to_string)?;
    let mut output = String::with_capacity(text.len());
    let mut start = 0;
    for span in guards.find_iter(text) {
        let span = span.map_err(|e| e.to_string())?;
        // A scientific-looking prefix cannot determine the role of an entire filename.
        if numbers.is_match(span.as_str()).map_err(|e| e.to_string())? {
            continue;
        }
        output.extend(text[start..span.start()].chars().map(convert));
        output.push_str(span.as_str());
        start = span.end();
    }
    output.extend(text[start..].chars().map(convert));
    Ok(Cow::Owned(output))
}
