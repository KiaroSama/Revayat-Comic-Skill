use super::{
    AssetSnapshot, bad, check_page, children, digest, dimensions, folder, owned, page_asset,
    page_id, rel, valid_digest,
};
use crate::{ComicDocument, IrError, PageRecord};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

fn page_artifact(
    root: &Path,
    name: &str,
    directories: &[&str],
    page: &str,
    region: Option<&str>,
) -> Result<PathBuf, IrError> {
    let path = owned(root, Path::new(name))?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let stem = stem
        .rsplit_once('-')
        .filter(|(_, digest)| valid_digest(digest))
        .map_or(stem, |(stem, _)| stem);
    let owned_stem = region.map_or_else(
        || {
            stem == page
                || stem
                    .strip_prefix(page)
                    .is_some_and(|tail| tail.starts_with('-'))
        },
        |region| stem == region,
    );
    let valid = directories.iter().any(|directory| {
        let folder = root.join(directory);
        // Legacy workspaces place all page artifacts in a dedicated subdirectory.
        path.parent() == Some(folder.join(page).as_path())
            || (path.parent() == Some(folder.as_path()) && owned_stem)
    });
    if !valid {
        return Err(bad(
            "unsafe_asset",
            format!("{page}: artifact not in page scope: {name}"),
        ));
    }
    Ok(path)
}

pub(super) fn page_files(
    root: &Path,
    page: &PageRecord,
    worksheets: &WorksheetIndex,
    include_source: bool,
) -> Result<BTreeSet<PathBuf>, IrError> {
    let mut files = BTreeSet::new();
    let id = &page.id;
    if include_source {
        files.insert(page_asset(root, &page.image, "pages", id, false)?);
    }
    for (directories, name) in [
        (["clean", "cleaned"], page.cleaned.as_deref()),
        (["final", "rendered"], page.rendered.as_deref()),
    ] {
        if let Some(name) = name {
            files.insert(page_artifact(root, name, &directories, id, None)?);
        }
    }
    for (key, directories) in [
        ("mask", &["masks"][..]),
        ("writable", &["masks"][..]),
        ("clean_mask", &["clean", "cleaned", "masks"][..]),
        ("authorized_mask", &["final", "rendered", "masks"][..]),
    ] {
        if let Some(name) = page.extra.get(key).and_then(Value::as_str) {
            files.insert(page_artifact(root, name, directories, id, None)?);
        }
    }
    for region in &page.regions {
        for (directory, name) in [
            ("masks", region.mask.as_deref()),
            ("crops", region.extra.get("crop").and_then(Value::as_str)),
        ] {
            if let Some(name) = name {
                files.insert(page_artifact(
                    root,
                    name,
                    &[directory],
                    id,
                    Some(&region.id),
                )?);
            }
        }
    }
    for name in page
        .extra
        .get("overview")
        .and_then(Value::as_str)
        .into_iter()
        .chain(
            page.extra
                .get("sheets")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
    {
        files.insert(page_artifact(
            root,
            name,
            &["crops", "sheets", "overviews"],
            id,
            None,
        )?);
    }
    for dir in ["masks", "crops"] {
        for path in children(&owned(root, &Path::new(dir).join(id))?)? {
            if path.extension().is_some_and(|e| e == "png") {
                files.insert(owned(root, &path)?);
            }
        }
    }
    if let Some(paths) = worksheets.get(id) {
        for path in paths {
            files.insert(owned(root, path)?);
        }
    }
    reviewed_files(root, page, &mut files)?;
    Ok(files)
}
pub(super) type WorksheetIndex = BTreeMap<String, Vec<PathBuf>>;

pub(super) fn worksheet_index(folder: &Path) -> Result<WorksheetIndex, IrError> {
    let mut index = WorksheetIndex::new();
    for path in children(folder)? {
        let Some((id, _)) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.split_once('.'))
        else {
            continue;
        };
        if page_id(id)
            && path
                .extension()
                .is_some_and(|ext| ext == "txt" || ext == "md" || ext == "json")
        {
            index.entry(id.to_owned()).or_default().push(path);
        }
    }
    Ok(index)
}

pub(super) fn font_files(root: &Path, doc: &ComicDocument) -> Result<BTreeSet<PathBuf>, IrError> {
    let mut fonts = BTreeSet::new();
    let Some(bindings) = doc.meta.get("lettering_fonts") else {
        return Ok(fonts);
    };
    let bindings = bindings
        .as_object()
        .ok_or_else(|| bad("invalid_font", "expected lettering_fonts bindings"))?;
    for (alias, binding) in bindings {
        let invalid = || {
            bad(
                "invalid_font",
                format!("{alias}: expected a portable font with its pinned digest"),
            )
        };
        let path = Path::new(binding["path"].as_str().ok_or_else(invalid)?);
        let hash = binding["sha256"]
            .as_str()
            .filter(|hash| valid_digest(hash))
            .ok_or_else(invalid)?;
        if path.is_absolute() || !textcore_rs::lettering::valid_font_alias(alias) {
            return Err(invalid());
        }
        let path = owned(root, path)?;
        if digest(&path)?.as_deref() != Some(hash) {
            return Err(invalid());
        }
        fonts.insert(path);
    }
    Ok(fonts)
}

