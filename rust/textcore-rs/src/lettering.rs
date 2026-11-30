use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt::Write as _, sync::LazyLock};

pub const ESTEDAD_STYLE: &str = "font-estedad";
pub const ESTEDAD_FAMILY: &str = "Estedad";
pub const STYLE_TOKENS: [&str; 8] = [
    "bold",
    "italic",
    "bold-italic",
    "outline",
    "shadow",
    "shout",
    "no-outline",
    ESTEDAD_STYLE,
];

const ESTEDAD: [(u16, &[u8]); 3] = [
    (
        400,
        include_bytes!("../../../skills/revayat-comic/assets/fonts/Estedad-Regular.ttf"),
    ),
    (
        500,
        include_bytes!("../../../skills/revayat-comic/assets/fonts/Estedad-Medium.ttf"),
    ),
    (
        700,
        include_bytes!("../../../skills/revayat-comic/assets/fonts/Estedad-Bold.ttf"),
    ),
];

static ESTEDAD_HASHES: LazyLock<[String; ESTEDAD.len()]> = LazyLock::new(|| {
    ESTEDAD.map(|(_, bytes)| {
        let mut hex = String::with_capacity(64);
        for byte in Sha256::digest(bytes).iter() {
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    })
});

pub fn estedad_face(weight: u16) -> Option<(&'static [u8], &'static str)> {
    let index = ESTEDAD.iter().position(|&(w, _)| w == weight)?;
    Some((ESTEDAD[index].1, ESTEDAD_HASHES[index].as_str()))
}

pub fn estedad_hashes() -> &'static [String; ESTEDAD.len()] {
    &ESTEDAD_HASHES
}

fn tokens(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
}

pub fn uses_estedad(value: &str) -> bool {
    tokens(value).any(|s| s.eq_ignore_ascii_case(ESTEDAD_STYLE))
}

pub fn normalize_style(value: &str) -> Result<String, String> {
    let value = value.to_ascii_lowercase();
    let mut found = [false; STYLE_TOKENS.len()];
    let mut unknown = BTreeSet::new();
    for token in tokens(&value) {
        if let Some(i) = STYLE_TOKENS.iter().position(|t| *t == token) {
            found[i] = true;
        } else {
            unknown.insert(token);
        }
    }
    if !unknown.is_empty() {
        return Err(unknown.into_iter().collect::<Vec<_>>().join(", "));
    }
    if found[2] || (found[0] && found[1]) {
        found[..3].copy_from_slice(&[false, false, true]);
    }
    Ok(STYLE_TOKENS
        .iter()
        .zip(found)
        .filter_map(|(t, yes)| yes.then_some(*t))
        .collect::<Vec<_>>()
        .join(", "))
}
