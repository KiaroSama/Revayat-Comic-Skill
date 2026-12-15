use std::{
    ffi::OsStr,
    fs,
    io::{ErrorKind, Read, Seek},
    path::Path,
};

use revayat_ir::{ir, journal, workspace};
use serde_json::Value;
use tempfile::NamedTempFile;

use super::{ReviewReport, render_snapshot};
use crate::{
    IoError,
    fsutil::{
        canonical_destination, digest, parent, protect_worksheet_folder, protect_worksheet_root,
        read_file,
    },
    invalid,
};

const CHAPTER_LIMIT: u64 = 64 << 20;

fn validate_output(out: &Path) -> Result<(), IoError> {
    if !out
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|e| e.eq_ignore_ascii_case("docx"))
    {
        return Err(invalid("Review destination must have the .docx extension"));
    }
    if out
        .symlink_metadata()
        .is_ok_and(|md| md.file_type().is_symlink())
    {
        return Err(invalid("Refusing to replace a review symlink"));
    }
    if out.is_dir() {
        return Err(invalid("Review output is a directory"));
    }
    Ok(())
}

fn validate_sources(doc: &Value, target: &Path) -> Result<(), IoError> {
    if let Some(pages) = doc["pages"].as_array() {
        for page in pages {
            crate::images::validate_scan_fields(page)?;
        }
    }
    if let Some(source) = doc["source"]["path"].as_str()
        && let Ok(source) = canonical_destination(Path::new(source))
        && (target == source.as_path() || (source.is_dir() && target.starts_with(source)))
    {
        return Err(invalid("Review export overlaps the source"));
    }
    Ok(())
}

pub(crate) fn validate_destination(
    doc_path: &Path,
    requested: &Path,
    doc: &Value,
    out: &Path,
) -> Result<std::path::PathBuf, IoError> {
    validate_output(out)?;
    let root = fs::canonicalize(parent(doc_path))?;
    let target = canonical_destination(out)?;
    if target == fs::canonicalize(doc_path)?
        || [
            "pages",
            "crops",
            "sheets",
            "masks",
            "clean",
            "cleaned",
            "rendered",
            "final",
            "worksheets",
        ]
        .into_iter()
        .any(|part| target.starts_with(root.join(part)))
    {
        return Err(invalid("Review export overlaps workspace assets"));
    }
    revayat_ir::ir::validate_doc_schema(doc).map_err(|_| invalid("Unsupported chapter schema"))?;
    protect_worksheet_folder(doc, doc_path, requested, &target)?;
    validate_sources(doc, &target)?;
    Ok(target)
}

struct PreparedReview {
    file: NamedTempFile,
    report: ReviewReport,
}

impl PreparedReview {
    fn render(doc: &Value, target: &Path, snapshot_sha256: String) -> Result<Self, IoError> {
        let dir = parent(target);
        fs::create_dir_all(dir)?;
        let mut file = NamedTempFile::new_in(dir)?;
        let (pages, regions) = render_snapshot(doc, file.as_file_mut(), &snapshot_sha256)?;
        file.as_file().sync_all()?;
        file.as_file_mut().rewind()?;
        let sha256 = ir::sha256_reader(file.as_file_mut())?;
        Ok(Self {
            file,
            report: ReviewReport {
                path: target.to_owned(),
                pages,
                regions,
                snapshot_sha256,
                sha256,
                review_only: true,
            },
        })
    }

    fn publish(self, destination: &Path) -> Result<ReviewReport, IoError> {
        // This is the final create-only operation, even if an editor saved while rendering.
        self.file.persist_noclobber(destination).map_err(|error| {
            if error.error.kind() == ErrorKind::AlreadyExists {
                invalid("Review output already exists. Choose a new filename")
            } else {
                IoError::File(error.error)
            }
        })?;
        Ok(self.report)
    }
}

/// For a chapter-relative worksheet setting, use [`export_review_document`].
pub fn export_review_docx(doc: &Value, out: &Path) -> Result<ReviewReport, IoError> {
    validate_output(out)?;
    let target = canonical_destination(out)?;
    if let Some(folder) =
        revayat_ir::worksheet_paths::explicit_folder(doc["meta"]["worksheets"].as_str())
    {
        if !folder.is_absolute() {
            return Err(invalid(
                "Relative worksheet folders require export_review_document with a chapter path",
            ));
        }
        protect_worksheet_root(&folder, &target)?;
    }
    validate_sources(doc, &target)?;
    PreparedReview::render(doc, out, digest(&serde_json::to_vec(doc)?))?.publish(out)
}

