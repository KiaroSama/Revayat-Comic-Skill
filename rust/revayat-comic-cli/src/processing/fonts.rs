use super::{Result, asset, failed, lettering::protected_japanese, regions, usage};
use revayat_ir::ComicDocument;
use revayat_vision::typefont::{MAX_FONT_BINDINGS, MAX_FONT_BYTES, Shaper};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use textcore_rs::lettering::{font_alias, valid_font_alias};

pub(super) const LETTERING_FONTS: &str = "lettering_fonts";

#[derive(Deserialize, Serialize)]
pub(super) struct FontBinding {
    path: String,
    sha256: String,
}

/// Read face files only within the document workspace. Existing bindings pin
/// their bytes; repeating an explicit binding deliberately updates the pin.
pub(super) fn lettering_shaper(
    root: &Path,
    document: &ComicDocument,
    specifications: &[String],
) -> Result<(Shaper, BTreeMap<String, FontBinding>)> {
    if specifications.len() > MAX_FONT_BINDINGS {
        return Err(usage("too many --font bindings"));
    }
    let mut bindings: BTreeMap<String, FontBinding> = document
        .meta
        .get(LETTERING_FONTS)
        .cloned()
        .map_or_else(|| Ok(BTreeMap::new()), serde_json::from_value)
        .map_err(failed)?;
    let mut updates = BTreeSet::new();
    for spec in specifications {
        let Some((alias, path)) = spec.split_once('=') else {
            return Err(usage("--font takes ALIAS=PATH"));
        };
        let alias = alias.to_ascii_lowercase();
        if !valid_font_alias(&alias) || path.is_empty() || !updates.insert(alias.clone()) {
            return Err(usage(format!("invalid or duplicate --font alias: {alias}")));
        }
        bindings.insert(
            alias,
            FontBinding {
                path: path.into(),
                sha256: String::new(),
            },
        );
    }
    if bindings.len() > MAX_FONT_BINDINGS {
        return Err(usage("too many workspace font bindings"));
    }

    let policy = document.policy();
    let source_language = document
        .meta
        .get("source_language")
        .and_then(serde_json::Value::as_str);
    let active: BTreeSet<_> = document
        .pages
        .iter()
        .flat_map(|page| &page.regions)
        .filter(|region| {
            !region.target_text.trim().is_empty()
                && regions::translatable(region, policy)
                && !regions::uses_gloss(region, policy)
                && !protected_japanese(source_language, region)
        })
        .filter_map(|region| {
            let style = region.extra.get("style")?.as_str()?.to_ascii_lowercase();
            font_alias(&style).map(str::to_owned)
        })
        .collect();
    let mut shaper = Shaper::new().map_err(failed)?;
    for (alias, binding) in &mut bindings {
        if !active.contains(alias) && !updates.contains(alias) {
            continue;
        }
        let path = asset(root, &binding.path)?;
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_FONT_BYTES + 1)
            .read_to_end(&mut bytes)?;
        let sha256 = shaper.bind_font(alias, bytes).map_err(failed)?;
        if !updates.contains(alias) && binding.sha256 != sha256 {
            return Err(failed(format!(
                "workspace font {alias} changed; review it and repeat --font {alias}=PATH"
            )));
        }
        binding.sha256 = sha256;
    }
    Ok((shaper, bindings))
}
