use crate::{ComicDocument, ir};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn worksheet_folder(
    doc_path: &Path,
    doc: &ComicDocument,
    override_folder: Option<&Path>,
) -> PathBuf {
    if let Some(folder) = override_folder {
        let folder = expand_home(folder);
        return std::path::absolute(&folder).unwrap_or(folder);
    }
    recorded_folder(doc_path, doc.meta.get("worksheets").and_then(Value::as_str))
}

/// Expand the setting without assuming a chapter directory for in-memory snapshots.
pub fn explicit_folder(recorded: Option<&str>) -> Option<PathBuf> {
    recorded
        .filter(|s| !s.is_empty())
        .map(|s| expand_home(Path::new(s)))
}

/// Resolve the chapter setting without requiring a fully typed review snapshot.
pub fn recorded_folder(doc_path: &Path, recorded: Option<&str>) -> PathBuf {
    let folder = explicit_folder(recorded).unwrap_or_else(|| PathBuf::from("worksheets"));
    let path = ir::doc_dir(doc_path).join(folder);
    std::path::absolute(&path).unwrap_or(path)
}

fn expand_home(path: &Path) -> PathBuf {
    if let Ok(nested) = path.strip_prefix("~")
        && let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
    {
        return PathBuf::from(home).join(nested);
    }
    path.to_path_buf()
}
