use std::{
    collections::HashSet,
    fs::{self, File},
    path::Path,
};

use serde::Serialize;
use serde_json::Value;
use zip::ZipArchive;

use crate::{
    IoError,
    archive::{zip_pages, zip_read},
    export::{ExportFormat, ManifestPage},
    fsutil::{canonical_destination, digest, file_digest, read_file},
    images::{decode_image, image_extension, native_pixel_digest, pixel_digest},
    inputs::{MAX_MEMBER_BYTES, MAX_PAGE_PIXELS, MAX_TOTAL_BYTES},
    invalid,
    order::natural_sort_order,
    pdf::PdfDocument,
};

pub const CODES: &[&str] = &[
    "archive-evidence",
    "archive-image-unreadable",
    "archive-invalid",
    "archive-metadata",
    "archive-package-bytes",
    "archive-page-appearance",
    "archive-page-bytes",
    "archive-page-count",
    "archive-page-order",
    "archive-page-size",
    "archive-pdf-page",
];

#[derive(Debug, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub severity: &'static str,
    pub location: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct PackageReport {
    pub ok: bool,
    pub package: std::path::PathBuf,
    pub pages_expected: usize,
    pub pages_found: usize,
    pub findings: Vec<Finding>,
}

impl PackageReport {
    fn new(package: &Path, pages_expected: usize) -> Self {
        Self {
            ok: true,
            package: package.to_path_buf(),
            pages_expected,
            pages_found: 0,
            findings: Vec::new(),
        }
    }

    fn add(&mut self, code: &'static str, location: impl Into<String>, message: impl Into<String>) {
        debug_assert!(CODES.contains(&code), "undeclared package finding: {code}");
        self.ok = false;
        self.findings.push(Finding {
            code,
            severity: "error",
            location: location.into(),
            message: message.into(),
        });
    }

    fn verify_member(&mut self, name: &str, data: &[u8], row: Option<&ManifestPage>) {
        let (w, h) = match decode_image(data, MAX_PAGE_PIXELS) {
            Ok(image) => (image.width(), image.height()),
            Err(e) => {
                self.add("archive-image-unreadable", name, e.to_string());
                return;
            }
        };
        if let Some(row) = row {
            if name != row.name {
                self.add(
                    "archive-page-order",
                    name,
                    format!("Expected {} at this position", row.name),
                );
            }
            if (w, h) != (row.width, row.height) {
                self.add(
                    "archive-page-size",
                    name,
                    format!("Expected {} x {}, found {w} x {h}", row.width, row.height),
                );
            }
            if digest(data) != row.sha256 {
                self.add(
                    "archive-page-bytes",
                    name,
                    "Page bytes do not match the export manifest",
                );
            }
        }
    }

    fn verify_page_count(&mut self) {
        if self.pages_found != self.pages_expected {
            self.add(
                "archive-page-count",
                self.package.display().to_string(),
                format!(
                    "Found {} pages, expected {}",
                    self.pages_found, self.pages_expected
                ),
            );
        }
    }
}

fn format_of(path: &Path) -> Result<ExportFormat, IoError> {
    use std::io::Read;
    if path.is_dir() {
        return Ok(ExportFormat::Dir);
    }
    let mut file = File::open(path)?;
    let mut header = [0; 5];
    let n = file.read(&mut header)?;
    if n == 5 && header == *b"%PDF-" {
        return Ok(ExportFormat::Pdf);
    }
    if ZipArchive::new(File::open(path)?).is_ok() {
        return Ok(ExportFormat::Cbz);
    }
    Err(invalid("Not a readable CBZ, PDF or page directory"))
}

