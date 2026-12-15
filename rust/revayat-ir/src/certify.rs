use crate::{
    ComicDocument, IrError, PageRecord, batch, glossary, ir,
    regions::{self, Artifact},
    review, stages,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const CODES: &[&str] = &[
    "page-not-rendered",
    "page-not-cleaned",
    "delivery-mismatch",
    "delivery-unverified",
    "compressed-variant",
    "glossary-drift",
    "stale-stages",
    "unverified-stages",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub code: String,
    pub page: String,
    pub detail: String,
}
fn finding(code: &str, page: &PageRecord, detail: impl Into<String>) -> Finding {
    debug_assert!(
        CODES.contains(&code),
        "undeclared publication finding: {code}"
    );
    Finding {
        code: code.into(),
        page: page.id.clone(),
        detail: detail.into(),
    }
}
pub fn certify_artifact(root: &Path, page: &PageRecord, policy: &str) -> Option<Finding> {
    let required = regions::required_artifact(page, policy);
    let (shipped, _) = regions::shipped_artifact(page, |p| {
        batch::owned(root, Path::new(p)).is_ok_and(|path| path.is_file())
    });
    if shipped >= required {
        return None;
    }
    if required == Artifact::Rendered {
        Some(finding(
            "page-not-rendered",
            page,
            "this page carries Persian that has never been drawn onto it; run typeset",
        ))
    } else {
        Some(finding(
            "page-not-cleaned",
            page,
            "the cleaned image is gone; run clean or restore the file",
        ))
    }
}
fn verify(
    root: &Path,
    page: &PageRecord,
    record: &Value,
    stage: &str,
    files: &[(&str, Option<&str>)],
    proof: &str,
) -> Result<Vec<Finding>, IrError> {
    let mut issues = Vec::new();
    if record["size"] != json!([page.width, page.height]) {
        issues.push(finding(
            "delivery-mismatch",
            page,
            format!("{stage} committed different page dimensions"),
        ));
    }
    let mut files = files.to_vec();
    // Older workspaces have neither the current proof path nor its evidence key.
    if page.extra.contains_key(proof) || record.get(proof).is_some() {
        if let Some(path) = page
            .extra
            .get(proof)
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
        {
            files.push((proof, Some(path)));
        } else {
            issues.push(finding(
                "delivery-mismatch",
                page,
                format!("{proof} has no valid committed path; re-run {stage}"),
            ));
        }
    }
    for (key, named) in files {
        let Some(wanted) = record.get(key) else {
            issues.push(finding(
                "delivery-mismatch",
                page,
                format!("{stage} has no {key} evidence; re-run {stage}"),
            ));
            continue;
        };
        let path = named
            .map(|name| batch::owned(root, Path::new(name)))
            .transpose()?;
        let actual = path.as_deref().map(batch::digest).transpose()?.flatten();
        if wanted != &json!(actual) || actual.is_none() && named.is_some() {
            issues.push(finding(
                "delivery-mismatch",
                page,
                format!("{key} is not the file {stage} committed; re-run {stage}"),
            ));
        }
    }
    Ok(issues)
}

/// Check a derived asset after the caller has confined its path to the workspace.
/// Legacy filenames without a full SHA-256 suffix retain their existing behavior.
pub fn verify_content_addressed(path: &Path) -> Result<(), IrError> {
    let Some((_, expected)) = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit_once('-'))
        .filter(|(_, digest)| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return Ok(());
    };
    if !ir::sha256_file(path)?.eq_ignore_ascii_case(expected) {
        return Err(IrError::refused(
            "asset_digest_mismatch",
            format!(
                "{} changed after it was created; re-run the stage that produced this asset",
                path.display()
            ),
        ));
    }
    Ok(())
}

