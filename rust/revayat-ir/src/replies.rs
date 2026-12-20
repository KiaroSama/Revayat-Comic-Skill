use crate::{IrError, RegionRecord, ir, review};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const ACTIONS: [&str; 3] = ["drop", "keep", "erase"];
static HEADER: LazyLock<Regex> =
    LazyLock::new(|| crate::matcher(r"^@@\s+(\+?[A-Za-z0-9_#-]+)(?:\s+(.*))?$"));
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    crate::matcher(
        r"^(src|fa_full|fa|kind|speaker|propose|note|drop|keep|erase|box|polarity|reviewed|style)\s*:\s?(.*)$",
    )
});
static BOX: LazyLock<Regex> =
    LazyLock::new(|| crate::matcher(r"^\s*([0-9]+)[ ,]+([0-9]+)[ ,]+([0-9]+)[ ,]+([0-9]+)\s*$"));

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub kind: Option<String>,
    pub orientation: Option<String>,
    pub fields: BTreeMap<String, String>,
    pub notes: Vec<String>,
}
impl Block {
    pub fn value(&self, field: &str) -> Option<&str> {
        self.fields.get(field).map(String::as_str)
    }
    pub fn affirmative(&self, field: &str) -> bool {
        self.value(field)
            .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "yes" | "true" | "1"))
    }
    pub(crate) fn geometry(&self) -> Result<Option<ir::BBox>, IrError> {
        let Some(value) = self.value("box").filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let invalid = || {
            IrError::refused(
                if self.id.starts_with('+') {
                    "bad_added_regions"
                } else {
                    "invalid_fields"
                },
                format!(
                    "{}: box requires four nonnegative integer coordinates",
                    self.id
                ),
            )
        };
        let found = BOX.captures(value).ok_or_else(invalid)?;
        let mut result = [0; 4];
        for (i, v) in result.iter_mut().enumerate() {
            *v = found[i + 1].parse().map_err(|_| invalid())?;
        }
        Ok(Some(result))
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub content_fingerprint: Option<String>,
    pub scheme: Option<String>,
    pub blocks: Vec<Block>,
}

/// Accept exactly one worksheet ID, with no trailing attributes.
pub fn valid_region_id(id: &str) -> bool {
    HEADER
        .captures(&format!("@@ {id}"))
        .is_some_and(|header| &header[1] == id)
}

fn comment(raw: &str) -> bool {
    raw == "#" || raw.starts_with("# ") || raw.starts_with("#\t")
}
// Treat CRLF as one separator. Keep the separator itself for lossless header repair.
fn physical_lines(mut raw: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        if raw.is_empty() {
            return None;
        }
        let (line, rest) = raw.split_at(raw.find(['\r', '\n']).unwrap_or(raw.len()));
        let len = if rest.starts_with("\r\n") {
            2
        } else {
            usize::from(!rest.is_empty())
        };
        let (ending, remaining) = rest.split_at(len);
        raw = remaining;
        Some((line, ending))
    })
}

fn stamp_field(line: &str) -> Option<(&str, &str)> {
    if !comment(line) {
        return None;
    }
    let (key, value) = line.strip_prefix('#')?.trim_start().split_once(':')?;
    matches!(key, "fingerprint" | "content-fingerprint" | "scheme").then_some((key, value.trim()))
}

pub(crate) fn restamp(
    raw: &str,
    stamp: &str,
    content: &str,
    reviews: &BTreeMap<String, Vec<String>>,
) -> String {
    let (bom, raw) = match raw.strip_prefix('\u{feff}') {
        Some(body) => ("\u{feff}", body),
        None => ("", raw),
    };
    let mut lines = physical_lines(raw).peekable();
    let ending = match lines.peek() {
        Some((_, ending)) if !ending.is_empty() => *ending,
        _ => "\n",
    };
    let scheme = crate::worksheet::STAMP_SCHEME;
    let mut output = format!(
        "{bom}# fingerprint: {stamp}{ending}# content-fingerprint: {content}{ending}# scheme: {scheme}{ending}"
    );
    let mut block_reviews = None;
    let mut reviewed_field = false;
    for (line, suffix) in lines {
        if stamp_field(line).is_none() {
            // Removing a stamp between a bare CR and an LF-only blank would
            // turn two separators into one CRLF. Keep a comment at the join.
            if line.is_empty() && suffix == "\n" && output.ends_with('\r') {
                output.push_str("#\n");
            }
            let mut value_start = 0;
            if !comment(line) {
                if let Some(header) = HEADER.captures(line) {
                    block_reviews = reviews.get(&header[1]);
                    reviewed_field = false;
                } else if let Some(field) = FIELD.captures(line) {
                    reviewed_field = &field[1] == "reviewed";
                    value_start = field.get(2).map_or(0, |value| value.start());
                }
            }
            if let Some(reviews) = block_reviews.filter(|_| reviewed_field && !comment(line)) {
                output.push_str(&line[..value_start]);
                for entry in line[value_start..].split_inclusive([',', '،']) {
                    let token = entry.trim_end_matches([',', '،']).trim();
                    let code = token.strip_prefix('\\').unwrap_or(token);
                    if let Some(stamp) = reviews
                        .iter()
                        .find(|stamp| stamp.split_once('@').is_some_and(|(name, _)| name == code))
                    {
                        let offset = entry.len() - entry.trim_start().len()
                            + usize::from(token.starts_with('\\'));
                        output.push_str(&entry[..offset]);
                        output.push_str(stamp);
                        output.push_str(&entry[offset + code.len()..]);
                    } else {
                        output.push_str(entry);
                    }
                }
            } else {
                output.push_str(line);
            }
            output.push_str(suffix);
        }
    }
    output
}