fn insert_bound(
    files: &mut BTreeSet<PathBuf>,
    path: PathBuf,
    hash: Option<&str>,
    size: (u32, u32),
) -> Result<(), IrError> {
    if hash.is_none_or(|sha| !valid_digest(sha)) || digest(&path)?.as_deref() != hash {
        return Err(bad("asset_digest", path.display().to_string()));
    }
    if dimensions(&path, None)? != size {
        return Err(bad("asset_dimensions", path.display().to_string()));
    }
    files.insert(path);
    Ok(())
}

fn reviewed_files(
    root: &Path,
    page: &PageRecord,
    files: &mut BTreeSet<PathBuf>,
) -> Result<(), IrError> {
    let invalid = || {
        bad(
            "unsafe_asset",
            format!("{}: invalid cleanup or review evidence", page.id),
        )
    };
    let size = (page.width, page.height);
    if let Some(cleanup) = page.extra.get("cleanup_editions") {
        for (edition, snapshot) in cleanup.as_object().ok_or_else(invalid)? {
            if !matches!(edition.as_str(), "balloons" | "all-lettering")
                || snapshot["edition"] != *edition
            {
                return Err(invalid());
            }
            for (file, hash) in [("image", "image_sha256"), ("mask", "mask_sha256")] {
                let path = page_artifact(
                    root,
                    snapshot[file].as_str().ok_or_else(invalid)?,
                    &["clean", "cleaned"],
                    &page.id,
                    None,
                )?;
                insert_bound(files, path, snapshot[hash].as_str(), size)?;
            }
        }
    }
    for region in &page.regions {
        let id = &region.id;
        for (key, folder, bounds_field) in [
            ("reviewed_ink", "reviewed-masks", "bounds"),
            ("reviewed_keep", "reviewed-keeps", "text_bounds"),
            ("reviewed_external_ink", "reviewed-external-ink", "bounds"),
        ] {
            let Some(review) = region.extra.get(key) else {
                continue;
            };
            let bounds: [u32; 4] = serde_json::from_value(review[bounds_field].clone())?;
            let [x, y, w, h] = bounds;
            if w == 0
                || h == 0
                || x.checked_add(w).is_none_or(|right| right > size.0)
                || y.checked_add(h).is_none_or(|bottom| bottom > size.1)
                || (key != "reviewed_ink" && review["source_sha256"] != page.sha256)
                || (key == "reviewed_external_ink" && review["region_id"] != *id)
                || (key == "reviewed_keep"
                    && !page.regions.iter().any(|gloss| {
                        review["gloss_id"] == gloss.id
                            && review["ink_sha256"].as_str().is_some_and(valid_digest)
                            && gloss
                                .extra
                                .get("reviewed_ink")
                                .and_then(|proof| proof.get("sha256"))
                                == review.get("ink_sha256")
                    }))
            {
                return Err(invalid());
            }
            let path = format!("{folder}/{id}.png");
            if review["path"] != path {
                return Err(invalid());
            }
            insert_bound(
                files,
                owned(root, Path::new(&path))?,
                review["sha256"].as_str(),
                (w, h),
            )?;
            if key == "reviewed_external_ink"
                && let Some(background) = review.get("background").filter(|value| !value.is_null())
            {
                let path = format!("{folder}/{id}-background.png");
                if background["path"] != path {
                    return Err(invalid());
                }
                insert_bound(
                    files,
                    owned(root, Path::new(&path))?,
                    background["sha256"].as_str(),
                    (w, h),
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn asset_snapshot(root: &Path, doc: &ComicDocument) -> Result<AssetSnapshot, IrError> {
    let worksheets = worksheet_index(&folder(root, doc)?)?;
    let mut files = font_files(root, doc)?;
    files.insert(owned(root, Path::new("glossary.json"))?);
    for page in &doc.pages {
        check_page(page)?;
        for path in page_files(root, page, &worksheets, true)? {
            if !files.insert(path.clone()) {
                return Err(bad("overlapping_assets", path.display().to_string()));
            }
        }
    }
    files
        .into_iter()
        .map(|path| Ok((rel(root, &path)?, digest(&path)?)))
        .collect()
}
