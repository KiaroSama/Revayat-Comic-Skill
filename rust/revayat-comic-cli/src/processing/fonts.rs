use super::{Result, asset, failed, ir, usage};
use revayat_vision::typefont::{MAX_FONT_BINDINGS, MAX_FONT_BYTES, Shaper};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use textcore_rs::lettering::valid_font_alias;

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
    meta: &ir::Fields,
    specifications: &[String],
) -> Result<(Shaper, BTreeMap<String, FontBinding>)> {
    if specifications.len() > MAX_FONT_BINDINGS {
        return Err(usage("too many --font bindings"));
    }
    let mut bindings: BTreeMap<String, FontBinding> = meta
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

    let mut shaper = Shaper::new().map_err(failed)?;
    for (alias, binding) in &mut bindings {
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
