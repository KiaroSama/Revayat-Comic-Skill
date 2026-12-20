use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
};

use revayat_ir::{
    IrError, PageRecord, certify, ir, journal,
    regions::{self, Artifact, RegionState},
    stages, workspace,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    IoError,
    cleanup_editions::{self, CleanupEdition},
    fsutil::{
        CHAPTER_LIMIT, canonical_destination, file_digest, overlaps, parent, read_file,
        workspace_asset,
    },
    geometry::pdf_points,
    invalid,
    writers::{export_cbz, export_directory, export_pdf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Cbz,
    Pdf,
    Dir,
}

impl ExportFormat {
    pub fn from_destination(out: &Path) -> Self {
        match out
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "cbz" | "zip" => Self::Cbz,
            "pdf" => Self::Pdf,
            _ => Self::Dir,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub title: String,
    pub chapter: String,
    pub target_language: String,
    pub reading_direction: String,
    pub tool: String,
    pub quality: u8,
    pub draft: bool,
    pub cleanup_edition: Option<CleanupEdition>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            chapter: String::new(),
            target_language: "fa".into(),
            reading_direction: "rtl".into(),
            tool: "revayat-comic".into(),
            quality: 0,
            draft: false,
            cleanup_edition: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportPage {
    pub source: PathBuf,
    pub id: Option<String>,
    pub paper: Option<[f64; 2]>,
    pub expected_size: Option<[u32; 2]>,
}

impl ExportPage {
    pub fn new(source: impl Into<PathBuf>) -> Self {
        Self {
            source: source.into(),
            id: None,
            paper: None,
            expected_size: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestPage {
    pub page: String,
    pub name: String,
    pub sha256: String,
    pub pixels: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_pixels: Option<String>,
    pub appearance: String,
    pub width: u32,
    pub height: u32,
    pub lossy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf_points: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportReport {
    pub format: ExportFormat,
    pub path: PathBuf,
    pub pages: usize,
    pub draft: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup_edition: Option<CleanupEdition>,
    pub manifest: Vec<ManifestPage>,
    pub package_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comic_info_sha256: Option<String>,
    #[serde(default)]
    pub unrendered_pages: Vec<String>,
}

fn remember_input(
    inputs: &mut BTreeMap<PathBuf, String>,
    path: &Path,
    digest: &str,
) -> Result<(), IoError> {
    if let Some(saved) = inputs.insert(path.to_owned(), digest.to_owned())
        && saved != digest
    {
        return Err(invalid(format!("{} changed during export", path.display())));
    }
    Ok(())
}

fn read_page(
    root: &Path,
    page: &PageRecord,
    policy: &str,
    draft: bool,
    inputs: &mut BTreeMap<PathBuf, String>,
) -> Result<(ExportPage, bool), IoError> {
    let id = &page.id;
    if id.is_empty() {
        return Err(invalid("Page is missing an ID"));
    }
    if page.image.is_empty() {
        return Err(invalid("Page is missing its immutable source"));
    }
    let original = workspace_asset(root, Path::new(&page.image))?;
    if file_digest(&original)? != page.sha256 {
        return Err(invalid(format!("Immutable source changed for {id}")));
    }
    // The selected page can be the original. Never replace its recorded hash
    // with a new reading of the file after rendering.
    remember_input(inputs, &original, &page.sha256)?;
    if ir::display_dimensions(&original, Some(page))? != (page.width, page.height) {
        return Err(invalid(format!("Source page dimensions changed for {id}")));
    }
    let mut reviewed = true;
    for region in &page.regions {
        reviewed &= regions::region_state(region, policy)? != RegionState::Pending;
    }
    let mut source = original;
    let mut shipped = Artifact::Original;
    for (artifact, path) in [
        (Artifact::Rendered, page.rendered.as_deref()),
        (Artifact::Cleaned, page.cleaned.as_deref()),
    ]
    .into_iter()
    .filter_map(|(artifact, path)| path.map(|path| (artifact, path)))
    {
        match workspace_asset(root, Path::new(path)) {
            Ok(path) => {
                remember_input(inputs, &path, &file_digest(&path)?)?;
                source = path;
                shipped = artifact;
                break;
            }
            Err(IoError::File(e)) if draft && e.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    let pending = shipped < regions::required_artifact(page, policy) || !reviewed;
    if pending && !draft {
        return Err(invalid(format!(
            "{id} does not pass publication preflight; finish its edits or export a draft"
        )));
    }
    if page.width == 0 || page.height == 0 {
        return Err(invalid("Invalid page pixel dimensions"));
    }
    let paper = page
        .extra
        .get("pdf_points")
        .map(|points| pdf_points(&json!({"pdf_points": points})))
        .transpose()?;
    Ok((
        ExportPage {
            source,
            id: Some(id.into()),
            paper,
            expected_size: Some([page.width, page.height]),
        },
        pending,
    ))
}

fn refuse_collisions(
    doc: &Value,
    requested: &Path,
    doc_path: &Path,
    target: &Path,
    format: ExportFormat,
) -> Result<(), IoError> {
    let root = parent(doc_path);
    crate::fsutil::protect_worksheet_folder(doc, doc_path, requested, target)?;
    let work_folders = [
        "pages",
        "clean",
        "cleaned",
        "rendered",
        "final",
        "masks",
        "sheets",
        "crops",
        "worksheets",
    ];
    let built_in_collision = target == root
        || work_folders
            .into_iter()
            .any(|dir| target.starts_with(root.join(dir)));
    let publication_metadata = [
        journal::path_for(doc_path)?,
        workspace::suffix(doc_path, journal::PROGRESS_SUFFIX)?,
        root.join(".revayat-lock"),
    ];
    let dependencies = std::iter::once(fs::canonicalize(doc_path)?).chain(
        doc["source"]["path"]
            .as_str()
            .and_then(|source| canonical_destination(Path::new(source)).ok()),
    );
    if built_in_collision
        || publication_metadata
            .iter()
            .any(|path| overlaps(target, path))
        || dependencies.into_iter().any(|source| {
            source == target
                || (format == ExportFormat::Dir && source.starts_with(target))
                || (source.is_dir() && target.starts_with(&source))
        })
    {
        return Err(invalid("Export overlaps the source or workspace assets"));
    }
    Ok(())
}

fn ensure_distinct_outputs(
    comic: &Path,
    format: ExportFormat,
    review: &Path,
) -> Result<(), IoError> {
    if comic.starts_with(review) || (format != ExportFormat::Dir && review.starts_with(comic)) {
        return Err(invalid("Comic and review destinations overlap"));
    }
    for suffix in [".revayat-part", ".revayat-kept", ".revayat-claim"] {
        if review.starts_with(workspace::suffix(comic, suffix)?)
            || comic.starts_with(workspace::suffix(review, suffix)?)
        {
            return Err(invalid(
                "An output overlaps transaction staging or recovery data",
            ));
        }
    }
    Ok(())
}

fn protect_recorded_inputs(
    target: &Path,
    inputs: &BTreeMap<PathBuf, String>,
) -> Result<(), IoError> {
    let reserved = [
        target.to_owned(),
        workspace::suffix(target, ".revayat-part")?,
        workspace::suffix(target, ".revayat-kept")?,
        workspace::suffix(target, ".revayat-claim")?,
    ];
    for path in reserved {
        let path = canonical_destination(&path)?;
        if inputs.keys().any(|input| overlaps(input, &path)) {
            return Err(invalid("Export overlaps a recorded page input"));
        }
    }
    Ok(())
}

fn require_claims(
    workspace: &workspace::Claim,
    comic: &workspace::Claim,
    review: Option<&workspace::Claim>,
) -> Result<(), IoError> {
    if !workspace.owns() || !comic.owns() || review.is_some_and(|claim| !claim.owns()) {
        return Err(invalid(
            "Workspace or destination ownership changed during export",
        ));
    }
    Ok(())
}

pub fn export_document(
    doc_path: &Path,
    out: &Path,
    format: Option<ExportFormat>,
    options: &ExportOptions,
) -> Result<ExportReport, IoError> {
    export_document_with_preflight(doc_path, out, format, options, |_| Ok(()))
}

/// Run application QA under the same workspace claim as publication.
///
/// The compatibility `export_document` API retains artifact-level certification.
/// Applications with image/linguistic QA should supply it here; drafts explicitly
/// skip application QA and are labelled as drafts by the existing writers.
pub fn export_document_with_preflight(
    doc_path: &Path,
    out: &Path,
    format: Option<ExportFormat>,
    options: &ExportOptions,
    preflight: impl FnOnce(&Path) -> Result<(), IoError>,
) -> Result<ExportReport, IoError> {
    export_document_with_review(doc_path, out, format, options, None, preflight)
        .map(|(comic, _)| comic)
}

/// Publish the optional bilingual review and comic as one recoverable generation.
pub fn export_document_with_review(
    requested_chapter: &Path,
    out: &Path,
    format: Option<ExportFormat>,
    options: &ExportOptions,
    review_out: Option<&Path>,
    preflight: impl FnOnce(&Path) -> Result<(), IoError>,
) -> Result<(ExportReport, Option<crate::ReviewReport>), IoError> {
    let doc_path = fs::canonicalize(requested_chapter)?;
    let doc_path = doc_path.as_path();
    let root = parent(doc_path);
    let lock = workspace::workspace_lock(root, "export")?;
    recover_pending_claimed(doc_path, &lock)?;
    let cleanup = options.cleanup_edition;
    let raw = read_file(doc_path, CHAPTER_LIMIT)?;
    let generation = crate::fsutil::digest(&raw);
    let mut typed = ir::decode_doc(&raw)?;
    let doc: Value = serde_json::from_slice(&raw)?;
    let format = format.unwrap_or_else(|| ExportFormat::from_destination(out));
    if cleanup.is_some()
        && (format != ExportFormat::Pdf
            || ExportFormat::from_destination(out) != ExportFormat::Pdf
            || options.quality != 0
            || options.draft
            || review_out.is_some())
    {
        return Err(invalid(
            "Cleanup editions require a lossless PDF destination",
        ));
    }
    let meta = doc["meta"]
        .as_object()
        .ok_or_else(|| invalid("Chapter is missing metadata"))?;
    let policy = ir::validate_sfx_policy(meta.get("sfx_policy"))?;
    crate::package::check_source_count(&doc, typed.pages.len())?;
    let mut resolved = options.clone();
    if cleanup.is_none()
        && !resolved.draft
        && let Some(finding) = certify::certify_publication(root, &typed)?.first()
    {
        return Err(invalid(format!(
            "{}: {}: {}",
            finding.page, finding.code, finding.detail
        )));
    }
    for (key, target) in [
        ("title", &mut resolved.title),
        ("chapter", &mut resolved.chapter),
        ("target_language", &mut resolved.target_language),
        ("reading_direction", &mut resolved.reading_direction),
        ("tool", &mut resolved.tool),
    ] {
        if let Some(text) = meta.get(key).and_then(Value::as_str) {
            *target = text.to_owned();
        }
    }
    let mut pages = Vec::new();
    let mut unrendered = Vec::new();
    let mut cleanup_digests = Vec::new();
    let mut inputs = BTreeMap::new();
    let entries = doc["pages"]
        .as_array()
        .ok_or_else(|| invalid("Chapter is missing its page list"))?;
    for (index, (raw_page, page)) in entries.iter().zip(&typed.pages).enumerate() {
        if raw_page["index"].as_u64() != Some(index as u64) {
            return Err(invalid("Chapter page indices are not ordered"));
        }
        if !raw_page["regions"].is_array() {
            return Err(invalid("Page is missing its region list"));
        }
        let page = if let Some(edition) = cleanup {
            let selected = cleanup_editions::selected_page(root, &typed, page, edition)?;
            cleanup_digests.push(selected.image_sha256);
            for (path, digest) in selected.assets {
                remember_input(&mut inputs, &path, &digest)?;
            }
            selected.page
        } else {
            let (page, pending) = read_page(root, page, policy, resolved.draft, &mut inputs)?;
            if pending && let Some(id) = &page.id {
                unrendered.push(id.clone());
            }
            page
        };
        pages.push(page);
    }
    let verify_chapter = || -> Result<(), IoError> {
        if !lock.owns()
            || fs::canonicalize(requested_chapter)? != doc_path
            || file_digest(doc_path)? != generation
        {
            return Err(invalid(
                "Chapter or workspace ownership changed during export",
            ));
        }
        Ok(())
    };
    if cleanup.is_none() && !options.draft {
        preflight(doc_path)?;
    }
    verify_chapter()?;
    if out
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_symlink())
    {
        return Err(invalid("Refusing to overwrite an output symlink"));
    }
    let dest = canonical_destination(out)?;
    refuse_collisions(&doc, requested_chapter, doc_path, &dest, format)?;
    protect_recorded_inputs(&dest, &inputs)?;
    let writer = match format {
        ExportFormat::Cbz => export_cbz,
        ExportFormat::Pdf => export_pdf,
        ExportFormat::Dir => export_directory,
    };
    let old = &doc["stages"]["export"];
    let key = dest
        .to_str()
        .ok_or_else(|| invalid("Export path is not UTF-8"))?;
    let prior = old["editions"].get(key).or_else(|| {
        let previous_path = old["path"].as_str()?;
        (canonical_destination(Path::new(previous_path))
            .ok()
            .as_ref()
            == Some(&dest))
        .then_some(old)
    });
    if let Some(prior) = prior
        && prior["cleanup_edition"] != serde_json::to_value(cleanup)?
    {
        return Err(invalid("Export destination belongs to another edition"));
    }
    let review_target = review_out
        .map(|path| {
            crate::reviewdocx::validate_destination(doc_path, requested_chapter, &doc, path)
        })
        .transpose()?;
    if let Some(target) = &review_target {
        ensure_distinct_outputs(&dest, format, target)?;
        protect_recorded_inputs(target, &inputs)?;
    }
    let verify_destinations = || -> Result<(), IoError> {
        if canonical_destination(out)? != dest
            || out
                .symlink_metadata()
                .is_ok_and(|meta| meta.file_type().is_symlink())
            || match (review_out, &review_target) {
                (Some(requested), Some(target)) => {
                    canonical_destination(requested)? != *target
                        || requested
                            .symlink_metadata()
                            .is_ok_and(|meta| meta.file_type().is_symlink())
                }
                _ => false,
            }
        {
            return Err(invalid("An export destination changed during staging"));
        }
        Ok(())
    };
    let mut claim = workspace::destination_claim(&dest, doc_path)?;
    let mut review_claim = review_target
        .as_deref()
        .map(|target| workspace::destination_claim(target, doc_path))
        .transpose()?;
    let review_stage = review_target
        .as_deref()
        .map(|p| workspace::suffix(p, ".revayat-part"))
        .transpose()?;
    let mut review_report = None;
    let mut staged_review = false;

    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| invalid("Export needs a UTF-8 filename"))?;
    let stage = dest.with_file_name(format!("{name}.revayat-part"));
    if format == ExportFormat::Dir {
        fs::create_dir(&stage)?;
    } else {
        File::options().write(true).create_new(true).open(&stage)?;
    }
    let prepared = (|| -> Result<(ExportReport, journal::Journal, Vec<u8>), IoError> {
        claim.remember_staging(&stage)?;
        let mut report = writer(&pages, &stage, &resolved)?;
        if cleanup.is_some() {
            if report.manifest.len() != cleanup_digests.len()
                || report
                    .manifest
                    .iter()
                    .zip(&cleanup_digests)
                    .any(|(row, expected)| &row.sha256 != expected)
            {
                return Err(invalid("A cleanup page changed during export"));
            }
            crate::package::verify_pdf(&stage, &report.manifest)?;
        } else if resolved.quality == 0
            && report
                .manifest
                .iter()
                .zip(&pages)
                .any(|(row, page)| inputs.get(&page.source) != Some(&row.sha256))
        {
            // Compare the bytes the writer read even if another process has
            // already restored the previous source on disk.
            return Err(invalid("A page changed while the export was being written"));
        }
        report.path = out.to_path_buf();
        report.unrendered_pages = unrendered;
        let mut published = BTreeMap::new();
        if format == ExportFormat::Dir {
            for row in &report.manifest {
                published.insert(row.name.clone(), row.sha256.clone());
            }
            published.insert(
                "ComicInfo.xml".into(),
                file_digest(&stage.join("ComicInfo.xml"))?,
            );
        } else {
            let hash = report
                .package_sha256
                .as_ref()
                .ok_or_else(|| invalid("Export package digest is missing"))?;
            published.insert(name.to_owned(), hash.clone());
        }
        let result = serde_json::to_value(&report)?;
        let mut stamp = result
            .as_object()
            .cloned()
            .ok_or_else(|| invalid("Invalid export result"))?;
        let mut editions = old["editions"].as_object().cloned().unwrap_or_default();
        if editions.is_empty()
            && old["manifest"].is_array()
            && let Some(path) = old["path"].as_str()
        {
            let path = canonical_destination(Path::new(path))?;
            if let Some(path) = path.to_str() {
                editions.insert(path.to_owned(), old.clone());
            }
        }
        editions.insert(key.to_owned(), result.clone());
        stamp.insert("editions".into(), Value::Object(editions));
        let options =
            json!({"format": format, "quality": resolved.quality, "draft": resolved.draft});
        stages::stamp_stage(&mut typed, "export", stamp, Some(options.clone()), None)?;
        let chapter_bytes = ir::json_bytes(&typed)?;
        if chapter_bytes.len() as u64 > CHAPTER_LIMIT {
            return Err(invalid(
                "The resulting chapter exceeds the encoded-byte limit",
            ));
        }
        let mut result = result;
        if let (Some(target), Some(staged), Some(claim)) =
            (&review_target, &review_stage, &mut review_claim)
        {
            claim.remember_staging(staged)?;
            let mut review = crate::reviewdocx::stage_review(&chapter_bytes, target, staged)?;
            staged_review = true;
            if let Some(requested) = review_out {
                review.path = requested.to_owned();
            }
            if file_digest(staged)? != review.sha256 {
                return Err(invalid("Review companion changed during export"));
            }
            published.insert(journal::REVIEW_ENTRY.into(), review.sha256.clone());
            review_report = Some(review);
            result["review_destination"] = serde_json::to_value(target)?;
        }
        verify_chapter()?;
        verify_destinations()?;
        require_claims(&lock, &claim, review_claim.as_ref())?;
        let record = journal::write_for_bytes(
            doc_path,
            &dest,
            published,
            result,
            options,
            (&generation, &typed, &chapter_bytes),
            inputs,
        )?;
        Ok((report, record, chapter_bytes))
    })();
    let (report, mut record, chapter_bytes) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            if journal::read(doc_path)?.is_none() {
                if staged_review
                    && let Some(staged) = &review_stage
                    && review_claim.as_ref().is_some_and(workspace::Claim::owns)
                {
                    fs::remove_file(staged)?;
                }
                if claim.owns() {
                    if format == ExportFormat::Dir {
                        fs::remove_dir_all(stage)?;
                    } else {
                        fs::remove_file(stage)?;
                    }
                }
            }
            return Err(error);
        }
    };
    // Once the journal exists, a new owner needs the stages and backups intact.
    require_claims(&lock, &claim, review_claim.as_ref())?;
    let promoted = verify_destinations()
        .and_then(|()| journal::promote(doc_path, &mut record).map_err(IoError::from));
    require_claims(&lock, &claim, review_claim.as_ref())?;
    let committed = promoted
        .and_then(|()| commit_document(doc_path, &record, &chapter_bytes).map_err(IoError::from));
    require_claims(&lock, &claim, review_claim.as_ref())?;
    if let Err(error) = committed {
        if ir::sha256_file(doc_path).is_ok_and(|hash| hash == record.document) {
            journal::rollback(doc_path, &mut record)?;
            journal::finish(doc_path, &record, false)?;
        }
        return Err(error);
    }
    journal::finish(doc_path, &record, true)?;
    Ok((report, review_report))
}

fn commit_document(
    doc_path: &Path,
    record: &journal::Journal,
    bytes: &[u8],
) -> Result<(), IrError> {
    let current = ir::sha256_file(doc_path)?;
    if current == record.document_after {
        return Ok(());
    }
    if current != record.document {
        return Err(IrError::refused(
            "transaction_conflict",
            "chapter changed before committing export metadata; the journal and backups were preserved",
        ));
    }
    ir::write_bytes(doc_path, bytes)
}

pub fn reconcile_pending(doc_path: &Path) -> Result<bool, IoError> {
    let doc_path = fs::canonicalize(doc_path)?;
    let lock = workspace::workspace_lock(parent(&doc_path), "export recovery")?;
    recover_pending_claimed(&doc_path, &lock)
}

fn recover_pending_claimed(doc_path: &Path, lock: &workspace::Claim) -> Result<bool, IoError> {
    let Some(mut record) = journal::read(doc_path)? else {
        return Ok(false);
    };
    journal::validate(&record)?;
    let claim = workspace::destination_claim(&record.destination, doc_path)?;
    let review_claim = record
        .review_destination()
        .map(|target| workspace::destination_claim(target, doc_path))
        .transpose()?;
    require_claims(lock, &claim, review_claim.as_ref())?;
    if matches!(
        journal::resume(doc_path, &mut record)?,
        journal::Recovery::Published
    ) {
        if file_digest(doc_path)? != record.document_after {
            let mut document = ir::decode_doc(&read_file(doc_path, CHAPTER_LIMIT)?)?;
            document
                .stages
                .insert("export".into(), record.export_stamp.clone());
            let mut bytes = ir::json_bytes(&document)?;
            if crate::fsutil::digest(&bytes) != record.document_after {
                stages::normalize_stage_metadata(&mut document);
                bytes = ir::json_bytes(&document)?;
            }
            if crate::fsutil::digest(&bytes) != record.document_after {
                return Err(invalid(
                    "Recovered export metadata differs from the pending journal",
                ));
            }
            require_claims(lock, &claim, review_claim.as_ref())?;
            commit_document(doc_path, &record, &bytes)?;
        }
        require_claims(lock, &claim, review_claim.as_ref())?;
        journal::finish(doc_path, &record, true)?;
    }
    Ok(true)
}