fn check_pending(chapter: &Path) -> Result<(), IoError> {
    match fs::symlink_metadata(journal::path_for(chapter)?) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => Err(invalid(
            "Finish the pending comic export before exporting a review",
        )),
    }
}

fn verify_snapshot(
    chapter: &Path,
    prepared: &PreparedReview,
    target: &Path,
    reader: &workspace::Claim,
    writer: &workspace::Claim,
) -> Result<(), IoError> {
    let current = fs::File::open(chapter)?.take(CHAPTER_LIMIT + 1);
    if ir::sha256_reader(current)? != prepared.report.snapshot_sha256 {
        return Err(invalid("Chapter changed during review export"));
    }
    check_pending(chapter)?;
    if !reader.owns() || !writer.owns() || canonical_destination(&prepared.report.path)? != target {
        return Err(invalid("Review destination or claim changed during export"));
    }
    Ok(())
}

pub fn export_review_document(doc_path: &Path, out: &Path) -> Result<ReviewReport, IoError> {
    let chapter = fs::canonicalize(doc_path)?;
    let reader = workspace::workspace_lock(parent(&chapter), "review-docx")?;
    check_pending(&chapter)?;
    let payload = read_file(&chapter, CHAPTER_LIMIT)?;
    let doc: Value = serde_json::from_slice(&payload)?;
    let target = validate_destination(&chapter, doc_path, &doc, out)?;
    let writer = workspace::destination_claim(&target, &chapter)?;
    let mut prepared = PreparedReview::render(&doc, &target, digest(&payload))?;
    prepared.report.path = out.to_owned();
    if fs::canonicalize(doc_path)? != chapter {
        return Err(invalid("Chapter path changed during review export"));
    }
    verify_snapshot(&chapter, &prepared, &target, &reader, &writer)?;
    prepared.publish(&target)
}

pub(crate) fn stage_review(
    snapshot: &[u8],
    target: &Path,
    staged: &Path,
) -> Result<ReviewReport, IoError> {
    // The journal owns replacement of the final paired output. Only create its stage here.
    PreparedReview::render(&serde_json::from_slice(snapshot)?, target, digest(snapshot))?
        .publish(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_created_after_rendering_wins() -> Result<(), IoError> {
        let root = tempfile::tempdir()?;
        let out = root.path().join("new.docx");
        let doc = json!({"meta": {}, "pages": []});
        let prepared = PreparedReview::render(&doc, &out, digest(&serde_json::to_vec(&doc)?))?;
        fs::write(&out, b"the editor saved first")?;
        assert!(prepared.publish(&out).is_err());
        assert_eq!(fs::read(&out)?, b"the editor saved first");
        assert_eq!(fs::read_dir(root.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn publication_requires_both_original_claims_and_exact_input_bytes() -> Result<(), IoError> {
        let root = tempfile::tempdir()?;
        let chapter = root.path().join("comic.json");
        let doc = json!({"version": 1, "meta": {}, "pages": []});
        let raw = serde_json::to_vec(&doc)?;
        fs::write(&chapter, &raw)?;
        let dest = canonical_destination(&root.path().join("new.docx"))?;
        let reader = workspace::workspace_lock(root.path(), "review-docx")?;
        let writer = workspace::destination_claim(&dest, &chapter)?;
        let prepared = PreparedReview::render(&doc, &dest, digest(&raw))?;
        let verify = || verify_snapshot(&chapter, &prepared, &dest, &reader, &writer);
        verify()?;
        fs::write(&chapter, serde_json::to_vec_pretty(&doc)?)?;
        assert!(verify().is_err());
        fs::write(&chapter, raw)?;
        let pending = journal::path_for(&chapter)?;
        fs::write(&pending, b"pending")?;
        assert!(verify().is_err());
        fs::remove_file(pending)?;
        for claim in [&reader, &writer] {
            let original = fs::read(claim.path())?;
            fs::write(claim.path(), b"another owner")?;
            assert!(verify().is_err());
            fs::write(claim.path(), original)?;
            verify()?;
        }
        assert!(!dest.exists());
        Ok(())
    }
}
