use crate::{Rect, Result, VisionError};
use revayat_ir::replies::field_lines;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write as _;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorksheetRegion {
    pub id: String,
    pub kind: String,
    pub orientation: String,
    pub bounds: Rect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub persian: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct Worksheet<'a> {
    pub title: &'a str,
    pub page_id: &'a str,
    pub page_number: usize,
    pub page_count: usize,
    pub size: [u32; 2],
    pub overview_scale: f64,
    pub fingerprint: &'a str,
    pub reading_direction: &'a str,
    pub glossary: &'a [(&'a str, &'a str)],
    pub regions: &'a [WorksheetRegion],
}

fn single(value: &str) -> bool {
    !value.contains(['\r', '\n'])
}

pub fn page_worksheet(sheet: &Worksheet<'_>) -> Result<String> {
    let [w, h] = sheet.size;
    if w == 0
        || h == 0
        || sheet.page_number == 0
        || sheet.page_number > sheet.page_count
        || !(0.0..=1.0).contains(&sheet.overview_scale)
        || sheet.overview_scale == 0.0
        || ![sheet.title, sheet.page_id, sheet.fingerprint]
            .into_iter()
            .all(single)
        || !matches!(sheet.reading_direction, "rtl" | "ltr")
    {
        return Err(VisionError::invalid("invalid worksheet page metadata"));
    }
    let title = if sheet.title.is_empty() {
        "comic"
    } else {
        sheet.title
    };
    let scheme = revayat_ir::worksheet::STAMP_SCHEME;
    let mut text = format!(
        "# title: {title}, page {} ({} of {})\n# fingerprint: {}\n# scheme: {scheme}\n# Page size: {w} × {h} px. Reading direction: {}.\n# Overview scale: {:.6}. Divide overview coordinates by this scale.\n# Read the overview and crop sheets before translating.\n# Put OCR in src:, exact logical Persian in fa:, and context in note:.\n# Use @@ +slug kind orientation and box: x y w h for a missed region.\n",
        sheet.page_id,
        sheet.page_number,
        sheet.page_count,
        sheet.fingerprint,
        sheet.reading_direction,
        sheet.overview_scale
    );
    let fmt = |error: std::fmt::Error| VisionError::invalid(error.to_string());
    if !sheet.glossary.is_empty() {
        text.push_str("# Glossary (source | Persian)\n");
        for (source, persian) in sheet.glossary {
            if !single(source) || !single(persian) {
                return Err(VisionError::invalid("glossary cells must use one line"));
            }
            writeln!(text, "# glossary: {source} | {persian}").map_err(fmt)?;
        }
    }
    let mut seen = BTreeSet::new();
    for region in sheet.regions {
        region.bounds.checked((w, h))?;
        if !revayat_ir::replies::valid_region_id(&region.id)
            || !seen.insert(region.id.as_str())
            || !revayat_ir::ir::REGION_KINDS.contains(&region.kind.as_str())
            || !revayat_ir::ir::ORIENTATIONS.contains(&region.orientation.as_str())
        {
            return Err(VisionError::invalid(
                "invalid or duplicate worksheet region header",
            ));
        }
        let [x, y, w, h] = region.bounds.0;
        let prefix = if region.id.starts_with('+') { "" } else { "# " };
        writeln!(
            text,
            "\n@@ {} {} {}\n{prefix}box: {x} {y} {w} {h}",
            region.id, region.kind, region.orientation
        )
        .map_err(fmt)?;
        if region.detector.as_deref() == Some("free")
            && region
                .confidence
                .is_some_and(|confidence| (0.0..0.5).contains(&confidence))
            && !region.id.starts_with('+')
        {
            text.push_str("# LOW CONFIDENCE: review this detection against the source.\n");
        }
        text.push_str(&field_lines("src", &region.source));
        text.push_str(&field_lines("fa", &region.persian));
        if !region.notes.is_empty() {
            text.push_str(&field_lines("note", &region.notes));
        }
    }
    Ok(text)
}