fn evidence<'a>(doc: &'a Value, path: &Path, format: ExportFormat) -> Result<&'a Value, IoError> {
    let destination = canonical_destination(path)?;
    let stamp = &doc["stages"]["export"];
    let format = serde_json::to_value(format)?;
    if let Some(editions) = stamp["editions"]
        .as_object()
        .filter(|editions| !editions.is_empty())
    {
        if let Some(exact) = destination.to_str().and_then(|p| editions.get(p)) {
            if exact["format"] == format {
                return Ok(exact);
            }
            return Err(invalid(
                "Package format does not match the recorded edition",
            ));
        }
        let mut candidates: Vec<_> = editions
            .values()
            .filter(|edition| edition["format"] == format)
            .collect();
        if let [only] = candidates.as_slice() {
            return Ok(only);
        }
        if path.is_file() {
            let hash = file_digest(path)?;
            candidates.retain(|edition| edition["package_sha256"].as_str() == Some(&hash));
        } else if !candidates.is_empty() {
            let metadata = path.join("ComicInfo.xml");
            if !metadata.symlink_metadata()?.is_file() {
                return Err(invalid("Package metadata is not a regular file"));
            }
            let hash = file_digest(&metadata)?;
            candidates.retain(|edition| edition["comic_info_sha256"].as_str() == Some(&hash));
            // Many editions keep the same title and page count but change the artwork.
            // Inspect actual directory members, and stop hashing once the proof is unique.
            if candidates.len() > 1 && equivalent_evidence(&candidates).is_none() {
                let names = directory_pages(path)?;
                candidates.retain(|edition| {
                    edition["manifest"]
                        .as_array()
                        .is_some_and(|rows| rows.len() == names.len())
                });
                for (i, name) in names.iter().enumerate() {
                    if candidates.len() <= 1 {
                        break;
                    }
                    let hash = file_digest(&path.join(name))?;
                    candidates.retain(|edition| {
                        let row = &edition["manifest"][i];
                        row["name"].as_str() == Some(name) && row["sha256"].as_str() == Some(&hash)
                    });
                }
            }
        }
        if let Some(exact) = equivalent_evidence(&candidates) {
            return Ok(exact);
        }
        return Err(invalid("No unique export evidence matches this package"));
    }
    if stamp["manifest"].is_array() && stamp["format"] == format {
        return Ok(stamp);
    }
    Err(invalid("No export manifest matches this package"))
}

// Two destinations can legitimately hold the same edition. The path alone is
// irrelevant to verification, but conflicting manifests or edition policies are not.
fn equivalent_evidence<'a>(candidates: &[&'a Value]) -> Option<&'a Value> {
    let (&first, rest) = candidates.split_first()?;
    rest.iter()
        .all(|other| {
            ["manifest", "draft", "cleanup_edition"]
                .iter()
                .all(|key| first[key] == other[key])
        })
        .then_some(first)
}

fn check_cbz(
    report: &mut PackageReport,
    path: &Path,
    rows: &[ManifestPage],
) -> Result<(), IoError> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let members = zip_pages(&mut archive)?;
    let names = members.iter().map(|m| m.name.as_str()).collect::<Vec<_>>();
    let member_indices = members.iter().map(|m| m.index).collect::<Vec<_>>();
    if !member_indices.is_sorted() {
        report.add(
            "archive-page-order",
            path.display().to_string(),
            "ZIP entries are not in natural page order",
        );
    }
    report.pages_found = members.len();
    if archive.by_name("ComicInfo.xml").is_err() {
        report.add(
            "archive-metadata",
            path.display().to_string(),
            "ComicInfo.xml is missing",
        );
    }
    for (i, name) in names.into_iter().enumerate() {
        let payload = zip_read(&mut archive, &members[i])?;
        report.verify_member(name, &payload, rows.get(i));
    }
    Ok(())
}

fn directory_pages(path: &Path) -> Result<Vec<String>, IoError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if image_extension(&entry.path()).is_some() {
            if !entry.file_type()?.is_file() {
                return Err(invalid("Package contains a non-file page"));
            }
            names.push(
                entry
                    .file_name()
                    .into_string()
                    .map_err(|_| invalid("Package page name is not UTF-8"))?,
            );
        }
    }
    Ok(natural_sort_order(&names)
        .into_iter()
        .map(|i| std::mem::take(&mut names[i]))
        .collect())
}

fn check_dir(
    report: &mut PackageReport,
    path: &Path,
    rows: &[ManifestPage],
) -> Result<(), IoError> {
    let names = directory_pages(path)?;
    report.pages_found = names.len();
    for (index, name) in names.iter().enumerate() {
        let payload = read_file(&path.join(name), MAX_MEMBER_BYTES)?;
        report.verify_member(name, &payload, rows.get(index));
    }
    Ok(())
}

fn check_pdf(
    report: &mut PackageReport,
    path: &Path,
    rows: &[ManifestPage],
) -> Result<(), IoError> {
    let pdf = PdfDocument::open(read_file(path, MAX_TOTAL_BYTES)?)?;
    report.pages_found = pdf.len();
    for (index, row) in rows.iter().enumerate().take(pdf.len()) {
        let (image, paper, plain) = match pdf.proof(index, row.width, row.height) {
            Ok(value) => value,
            Err(e) => {
                report.add("archive-pdf-page", &row.page, e.to_string());
                continue;
            }
        };
        if row.pdf_points != Some(paper) {
            report.add(
                "archive-page-size",
                &row.page,
                "PDF paper dimensions changed",
            );
        }
        let full_page = plain && (image.width(), image.height()) == (row.width, row.height);
        if full_page
            && let Some(expected) = &row.native_pixels
            && native_pixel_digest(&image)? != *expected
        {
            report.add(
                "archive-page-appearance",
                &row.page,
                "PDF native samples or channel layout changed",
            );
        } else if !full_page || pixel_digest(&image.to_rgb8()) != row.pixels {
            report.add(
                "archive-page-appearance",
                &row.page,
                "PDF page does not match the exported full-page image",
            );
        }
    }
    Ok(())
}

