use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use crate::{IoError, invalid};

pub use revayat_ir::ir::sha256_bytes as digest;

pub fn file_digest(path: &Path) -> Result<String, IoError> {
    Ok(revayat_ir::ir::sha256_reader(File::open(path)?)?)
}

pub fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn bounded_read(mut source: impl Read, max: u64) -> Result<Vec<u8>, IoError> {
    let mut data = Vec::new();
    source
        .by_ref()
        .take(max.saturating_add(1))
        .read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(invalid("Input exceeds the encoded-byte limit"));
    }
    Ok(data)
}

pub fn read_file(path: &Path, max: u64) -> Result<Vec<u8>, IoError> {
    let file = File::open(path)?;
    if file.metadata()?.len() > max {
        return Err(invalid("Input exceeds the encoded-byte limit"));
    }
    bounded_read(file, max)
}

pub fn atomic_file(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<(), IoError>,
) -> Result<(), IoError> {
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    let mut stage = tempfile::NamedTempFile::new_in(dir)?;
    write(stage.as_file_mut())?;
    stage.as_file().sync_all()?;
    stage.persist(path).map_err(|error| error.error)?;
    Ok(())
}

pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), IoError> {
    atomic_file(path, |file| Ok(file.write_all(bytes)?))
}

pub fn canonical_destination(path: &Path) -> Result<PathBuf, IoError> {
    resolve_path(path, false)
}

fn resolve_path(path: &Path, follow_dangling_links: bool) -> Result<PathBuf, IoError> {
    let mut cursor = path.to_owned();
    let mut missing = Vec::new();
    let mut links = 0;
    loop {
        match fs::canonicalize(&cursor) {
            Ok(mut base) => {
                base.extend(missing.into_iter().rev());
                return Ok(base);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // A worksheet link becomes live as soon as the export creates its target.
                if follow_dangling_links && cursor.is_symlink() {
                    links += 1;
                    if links > 40 {
                        return Err(invalid("Too many worksheet directory links"));
                    }
                    cursor = parent(&cursor).join(fs::read_link(&cursor)?);
                } else {
                    missing.push(cursor.file_name().ok_or(error)?.to_owned());
                    cursor = parent(&cursor).to_owned();
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn overlaps(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        // Missing components keep the caller's spelling. Compare through the shorter path.
        return a.components().zip(b.components()).all(|(left, right)| {
            left == right
                || left.as_os_str().to_string_lossy().to_uppercase()
                    == right.as_os_str().to_string_lossy().to_uppercase()
        });
    }
    a.starts_with(b) || b.starts_with(a)
}

pub(crate) fn protect_worksheet_root(folder: &Path, target: &Path) -> Result<(), IoError> {
    // Even a single file can occupy a missing parent and block future worksheet saves.
    if overlaps(target, &resolve_path(folder, true)?) {
        return Err(invalid("Export overlaps the worksheet directory"));
    }
    Ok(())
}

/// Reserve both the default directory and the chapter's active reply tree.
pub(crate) fn protect_worksheet_folder(
    doc: &serde_json::Value,
    doc_path: &Path,
    requested: &Path,
    target: &Path,
) -> Result<(), IoError> {
    let recorded = doc["meta"]["worksheets"].as_str();
    let reserve = |chapter: &Path| -> Result<(), IoError> {
        let folder = revayat_ir::worksheet_paths::recorded_folder(chapter, recorded);
        protect_worksheet_root(&folder, target)?;
        if recorded.is_some_and(|s| !s.is_empty()) {
            protect_worksheet_root(&parent(chapter).join("worksheets"), target)?;
        }
        Ok(())
    };
    reserve(doc_path)?;
    // Worksheet commands resolve relative settings beside the path supplied
    // by the user, which can be a symlink in another directory.
    if fs::canonicalize(parent(requested))? != parent(doc_path) {
        reserve(requested)?;
    }
    Ok(())
}

pub fn workspace_asset(root: &Path, relative: &Path) -> Result<PathBuf, IoError> {
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid("Page paths must stay inside the workspace"));
    }
    let root = fs::canonicalize(root)?;
    let path = fs::canonicalize(root.join(relative))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(invalid("Page paths must stay inside the workspace"));
    }
    Ok(path)
}

pub fn lock(directory: &Path, name: &str) -> Result<tempfile::NamedTempFile, IoError> {
    fs::create_dir_all(directory)?;
    let path = directory.join(name);
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    Ok(tempfile::NamedTempFile::from_parts(
        file,
        tempfile::TempPath::try_from_path(path)?,
    ))
}

pub fn move_into_place(staging: &Path, target: &Path, backup: &Path) -> Result<bool, IoError> {
    let replaced = target.symlink_metadata().is_ok();
    if replaced {
        fs::rename(target, backup)?;
    }
    if let Err(error) = fs::rename(staging, target) {
        if replaced && let Err(rollback) = fs::rename(backup, target) {
            return Err(invalid(format!(
                "Publish failed ({error}); rollback failed ({rollback}). Original remains at {}",
                backup.display()
            )));
        }
        return Err(error.into());
    }
    Ok(replaced)
}
