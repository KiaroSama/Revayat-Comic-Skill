use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use image::DynamicImage;
use revayat_ir::{ComicDocument, PageRecord, stages};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    ExportPage, IoError,
    fsutil::{file_digest, workspace_asset},
    geometry::pdf_points,
    images::{
        count_changed_outside_mask, load_image, load_source_image, same_sample_depth_and_alpha,
    },
    inputs::MAX_PAGE_PIXELS,
    invalid,
};

const KEY: &str = "cleanup_editions";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupEdition {
    Balloons,
    AllLettering,
}

impl CleanupEdition {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Balloons => "balloons",
            Self::AllLettering => "all-lettering",
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Snapshot {
    edition: CleanupEdition,
    image: String,
    image_sha256: String,
    mask: String,
    mask_sha256: String,
    input: String,
}

pub(crate) struct SelectedCleanupPage {
    pub page: ExportPage,
    pub image_sha256: String,
    pub assets: BTreeMap<PathBuf, String>,
}

fn input_revision(
    root: &Path,
    doc: &ComicDocument,
    page: &PageRecord,
) -> Result<(String, BTreeMap<PathBuf, String>), IoError> {
    let cleanup = stages::page_revision(doc, "clean", page, None)?;
    let text = stages::facet_revision(page, "text")?;
    let masks = page
        .extra
        .get("mask")
        .and_then(Value::as_str)
        .into_iter()
        .chain(
            page.regions
                .iter()
                .filter_map(|region| region.mask.as_deref()),
        )
        .map(|name| {
            let path = workspace_asset(root, Path::new(name))?;
            let sha256 = file_digest(&path)?;
            Ok((path, sha256))
        })
        .collect::<Result<Vec<_>, IoError>>()?;
    let hashes = masks.iter().map(|(_, hash)| hash).collect::<Vec<_>>();
    let inputs = json!([cleanup, text, page.extra.get("pdf_points"), hashes]);
    let revision = revayat_ir::ir::sha256_bytes(&serde_json::to_vec(&inputs)?);
    Ok((revision, masks.into_iter().collect()))
}

pub fn clear(page: &mut PageRecord) {
    page.extra.remove(KEY);
}

pub fn capture(
    root: &Path,
    page: &mut PageRecord,
    edition: CleanupEdition,
    image: String,
    mask: String,
) -> Result<(), IoError> {
    let current_image = workspace_asset(root, Path::new(&image))?;
    let current_mask = workspace_asset(root, Path::new(&mask))?;
    let snapshot = Snapshot {
        edition,
        image_sha256: file_digest(&current_image)?,
        mask_sha256: file_digest(&current_mask)?,
        image,
        mask,
        input: String::new(),
    };
    let records = page
        .extra
        .entry(KEY.to_owned())
        .or_insert_with(|| Value::Object(Default::default()));
    records[edition.key()] = serde_json::to_value(snapshot)?;
    Ok(())
}

pub fn seal(root: &Path, doc: &mut ComicDocument) -> Result<(), IoError> {
    let revisions = doc
        .pages
        .iter()
        .map(|page| input_revision(root, doc, page).map(|(revision, _)| revision))
        .collect::<Result<Vec<_>, _>>()?;
    for (page, revision) in doc.pages.iter_mut().zip(revisions) {
        if let Some(records) = page.extra.get_mut(KEY).and_then(Value::as_object_mut) {
            for record in records.values_mut() {
                record["input"] = Value::String(revision.clone());
            }
        }
    }
    Ok(())
}

pub(crate) fn selected_page(
    root: &Path,
    doc: &ComicDocument,
    page: &PageRecord,
    edition: CleanupEdition,
) -> Result<SelectedCleanupPage, IoError> {
    let missing = || {
        invalid(format!(
            "Page {} has no current {} cleanup snapshot; run clean with --capture-editions",
            page.id,
            edition.key()
        ))
    };
    let record = page
        .extra
        .get(KEY)
        .and_then(|records| records.get(edition.key()))
        .ok_or_else(missing)?;
    let snapshot: Snapshot = serde_json::from_value(record.clone())?;
    let (revision, mut assets) = input_revision(root, doc, page)?;
    if page.id.is_empty() || snapshot.edition != edition || snapshot.input != revision {
        return Err(missing());
    }
    let original_path = workspace_asset(root, Path::new(&page.image))?;
    let source = workspace_asset(root, Path::new(&snapshot.image))?;
    let mask_path = workspace_asset(root, Path::new(&snapshot.mask))?;
    if file_digest(&original_path)? != page.sha256
        || file_digest(&source)? != snapshot.image_sha256
        || file_digest(&mask_path)? != snapshot.mask_sha256
    {
        return Err(invalid(format!("Cleanup evidence changed for {}", page.id)));
    }
    let original = load_source_image(&original_path, MAX_PAGE_PIXELS, page)?;
    let cleaned = load_image(&source, MAX_PAGE_PIXELS)?;
    let DynamicImage::ImageLuma8(mask) = load_image(&mask_path, MAX_PAGE_PIXELS)? else {
        return Err(invalid(format!("Invalid cleanup mask for {}", page.id)));
    };
    if (original.width(), original.height()) != (page.width, page.height)
        || !same_sample_depth_and_alpha(&original, &cleaned)?
        || count_changed_outside_mask(&original, &cleaned, &mask)? != 0
    {
        return Err(invalid(format!(
            "Cleanup changed page geometry or unmasked artwork for {}",
            page.id
        )));
    }
    let paper = page
        .extra
        .get("pdf_points")
        .map(|points| pdf_points(&json!({"pdf_points": points})))
        .transpose()?;
    assets.insert(original_path, page.sha256.clone());
    assets.insert(source.clone(), snapshot.image_sha256.clone());
    assets.insert(mask_path, snapshot.mask_sha256);
    Ok(SelectedCleanupPage {
        page: ExportPage {
            source,
            id: Some(page.id.clone()),
            paper,
            expected_size: Some([page.width, page.height]),
        },
        image_sha256: snapshot.image_sha256,
        assets,
    })
}
