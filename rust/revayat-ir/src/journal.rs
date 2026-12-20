use crate::{ComicDocument, IrError, batch, ir, stages, workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

pub const PENDING_SUFFIX: &str = ".export-pending.json";
pub const PROGRESS_SUFFIX: &str = ".export-progress.json";
const PROGRESS_LIMIT: u64 = 8192;
/// Internal entry key. A colon cannot occur in a published page name.
pub const REVIEW_ENTRY: &str = "review:docx";
const CONFLICT_SUFFIX: &str = ".export-conflict";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub phase: String,
    pub entries: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Journal {
    pub document: String,
    pub destination: PathBuf,
    pub published: BTreeMap<String, String>,
    pub result: Value,
    pub options: Value,
    pub schema: u32,
    pub previous: BTreeMap<String, Option<String>>,
    pub inputs: BTreeMap<PathBuf, String>,
    pub export_stamp: Value,
    pub document_after: String,
    pub progress: Progress,
    pub intent: String,
    pub progress_hash: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    transaction: String,
    #[serde(default)]
    checkpointed: bool,
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    intent: String,
    progress: Progress,
    hash: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Recovery {
    Published,
    RolledBack,
}
fn bad(message: impl Into<String>) -> IrError {
    IrError::refused("transaction_conflict", message)
}
pub fn path_for(doc_path: &Path) -> Result<PathBuf, IrError> {
    workspace::suffix(doc_path, PENDING_SUFFIX)
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn safe_name(s: &str) -> bool {
    !s.is_empty() && !matches!(s, "." | "..") && !s.contains(['/', '\\', ':', '\0'])
}
fn exists(path: &Path) -> Result<bool, IrError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn unlink(path: &Path) -> Result<(), IrError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
fn out_is_dir(record: &Journal) -> bool {
    record.result["format"] == "dir"
}
impl Journal {
    pub fn review_destination(&self) -> Option<&Path> {
        self.result
            .get("review_destination")
            .and_then(Value::as_str)
            .map(Path::new)
    }
}

fn locations(record: &Journal, name: &str) -> Result<(PathBuf, PathBuf, PathBuf), IrError> {
    if name == REVIEW_ENTRY
        && let Some(out) = record.review_destination()
    {
        return Ok((
            out.to_path_buf(),
            workspace::suffix(out, ".revayat-part")?,
            workspace::suffix(out, ".revayat-kept")?,
        ));
    }
    if !safe_name(name) {
        return Err(bad("invalid published name"));
    }
    let out = &record.destination;
    let stage = workspace::suffix(out, ".revayat-part")?;
    let backup = workspace::suffix(out, ".revayat-kept")?.join(name);
    Ok(if out_is_dir(record) {
        (out.join(name), stage.join(name), backup)
    } else {
        (out.to_path_buf(), stage, backup)
    })
}
fn intent(record: &Journal) -> Result<String, IrError> {
    let mut raw = serde_json::to_value(record)?;
    if let Some(fields) = raw.as_object_mut() {
        for key in ["intent", "progress", "progress_hash", "checkpointed"] {
            fields.remove(key);
        }
    }
    Ok(ir::sha256_bytes(stages::sorted_json(&raw)?.as_bytes()))
}
fn progress_hash(record: &Journal) -> Result<String, IrError> {
    hash_progress(record, &record.progress)
}
fn hash_progress(record: &Journal, progress: &Progress) -> Result<String, IrError> {
    let value = if record.transaction.is_empty() {
        ir::dumps(progress)?
    } else {
        ir::dumps(&(&record.intent, progress))?
    };
    Ok(ir::sha256_bytes(value.as_bytes()))
}
fn persist(doc_path: &Path, record: &Journal) -> Result<(), IrError> {
    write_record(&path_for(doc_path)?, &ir::json_bytes(record)?)
}
fn write_record(path: &Path, bytes: &[u8]) -> Result<(), IrError> {
    #[cfg(test)]
    tests::record_write(bytes.len());
    ir::write_bytes(path, bytes)
}
fn checkpoint_path(doc_path: &Path) -> Result<PathBuf, IrError> {
    workspace::suffix(doc_path, PROGRESS_SUFFIX)
}
fn read_checkpoint(doc_path: &Path, owner: &str) -> Result<Option<Checkpoint>, IrError> {
    let path = checkpoint_path(doc_path)?;
    if !exists(&path)? {
        return Ok(None);
    }
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(bad("publication checkpoint is not a regular file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(PROGRESS_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > PROGRESS_LIMIT {
        return Err(bad("publication checkpoint is too large"));
    }
    let checkpoint: Checkpoint = serde_json::from_slice(&bytes)?;
    if checkpoint.intent != owner
        || checkpoint.hash
            != ir::sha256_bytes(ir::dumps(&(&checkpoint.intent, &checkpoint.progress))?.as_bytes())
    {
        return Err(bad(
            "publication checkpoint belongs to another transaction or has changed",
        ));
    }
    Ok(Some(checkpoint))
}
pub fn write(
    doc_path: &Path,
    destination: &Path,
    published: BTreeMap<String, String>,
    result: Value,
    options: Value,
    document: &ComicDocument,
    inputs: BTreeMap<PathBuf, String>,
) -> Result<Journal, IrError> {
    let before = ir::sha256_file(doc_path)?;
    write_for_generation(
        doc_path,
        destination,
        published,
        result,
        options,
        (&before, document),
        inputs,
    )
}

/// Prepare publication only for the document generation used to stage its outputs.
pub fn write_for_generation(
    doc_path: &Path,
    destination: &Path,
    published: BTreeMap<String, String>,
    result: Value,
    options: Value,
    generation: (&str, &ComicDocument),
    inputs: BTreeMap<PathBuf, String>,
) -> Result<Journal, IrError> {
    let (before, document) = generation;
    write_for_bytes(
        doc_path,
        destination,
        published,
        result,
        options,
        (before, document, &ir::json_bytes(document)?),
        inputs,
    )
}

/// Record the exact chapter bytes already checked by publication.
pub fn write_for_bytes(
    doc_path: &Path,
    destination: &Path,
    published: BTreeMap<String, String>,
    result: Value,
    options: Value,
    generation: (&str, &ComicDocument, &[u8]),
    inputs: BTreeMap<PathBuf, String>,
) -> Result<Journal, IrError> {
    let destination = std::path::absolute(destination)?;
    if exists(&path_for(doc_path)?)?
        || exists(&checkpoint_path(doc_path)?)?
        || exists(&workspace::suffix(&destination, ".revayat-kept")?)?
    {
        return Err(bad("recovery data already exists; recover it first"));
    }
    let (before, document, bytes) = generation;
    if ir::sha256_file(doc_path)? != before {
        return Err(bad("chapter changed while staging the export"));
    }
    let mut entry = Journal {
        document: before.to_owned(),
        destination,
        published,
        result,
        options,
        schema: 4,
        previous: BTreeMap::new(),
        inputs,
        export_stamp: document
            .stages
            .get("export")
            .cloned()
            .unwrap_or_else(|| json!({})),
        document_after: ir::sha256_bytes(bytes),
        progress: Progress {
            phase: "prepared".into(),
            entries: BTreeMap::new(),
        },
        intent: String::new(),
        progress_hash: String::new(),
        transaction: workspace::transaction_token(),
        checkpointed: false,
    };
    if entry.review_destination().is_some() {
        entry.schema = 5;
        let backup = locations(&entry, REVIEW_ENTRY)?.2;
        if exists(&backup)? {
            return Err(bad("review recovery data already exists; recover it first"));
        }
    }
    for name in entry.published.keys() {
        let (target, _, _) = locations(&entry, name)?;
        entry.previous.insert(name.clone(), batch::digest(&target)?);
    }
    entry.intent = intent(&entry)?;
    entry.progress_hash = progress_hash(&entry)?;
    validate(&entry)?;
    input_problem(&entry)?;
    check_files(&entry)?;
    persist(doc_path, &entry)?;
    Ok(entry)
}
fn clear(doc_path: &Path) -> Result<(), IrError> {
    unlink(&path_for(doc_path)?)
}
pub fn read(doc_path: &Path) -> Result<Option<Journal>, IrError> {
    let path = path_for(doc_path)?;
    if !exists(&path)? {
        return Ok(None);
    }
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(bad("journal is not a regular file"));
    }
    let mut record: Journal = serde_json::from_slice(&fs::read(path)?)?;
    validate(&record)?;
    if !record.transaction.is_empty() {
        if let Some(checkpoint) = read_checkpoint(doc_path, &record.intent)? {
            if !matches!(record.progress.phase.as_str(), "committed" | "restored") {
                record.progress = checkpoint.progress;
                record.progress_hash = checkpoint.hash;
            }
        } else if record.checkpointed {
            return Err(bad("publication checkpoint is missing"));
        }
        validate(&record)?;
    }
    Ok(Some(record))
}
pub fn validate(record: &Journal) -> Result<(), IrError> {
    let review = record.review_destination();
    let expected_schema =
        if record.transaction.is_empty() { 2 } else { 4 } + u32::from(review.is_some());
    if record.schema != expected_schema
        || review.is_some() != record.published.contains_key(REVIEW_ENTRY)
        || review.is_some_and(|path| {
            !path.is_absolute()
                || path == record.destination
                || path.components().any(|p| matches!(p, Component::ParentDir))
                || !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
        })
        || !digest(&record.document)
        || !digest(&record.document_after)
        || record.published.is_empty()
        || !record.destination.is_absolute()
        || record
            .destination
            .components()
            .any(|p| matches!(p, Component::ParentDir))
        || !matches!(
            record.result["format"].as_str(),
            Some("cbz" | "pdf" | "dir")
        )
        || !record.export_stamp.is_object()
    {
        return Err(bad("invalid publication record"));
    }
    if !record
        .published
        .iter()
        .all(|(name, sha)| (safe_name(name) || name == REVIEW_ENTRY) && digest(sha))
        || record.previous.keys().ne(record.published.keys())
        || record.previous.values().flatten().any(|v| !digest(v))
        || record
            .inputs
            .iter()
            .any(|(path, sha)| !path.is_absolute() || !digest(sha))
    {
        return Err(bad("invalid published name or digest"));
    }
    if !out_is_dir(record)
        && (record.published.len() != 1 + usize::from(review.is_some())
            || !record
                .destination
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| record.published.contains_key(n)))
    {
        return Err(bad("file publication names another destination"));
    }
    let phase = |state: &str| {
        matches!(
            state,
            "prepared"
                | "backing-up"
                | "backed-up"
                | "promoted"
                | "published"
                | "rolling-back"
                | "committed"
                | "restored"
        )
    };
    if record.intent != intent(record)?
        || record.progress_hash != progress_hash(record)?
        || (!record.transaction.is_empty() && record.progress.entries.len() > 1)
        || !phase(&record.progress.phase)
        || record
            .progress
            .entries
            .iter()
            .any(|(name, state)| !record.published.contains_key(name) || !phase(state))
    {
        return Err(bad("publication intent or progress was altered"));
    }
    Ok(())
}
pub fn input_problem(record: &Journal) -> Result<(), IrError> {
    for (path, wanted) in &record.inputs {
        if batch::digest(path)?.as_ref() != Some(wanted) {
            return Err(bad(format!(
                "{} changed since this export ran",
                path.display()
            )));
        }
    }
    Ok(())
}
fn check_files(record: &Journal) -> Result<(), IrError> {
    let mut directories = vec![(
        workspace::suffix(&record.destination, ".revayat-kept")?,
        false,
    )];
    if out_is_dir(record) {
        directories.extend([
            (record.destination.clone(), true),
            (
                workspace::suffix(&record.destination, ".revayat-part")?,
                false,
            ),
        ]);
    }
    for (folder, allows_sidecars) in directories {
        if !exists(&folder)? {
            continue;
        }
        if !fs::symlink_metadata(&folder)?.is_dir() {
            return Err(bad(format!(
                "{} is not an owned transaction directory",
                folder.display()
            )));
        }
        for file in fs::read_dir(&folder)? {
            let file = file?;
            let owned = file
                .file_name()
                .to_str()
                .is_some_and(|n| record.published.contains_key(n));
            let page = file
                .path()
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    ir::IMAGE_SUFFIXES.contains(&extension.to_ascii_lowercase().as_str())
                });
            if !owned && (!allows_sidecars || page) {
                return Err(bad(format!(
                    "{} contains unowned entries",
                    folder.display()
                )));
            }
        }
    }
    for (name, wanted) in &record.published {
        let (target, stage, backup) = locations(record, name)?;
        let previous = record.previous.get(name).and_then(Option::as_ref);
        if let Some(actual) = batch::digest(&target)?.as_ref()
            && actual != wanted
            && Some(actual) != previous
        {
            return Err(bad(format!(
                "{} changed outside this transaction",
                target.display()
            )));
        }
        if let Some(actual) = batch::digest(&stage)?
            && &actual != wanted
        {
            return Err(bad(format!(
                "{} changed outside this transaction",
                stage.display()
            )));
        }
        if let Some(actual) = batch::digest(&backup)?.as_ref()
            && Some(actual) != previous
        {
            return Err(bad(format!(
                "{} changed outside this transaction",
                backup.display()
            )));
        }
    }
    Ok(())
}
pub fn verifies(doc_path: &Path, record: &Journal) -> Result<(), IrError> {
    validate(record)?;
    let current = ir::sha256_file(doc_path)?;
    if current != record.document && current != record.document_after {
        return Err(bad("the document has changed since this export ran"));
    }
    input_problem(record)?;
    for (name, wanted) in &record.published {
        let (target, _, _) = locations(record, name)?;
        if batch::digest(&target)?.as_ref() != Some(wanted) {
            return Err(bad(format!(
                "{} is not the file this export published",
                target.display()
            )));
        }
    }
    Ok(())
}
fn current_journal(doc_path: &Path, record: &Journal) -> Result<Journal, IrError> {
    validate(record)?;
    read(doc_path)?
        .filter(|current| current.intent == record.intent)
        .ok_or_else(|| bad("publication journal ownership changed"))
}