fn unescape(line: &str) -> &str {
    let line = line.trim_start();
    line.strip_prefix('\\').unwrap_or_else(|| line.trim_end())
}
fn escaped(line: &str) -> String {
    if line.is_empty()
        || line.trim() != line
        || line.starts_with('\\')
        || comment(line)
        || HEADER.is_match(line)
        || FIELD.is_match(line)
    {
        format!("\\{line}")
    } else {
        line.into()
    }
}
pub fn field_lines(name: &str, value: &str) -> String {
    if value.is_empty() {
        return format!("{name}:\n");
    }
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = normalized.split('\n');
    let mut text = format!("{name}: {}\n", escaped(lines.next().unwrap_or_default()));
    for line in lines {
        text.push_str(&escaped(line));
        text.push('\n');
    }
    text
}
fn normalize_style(style: &str) -> Result<String, IrError> {
    textcore_rs::lettering::normalize_style(style).map_err(|unknown| {
        IrError::refused(
            "invalid_fields",
            format!("unknown lettering style: {unknown}"),
        )
    })
}
pub fn parse_worksheet(text: &str) -> Result<Reply, IrError> {
    let mut reply = Reply::default();
    let mut ids = BTreeSet::new();
    let mut field: Option<String> = None;
    let mut blanks = 0usize;
    let mut started = false;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (raw, _) in physical_lines(text) {
        if comment(raw) {
            match stamp_field(raw) {
                Some(("fingerprint", value)) => reply.fingerprint = Some(value.into()),
                Some(("content-fingerprint", value)) => {
                    reply.content_fingerprint = Some(value.into())
                }
                Some(("scheme", value)) => reply.scheme = Some(value.into()),
                _ => {}
            }
            continue;
        }
        if let Some(header) = HEADER.captures(raw) {
            let id = header[1].to_owned();
            if !ids.insert(id.clone()) {
                return Err(IrError::refused("duplicate_regions", id));
            }
            let mut attributes = header.get(2).map_or("", |m| m.as_str()).split_whitespace();
            let kind = attributes.next().map(str::to_ascii_lowercase);
            let orientation = attributes.next().map(str::to_ascii_lowercase);
            if attributes.next().is_some() {
                return Err(IrError::refused(
                    "invalid_fields",
                    format!("{id}: too many worksheet header fields"),
                ));
            }
            reply.blocks.push(Block {
                id,
                kind,
                orientation,
                ..Block::default()
            });
            field = None;
            blanks = 0;
            continue;
        }
        let Some(block) = reply.blocks.last_mut() else {
            continue;
        };
        if let Some(found) = FIELD.captures(raw) {
            let name = found[1].to_owned();
            let value = unescape(&found[2]).to_owned();
            started = !value.is_empty() || found[2].trim().starts_with('\\');
            if name == "note" {
                block.notes.push(value);
            } else if block.fields.insert(name.clone(), value).is_some() {
                return Err(IrError::refused(
                    "duplicate_fields",
                    format!("{}: {name}", block.id),
                ));
            }
            field = Some(name);
            blanks = 0;
        } else if let Some(name) = &field {
            let tail = raw.trim_start();
            if tail.is_empty() {
                blanks += 1;
                continue;
            }
            let target = if name == "note" {
                block.notes.last_mut()
            } else {
                block.fields.get_mut(name)
            };
            if let Some(value) = target {
                if started {
                    value.extend(std::iter::repeat_n('\n', blanks + 1));
                }
                value.push_str(unescape(tail));
            }
            blanks = 0;
            started = true;
        }
    }
    for block in &mut reply.blocks {
        if let Some(style) = block.fields.get_mut("style")
            && let Ok(normalized) = normalize_style(style)
        {
            *style = normalized;
        }
    }
    Ok(reply)
}