pub fn certify_delivery(root: &Path, page: &PageRecord) -> Result<Vec<Finding>, IrError> {
    let Some(record) = page
        .extra
        .get("delivery")
        .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
    else {
        return Ok(page
            .rendered
            .as_ref()
            .map(|_| {
                finding(
                    "delivery-unverified",
                    page,
                    "the rendered page has no committed evidence; re-run typeset",
                )
            })
            .into_iter()
            .collect());
    };
    verify(
        root,
        page,
        record,
        "typeset",
        &[
            ("final", page.rendered.as_deref()),
            ("clean", page.cleaned.as_deref()),
            (
                "writable",
                page.extra.get("writable").and_then(Value::as_str),
            ),
        ],
        "authorized_mask",
    )
}
pub fn certify_cleaning(root: &Path, page: &PageRecord) -> Result<Vec<Finding>, IrError> {
    let Some(record) = page
        .extra
        .get("cleaning")
        .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
    else {
        return Ok(page
            .cleaned
            .as_ref()
            .map(|_| {
                finding(
                    "delivery-unverified",
                    page,
                    "the cleaned page has no committed evidence; re-run clean",
                )
            })
            .into_iter()
            .collect());
    };
    verify(
        root,
        page,
        record,
        "clean",
        &[
            ("source", Some(&page.image)),
            ("mask", page.extra.get("mask").and_then(Value::as_str)),
            ("clean", page.cleaned.as_deref()),
        ],
        "clean_mask",
    )
}

pub fn certify_publication(root: &Path, doc: &ComicDocument) -> Result<Vec<Finding>, IrError> {
    let unverified = stages::unverified_stages(doc);
    let mut stale = BTreeMap::new();
    for stage in ["detect", "mask", "masks", "clean", "typeset"] {
        if doc.stages.contains_key(stage) {
            stale.insert(
                stage,
                stages::stale_pages(doc, stage)?
                    .into_iter()
                    .collect::<BTreeSet<_>>(),
            );
        }
    }
    let mut findings = Vec::new();
    glossary::visit_drift(doc, |page, drift| {
        findings.push(finding(
            "glossary-drift",
            page,
            format!(
                "{} mentions {}. Use {} or an approved form.",
                drift.region, drift.term, drift.expected
            ),
        ));
    })?;
    for page in &doc.pages {
        if let Some(issue) = certify_artifact(root, page, doc.policy()) {
            findings.push(issue);
        }
        findings.extend(certify_delivery(root, page)?);
        findings.extend(certify_cleaning(root, page)?);
        for region in &page.regions {
            if review::compression_review_needed(region, doc.policy()) {
                findings.push(finding(
                    "compressed-variant",
                    page,
                    format!(
                        "{}: compare the full and displayed rendering and record a current review",
                        region.id
                    ),
                ));
            }
        }
        let (shipped, _) = regions::shipped_artifact(page, |name| {
            batch::owned(root, Path::new(name)).is_ok_and(|path| path.is_file())
        });
        let required = regions::required_artifact(page, doc.policy()).max(shipped);
        let stage = match required {
            Artifact::Original => continue,
            Artifact::Cleaned => "clean",
            Artifact::Rendered => "typeset",
        };
        let mut needed = stages::prerequisites(stage);
        needed.insert(stage);
        for needed_stage in needed {
            let recorded = if needed_stage == "masks" && !doc.stages.contains_key("masks") {
                "mask"
            } else {
                needed_stage
            };
            let must_exist =
                needed_stage == stage || needed_stage == "clean" && page.cleaned.is_some();
            if !doc.stages.contains_key(recorded) {
                if must_exist {
                    findings.push(finding(
                        "unverified-stages", page,
                        format!("`{needed_stage}` has no current input evidence; run it before publication"),
                    ));
                }
            } else if let Some(reason) = unverified.get(recorded) {
                findings.push(finding(
                    "unverified-stages",
                    page,
                    format!("`{recorded}` {reason}"),
                ));
            } else if stale
                .get(recorded)
                .is_some_and(|pages| pages.contains(&page.id))
            {
                findings.push(finding(
                    "stale-stages",
                    page,
                    format!(
                        "`{recorded}` {} {}; rerun it before publication",
                        stages::why_stale(recorded, &page.id, &doc.stages[recorded], &doc.stages),
                        page.id
                    ),
                ));
            }
        }
    }
    Ok(findings)
}