pub fn promote(doc_path: &Path, record: &mut Journal) -> Result<(), IrError> {
    *record = current_journal(doc_path, record)?;
    if matches!(record.progress.phase.as_str(), "rolling-back" | "restored") {
        return Err(bad("the publication is rolling back"));
    }
    input_problem(record)?;
    check_files(record)?;
    let current = ir::sha256_file(doc_path)?;
    if current != record.document && current != record.document_after {
        return Err(bad("the document has changed since this export ran"));
    }
    for (name, wanted) in &record.published {
        let (target, stage, _) = locations(record, name)?;
        if batch::digest(&target)?.as_ref() != Some(wanted)
            && batch::digest(&stage)?.as_ref() != Some(wanted)
        {
            return Err(bad(format!(
                "{} cannot supply the new generation",
                stage.display()
            )));
        }
    }
    for (name, wanted) in &record.published.clone() {
        let (target, stage, backup) = locations(record, name)?;
        if batch::digest(&target)?.as_ref() == Some(wanted) {
            continue;
        }
        progress(doc_path, record, "backing-up", Some(name))?;
        if target.exists() && !backup.exists() {
            fs::create_dir_all(ir::doc_dir(&backup))?;
            fs::rename(&target, &backup)?;
        }
        progress(doc_path, record, "backed-up", Some(name))?;
        fs::create_dir_all(ir::doc_dir(&target))?;
        fs::rename(&stage, &target)?;
        progress(doc_path, record, "promoted", Some(name))?;
    }
    progress(doc_path, record, "published", None)
}
fn progress(
    doc_path: &Path,
    record: &mut Journal,
    state: &str,
    name: Option<&str>,
) -> Result<(), IrError> {
    let mut next = record.progress.clone();
    next.phase = state.into();
    if let Some(name) = name {
        if !record.transaction.is_empty() {
            next.entries.clear();
        }
        next.entries.insert(name.into(), state.into());
    }
    let hash = hash_progress(record, &next)?;
    if !record.transaction.is_empty() {
        let _ = read_checkpoint(doc_path, &record.intent)?;
        let checkpoint = Checkpoint {
            intent: record.intent.clone(),
            progress: next.clone(),
            hash: hash.clone(),
        };
        let bytes = ir::json_bytes(&checkpoint)?;
        if bytes.len() as u64 > PROGRESS_LIMIT {
            return Err(bad("publication checkpoint is too large"));
        }
        write_record(&checkpoint_path(doc_path)?, &bytes)?;
    }
    if !record.checkpointed {
        let mut durable = record.clone();
        durable.checkpointed = !record.transaction.is_empty();
        durable.progress = next.clone();
        durable.progress_hash = hash.clone();
        persist(doc_path, &durable)?;
        record.checkpointed = durable.checkpointed;
    }
    record.progress = next;
    record.progress_hash = hash;
    Ok(())
}
pub fn rollback(doc_path: &Path, record: &mut Journal) -> Result<(), IrError> {
    *record = current_journal(doc_path, record)?;
    if record.progress.phase == "committed" {
        return Err(bad("publication has already committed"));
    }
    check_files(record)?;
    if ir::sha256_file(doc_path)? != record.document {
        return Err(bad("chapter changed before rollback"));
    }
    for (name, old) in &record.previous {
        let (target, _, backup) = locations(record, name)?;
        if old.is_some() && batch::digest(&target)? != *old && batch::digest(&backup)? != *old {
            return Err(bad(
                "neither generation can be recovered; backups were preserved",
            ));
        }
    }
    if !matches!(record.progress.phase.as_str(), "rolling-back" | "restored") {
        progress(doc_path, record, "rolling-back", None)?;
    }
    for (name, old) in record.previous.iter().rev() {
        let (target, _, backup) = locations(record, name)?;
        if batch::digest(&target)? == *old {
            continue;
        }
        if old.is_some() {
            fs::rename(backup, target)?;
        } else {
            unlink(&target)?;
        }
    }
    Ok(())
}
pub fn finish(doc_path: &Path, record: &Journal, committed: bool) -> Result<(), IrError> {
    let record = &current_journal(doc_path, record)?;
    if (committed && matches!(record.progress.phase.as_str(), "rolling-back" | "restored"))
        || (!committed && record.progress.phase == "committed")
    {
        return Err(bad(
            "publication progress disagrees with the requested outcome",
        ));
    }
    check_files(record)?;
    if committed {
        if ir::sha256_file(doc_path)? != record.document_after {
            return Err(bad("publication metadata has not committed"));
        }
        verifies(doc_path, record)?;
    } else {
        if ir::sha256_file(doc_path)? != record.document {
            return Err(bad("rollback has not restored the previous generation"));
        }
        for (name, old) in &record.previous {
            let (target, _, _) = locations(record, name)?;
            if batch::digest(&target)? != *old {
                return Err(bad("rollback has not restored the previous generation"));
            }
        }
    }
    for name in record.published.keys() {
        let (_, stage, backup) = locations(record, name)?;
        unlink(&stage)?;
        unlink(&backup)?;
    }
    let kept = workspace::suffix(&record.destination, ".revayat-kept")?;
    if exists(&kept)? {
        fs::remove_dir(kept)?;
    }
    if out_is_dir(record) {
        let staged = workspace::suffix(&record.destination, ".revayat-part")?;
        if exists(&staged)? {
            fs::remove_dir(staged)?;
        }
    }
    if !record.transaction.is_empty() {
        let mut retired = record.clone();
        retired.progress.phase = if committed { "committed" } else { "restored" }.into();
        retired.checkpointed = false;
        retired.progress_hash = progress_hash(&retired)?;
        persist(doc_path, &retired)?;
        if read_checkpoint(doc_path, &record.intent)?.is_some() {
            unlink(&checkpoint_path(doc_path)?)?;
        }
    }
    clear(doc_path)
}
pub fn resume(doc_path: &Path, record: &mut Journal) -> Result<Recovery, IrError> {
    *record = current_journal(doc_path, record)?;
    check_files(record)?;
    let current = ir::sha256_file(doc_path)?;
    if current != record.document && current != record.document_after {
        return Err(bad("the document has changed since this export ran"));
    }
    if matches!(record.progress.phase.as_str(), "rolling-back" | "restored") {
        rollback(doc_path, record)?;
        finish(doc_path, record, false)?;
        return Ok(Recovery::RolledBack);
    }
    input_problem(record)?;
    // A repeated export can add or restore a companion without changing the chapter.
    // In that case only the recorded progress distinguishes staging from publication.
    if (current == record.document_after && current != record.document)
        || matches!(record.progress.phase.as_str(), "published" | "committed")
    {
        match verifies(doc_path, record) {
            Ok(()) => return Ok(Recovery::Published),
            Err(error)
                if !record.transaction.is_empty()
                    || record.progress.phase != "published"
                    || current != record.document =>
            {
                return Err(error);
            }
            Err(_) => {
                for (name, old) in &record.previous {
                    let (_, _, backup) = locations(record, name)?;
                    if old.is_some()
                        && old.as_ref() != record.published.get(name)
                        && batch::digest(&backup)? != *old
                    {
                        return Err(bad("legacy rollback cannot prove its backups"));
                    }
                }
                rollback(doc_path, record)?;
                finish(doc_path, record, false)?;
                return Ok(Recovery::RolledBack);
            }
        }
    }
    for (name, wanted) in &record.published {
        let (target, staged, _) = locations(record, name)?;
        if batch::digest(&target)?.as_ref() != Some(wanted)
            && batch::digest(&staged)?.as_ref() != Some(wanted)
        {
            rollback(doc_path, record)?;
            finish(doc_path, record, false)?;
            return Ok(Recovery::RolledBack);
        }
    }
    promote(doc_path, record)?;
    Ok(Recovery::Published)
}
pub fn reject(doc_path: &Path, reason: &str) -> Result<PathBuf, IrError> {
    let path = path_for(doc_path)?;
    let bytes = fs::read(&path)?;
    let mut raw =
        serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| json!({"unreadable":true}));
    if let Some(fields) = raw.as_object_mut() {
        fields.insert("rejected_because".into(), json!(reason));
    } else {
        raw = json!({"record":raw,"rejected_because":reason});
    }
    for index in 1..100 {
        let kept = workspace::suffix(doc_path, &format!("{CONFLICT_SUFFIX}-{index:02}.json"))?;
        if !exists(&kept)? {
            ir::write_bytes(&kept, &ir::json_bytes(&raw)?)?;
            if exists(&checkpoint_path(doc_path)?)? {
                let record: Journal = serde_json::from_slice(&bytes)?;
                validate(&record)?;
                if read_checkpoint(doc_path, &record.intent)?.is_some() {
                    let kept_progress = workspace::suffix(&kept, PROGRESS_SUFFIX)?;
                    fs::rename(checkpoint_path(doc_path)?, kept_progress)?;
                }
            }
            clear(doc_path)?;
            return Ok(kept);
        }
    }
    Err(bad(
        "recovery conflict archive is full; preserve and inspect it",
    ))
}

#[cfg(test)]
mod tests;