pub fn validate(block: &Block) -> Result<(), IrError> {
    if let Some(kind) = block.kind.as_deref()
        && !ir::REGION_KINDS.contains(&kind)
    {
        return Err(IrError::refused(
            "invalid_fields",
            format!("{}: invalid header kind", block.id),
        ));
    }
    if let Some(o) = block.orientation.as_deref()
        && !ir::ORIENTATIONS.contains(&o)
    {
        return Err(IrError::refused(
            "invalid_fields",
            format!("{}: invalid header orientation", block.id),
        ));
    }
    if let Some(kind) = block.value("kind").filter(|s| !s.is_empty())
        && !ir::REGION_KINDS.contains(&kind)
    {
        return Err(IrError::refused(
            "bad_kind",
            format!("{}: {kind}", block.id),
        ));
    }
    if ACTIONS
        .into_iter()
        .filter(|name| block.affirmative(name))
        .count()
        > 1
    {
        return Err(IrError::refused("conflicting_actions", &block.id));
    }
    for name in ACTIONS {
        if block.value(name).is_some_and(|s| {
            !matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "" | "yes" | "true" | "1" | "no" | "false" | "0"
            )
        }) {
            return Err(IrError::refused(
                "invalid_fields",
                format!("{}: {name} requires a boolean", block.id),
            ));
        }
    }
    if let Some(value) = block.value("reviewed") {
        review::validate(value)?;
    }
    if block.value("polarity").is_some_and(|s| {
        !matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "" | "dark" | "light"
        )
    }) {
        return Err(IrError::refused(
            "invalid_fields",
            format!("{}: unknown polarity", block.id),
        ));
    }
    normalize_style(block.value("style").unwrap_or_default())?;
    block.geometry()?;
    Ok(())
}

pub fn apply(
    region: &mut RegionRecord,
    block: &Block,
    width: u32,
    height: u32,
) -> Result<(), IrError> {
    validate(block)?;
    if let Some(bbox) = block.geometry()? {
        let clipped = ir::clamp_bbox(bbox, width, height);
        if bbox != clipped || bbox[2] == 0 || bbox[3] == 0 {
            return Err(IrError::refused(
                if block.id.starts_with('+') {
                    "bad_added_regions"
                } else {
                    "invalid_fields"
                },
                format!("{}: box lies outside the page", block.id),
            ));
        }
        if bbox != region.bbox {
            region.bbox = bbox;
            region.mask = None;
            region.polygon.clear();
            region.extra.remove("reviewed_paper");
            region.extra.remove("reviewed_ink");
            region.extra.remove("reviewed_keep");
            region.extra.remove("reviewed_external_ink");
            region.typeset.clear();
            if let Some(balloon) = region.extra.get("balloon")
                && let Some(old) = balloon
                    .get("bounds")
                    .and_then(|v| serde_json::from_value::<[i64; 4]>(v.clone()).ok())
                && (0..2).any(|i| {
                    bbox[i].saturating_add(bbox[i + 2]) <= old[i]
                        || old[i].saturating_add(old[i + 2]) <= bbox[i]
                })
            {
                region.extra.remove("balloon");
            }
            region.extra.remove("mask_box");
            region.extra.remove("mask_bounds");
        }
    }
    if let Some(kind) = block.value("kind").filter(|s| !s.is_empty()) {
        if kind != region.kind {
            region.extra.remove("reviewed_keep");
            region.extra.remove("reviewed_external_ink");
        }
        region.kind = kind.into();
    }
    if let Some(source) = block.value("src")
        && source != region.source_text
    {
        region.extra.remove("reviewed_keep");
        region.extra.remove("reviewed_external_ink");
        region.source_text = source.into();
    }
    let target = block.value("fa").unwrap_or_default();
    if target != region.target_text {
        region.extra.remove("reviewed_external_ink");
        region.typeset.clear();
    }
    region.target_text = target.into();
    region.speaker = block
        .value("speaker")
        .filter(|speaker| !speaker.is_empty())
        .map(str::to_owned);
    if block.value("fa_full").is_none() {
        region.extra.remove("target_full");
    }
    if let Some(style) = block.value("style") {
        let style = normalize_style(style)?;
        let current = region.extra.get("style").and_then(Value::as_str);
        if style != current.unwrap_or_default() {
            region.extra.remove("reviewed_external_ink");
            region.typeset.clear();
        }
        if style.is_empty() {
            region.extra.remove("style");
        } else {
            region.extra.insert("style".into(), json!(style));
        }
    }
    for (key, field) in [
        ("target_full", "fa_full"),
        ("polarity", "polarity"),
        ("proposed", "propose"),
    ] {
        if let Some(value) = block.value(field) {
            if value.is_empty() {
                region.extra.remove(key);
            } else if field == "propose" {
                region.extra.insert(
                    key.into(),
                    json!(
                        value
                            .split([',', '،'])
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                    ),
                );
            } else {
                region.extra.insert(key.into(), json!(value));
            }
        }
    }
    region.review = block
        .notes
        .iter()
        .filter(|note| !note.trim().is_empty())
        .cloned()
        .collect();
    region.dropped = block.affirmative("drop");
    region.keep = block.affirmative("keep");
    region.erase = block.affirmative("erase");
    region.state = None;
    if region.dropped || region.keep || region.erase {
        region.target_text.clear();
        region.typeset.clear();
        region.extra.remove("target_full");
        region.fill = if region.keep { "keep" } else { "none" }.into();
    }
    if let Some(value) = block.value("reviewed") {
        review::record(region, value)?;
    }
    region.locked = region.dropped
        || region.keep
        || region.erase
        || !region.source_text.trim().is_empty()
        || !region.target_text.trim().is_empty();
    Ok(())
}