pub(crate) fn verify_pdf(path: &Path, rows: &[ManifestPage]) -> Result<(), IoError> {
    if rows.is_empty() || rows.iter().any(|row| row.native_pixels.is_none()) {
        return Err(invalid("PDF manifest is missing native sample evidence"));
    }
    let mut report = PackageReport::new(path, rows.len());
    check_pdf(&mut report, path, rows)?;
    report.verify_page_count();
    if let Some(finding) = report.findings.first() {
        return Err(invalid(format!(
            "{}: {}: {}",
            finding.location, finding.code, finding.message
        )));
    }
    Ok(())
}

pub fn check_package(package: &Path, doc_path: &Path) -> Result<PackageReport, IoError> {
    let doc: Value = serde_json::from_slice(&read_file(doc_path, 64 << 20)?)?;
    if doc["version"].as_u64() != Some(1) {
        return Err(invalid("Unsupported chapter schema"));
    }
    let pages = doc["pages"]
        .as_array()
        .ok_or_else(|| invalid("Chapter is missing its page list"))?;
    let mut report = PackageReport::new(package, pages.len());
    let location = package.display().to_string();
    let format = match format_of(package) {
        Ok(format) => format,
        Err(e) => {
            report.add("archive-invalid", location, e.to_string());
            return Ok(report);
        }
    };
    let rows = match evidence(&doc, package, format) {
        Ok(evidence) => {
            if format == ExportFormat::Dir {
                let metadata = package.join("ComicInfo.xml");
                match evidence["comic_info_sha256"].as_str() {
                    None => report.add("archive-evidence", &location, "This folder has no recorded ComicInfo.xml digest; re-export it before verification"),
                    Some(expected) if metadata.symlink_metadata().is_ok_and(|file| file.is_file()) => {
                        if file_digest(&metadata)? != expected {
                            report.add("archive-metadata", &location, "ComicInfo.xml differs from the exported edition");
                        }
                    }
                    Some(_) => report.add("archive-metadata", &location, "ComicInfo.xml is missing or is not a regular file"),
                }
            }
            if let Some(hash) = evidence["package_sha256"].as_str()
                && file_digest(package)? != hash
            {
                report.add(
                    "archive-package-bytes",
                    &location,
                    "Package SHA-256 does not match the export manifest",
                );
            }
            match serde_json::from_value::<Vec<ManifestPage>>(evidence["manifest"].clone()) {
                Ok(rows) => {
                    if format == ExportFormat::Pdf
                        && (evidence["cleanup_edition"].is_string()
                            || rows.iter().any(|row| row.native_pixels.is_some()))
                        && rows.iter().any(|row| row.native_pixels.is_none())
                    {
                        report.add(
                            "archive-evidence",
                            &location,
                            "PDF manifest is missing native sample evidence",
                        );
                    }
                    rows
                }
                Err(error) => {
                    report.add("archive-evidence", &location, error.to_string());
                    Vec::new()
                }
            }
        }
        Err(e) => {
            report.add("archive-evidence", &location, e.to_string());
            Vec::new()
        }
    };
    let mut names = HashSet::new();
    if rows.len() != pages.len()
        || rows.iter().zip(pages).any(|(row, page)| {
            page["id"].as_str() != Some(row.page.as_str())
                || page["width"].as_u64() != Some(u64::from(row.width))
                || page["height"].as_u64() != Some(u64::from(row.height))
                || !names.insert(row.name.as_str())
        })
    {
        report.add(
            "archive-evidence",
            &location,
            "Manifest does not match the chapter page order or dimensions",
        );
    }
    let result = match format {
        ExportFormat::Cbz => check_cbz(&mut report, package, &rows),
        ExportFormat::Dir => check_dir(&mut report, package, &rows),
        ExportFormat::Pdf => check_pdf(&mut report, package, &rows),
    };
    if let Err(e) = result {
        report.add("archive-invalid", &location, e.to_string());
    }
    report.verify_page_count();
    Ok(report)
}