pub fn reply_digest(reply: &Reply) -> Result<String, IrError> {
    let payload: ir::Fields = reply
        .blocks
        .iter()
        .map(|block| {
            let mut fields: ir::Fields = block
                .fields
                .iter()
                .map(|(key, val)| (key.clone(), json!(val)))
                .collect();
            fields.insert("_seen".into(), json!(1));
            if let Some(value) = &block.kind {
                fields.insert("_kind".into(), json!(value));
            }
            if let Some(value) = &block.orientation {
                fields.insert("_orientation".into(), json!(value));
            }
            if !block.notes.is_empty() {
                fields.insert("note".into(), json!(block.notes));
            }
            (block.id.clone(), Value::Object(fields))
        })
        .collect();
    let normalized = format!("3{}", crate::stages::sorted_json(&Value::Object(payload))?);
    Ok(ir::sha256_bytes(normalized.as_bytes())[..16].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_font_selection_combines_with_existing_styles_and_replaces_render_proof()
    -> Result<(), IrError> {
        let mut region = ir::new_region(
            "p0001_r001",
            [30., 30., 20., 20.],
            "speech",
            "horizontal",
            "reader",
            1.,
        )?;
        let reply = |style| parse_worksheet(&format!("@@ p0001_r001\nfa: سلام\nstyle: {style}\n"));

        let legacy = reply("italic, bold no-outline")?;
        apply(&mut region, &legacy.blocks[0], 150, 150)?;
        assert_eq!(region.extra["style"], "bold-italic, no-outline");
        region.typeset.insert("status".into(), json!("fit"));

        let selected = reply("FONT-ESTEDAD italic, bold no-outline")?;
        apply(&mut region, &selected.blocks[0], 150, 150)?;
        assert_eq!(
            region.extra["style"],
            "bold-italic, no-outline, font-estedad"
        );
        assert!(region.typeset.is_empty());
        assert_eq!(region.target_text, "سلام");

        let unknown = reply("font-unavailable")?;
        assert!(apply(&mut region, &unknown.blocks[0], 150, 150).is_err());
        assert_eq!(
            region.extra["style"],
            "bold-italic, no-outline, font-estedad"
        );

        apply(&mut region, &reply("")?.blocks[0], 150, 150)?;
        assert!(!region.extra.contains_key("style"));
        Ok(())
    }

    #[test]
    fn worksheet_box_preserves_overlapping_balloon_but_invalidates_a_move_off_it()
    -> Result<(), IrError> {
        let mut region = ir::new_region(
            "p0001_r001",
            [30., 30., 20., 20.],
            "speech",
            "horizontal",
            "reader",
            1.,
        )?;
        region
            .extra
            .insert("balloon".into(), json!({"bounds":[20,20,60,60]}));
        let block = |value: &str| Block {
            id: region.id.clone(),
            fields: [("box".into(), value.to_owned())].into(),
            ..Block::default()
        };
        let adjusted = block("33,34,19,21");
        let moved = block("90,91,10,12");
        region.extra.insert("reviewed_paper".into(), json!({}));
        apply(&mut region, &adjusted, 150, 150)?;
        assert!(!region.extra.contains_key("reviewed_paper"));
        assert!(region.extra.contains_key("balloon"));
        apply(&mut region, &moved, 150, 150)?;
        assert!(!region.extra.contains_key("balloon"));
        Ok(())
    }
}
