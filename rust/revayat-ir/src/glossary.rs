use crate::{ComicDocument, IrError, ir, regions, stages, textmatch, workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const ROLES: [&str; 3] = ["term", "mentioned", "character"];
pub use crate::textmatch::used;

fn object_entries(doc: &mut ComicDocument) -> Result<&mut ir::Fields, IrError> {
    doc.glossary
        .entry("entries")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| IrError::refused("invalid_glossary", "entries must be an object"))
}
pub fn entries(doc: &ComicDocument) -> impl Iterator<Item = (&String, &Value)> {
    doc.glossary
        .get("entries")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}
pub fn is_locked(entry: &Value) -> Result<bool, IrError> {
    match entry.get("locked") {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(IrError::refused(
            "invalid_glossary",
            "glossary locked must be a boolean; explicitly correct the entry",
        )),
    }
}
fn approved<'a>(term: &str, value: &'a Value) -> Result<Option<&'a str>, IrError> {
    let invalid =
        |reason: &str| IrError::refused("invalid_glossary", format!("{term:?}: {reason}"));
    if term.trim().is_empty() || !value.is_object() {
        return Err(invalid(
            "expected a nonempty source name and an entry object",
        ));
    }
    if !is_locked(value).map_err(|_| invalid("locked must be a JSON boolean"))? {
        return Ok(None);
    }
    validate_text_arrays(|key| value.get(key))
        .map_err(|_| invalid("aliases and target_forms must contain only text"))?;
    let target = value["target"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid("set a nonempty target or explicitly unlock the entry"))?;
    Ok(Some(target))
}

pub(crate) struct Decision<'a> {
    pub term: &'a str,
    pub target: &'a str,
    pub sources: Vec<String>,
    pub targets: Vec<String>,
}

pub(crate) fn locked_entries(doc: &ComicDocument) -> Result<Vec<Decision<'_>>, IrError> {
    if doc.glossary.get("entries").is_some_and(|v| !v.is_object()) {
        return Err(IrError::refused(
            "invalid_glossary",
            "entries must be an object",
        ));
    }
    let mut decisions = Vec::new();
    for (term, value) in entries(doc) {
        if let Some(target) = approved(term, value)? {
            decisions.push(Decision {
                term,
                target,
                sources: forms(term, value),
                targets: target_forms(value),
            });
        }
    }
    Ok(decisions)
}

fn entry(term: &str, role: &str, first: &str) -> Value {
    json!({"target":"","role":role,"first":first,"count":0,"locked":false,"source":term,"aliases":[],"version":1,"counts":{}})
}
fn forms_of(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}
pub fn forms(term: &str, entry: &Value) -> Vec<String> {
    let mut seen = BTreeSet::new();
    std::iter::once(term.trim())
        .chain(forms_of(&entry["aliases"]))
        .filter(|s| seen.insert(*s))
        .map(str::to_owned)
        .collect()
}
pub fn target_forms(entry: &Value) -> Vec<String> {
    let mut seen = BTreeSet::new();
    entry["target"]
        .as_str()
        .into_iter()
        .chain(forms_of(&entry["target_forms"]))
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .map(str::to_owned)
        .collect()
}

#[derive(Default)]
struct Counts {
    first: String,
    repeated: usize,
    mentioned: usize,
    speaker: usize,
}
impl Counts {
    fn role(&self) -> &str {
        if self.speaker > 0 {
            "character"
        } else if self.mentioned > 0 {
            "mentioned"
        } else {
            "term"
        }
    }
}
fn count<'a>(
    counts: &'a mut BTreeMap<String, Counts>,
    aliases: &BTreeMap<String, Option<&str>>,
    term: &str,
    page: &str,
) -> &'a mut Counts {
    let term = aliases
        .get(&textmatch::mention_key(term))
        .copied()
        .flatten()
        .unwrap_or(term);
    counts.entry(term.to_owned()).or_insert_with(|| Counts {
        first: page.into(),
        ..Counts::default()
    })
}
pub fn scan(doc: &mut ComicDocument, minimum: usize) -> Result<Vec<String>, IrError> {
    // Never relabel a canonical entry or guess between competing aliases.
    let mut aliases = BTreeMap::new();
    for decision in locked_entries(doc)? {
        for alias in &decision.sources[1..] {
            aliases
                .entry(textmatch::mention_key(alias))
                .and_modify(|owner| {
                    if *owner != Some(decision.term) {
                        *owner = None;
                    }
                })
                .or_insert(Some(decision.term));
        }
    }
    for (term, _) in entries(doc) {
        aliases.remove(&textmatch::mention_key(term.trim()));
    }
    let mut counts = BTreeMap::<String, Counts>::new();
    for (page, region) in doc.iter_regions().filter(|(_, r)| !regions::actions(r)[0]) {
        if let Some(speaker) = region
            .speaker
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            count(&mut counts, &aliases, speaker, &page.id).speaker += 1;
        }
        for proposed in forms_of(region.extra.get("proposed").unwrap_or(&Value::Null)) {
            count(&mut counts, &aliases, proposed, &page.id).mentioned += 1;
        }
        let source = region.source_text.trim();
        if !source.is_empty() && source.chars().count() <= 12 && !source.contains('\n') {
            count(&mut counts, &aliases, source, &page.id).repeated += 1;
        }
    }
    let mut updated = doc.glossary.clone();
    let target = updated
        .entry("entries")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| IrError::refused("invalid_glossary", "entries must be an object"))?;
    for (term, stats) in &counts {
        if stats.speaker > 0 || stats.mentioned > 0 || stats.repeated >= minimum.max(1) {
            target
                .entry(term.clone())
                .or_insert_with(|| entry(term, stats.role(), &stats.first));
        }
    }
    let mut needed = Vec::new();
    for (term, value) in target {
        let locked = is_locked(value)?;
        let Some(record) = value.as_object_mut() else {
            return Err(IrError::refused("invalid_glossary", term));
        };
        let empty = Counts::default();
        let stats = counts.get(term).unwrap_or(&empty);
        let old = record
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if ROLES.iter().position(|s| *s == stats.role()) > ROLES.iter().position(|s| *s == old)
            && !locked
        {
            record.insert("role".into(), json!(stats.role()));
        }
        let repeated = stats.repeated;
        let total = stats.speaker + stats.mentioned + repeated;
        record.insert("count".into(), json!(total));
        record.insert(
            "counts".into(),
            json!({"speaker":stats.speaker,"mentioned":stats.mentioned,"repeated":repeated}),
        );
        record.entry("version").or_insert_with(|| json!(1));
        if record
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            needed.push((total, term.clone()));
        }
    }
    needed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    doc.glossary = updated;
    Ok(needed.into_iter().map(|(_, term)| term).collect())
}

#[derive(Debug, Serialize)]
pub struct ScanReport {
    pub added: Vec<String>,
    pub needs_target: Vec<String>,
}

pub fn scan_document(doc_path: &Path, minimum: usize) -> Result<ScanReport, IrError> {
    let path = std::fs::canonicalize(doc_path)?;
    let claim = workspace::workspace_lock(ir::doc_dir(&path), "glossary")?;
    let mut loaded = workspace::LoadedDocument::open(&path)?;
    let before = loaded.document.glossary.clone();
    let needs_target = scan(&mut loaded.document, minimum)?;
    let added = entries(&loaded.document)
        .filter(|(name, _)| {
            before
                .get("entries")
                .and_then(|v| v.get(name.as_str()))
                .is_none()
        })
        .map(|(name, _)| name.clone())
        .collect();
    if loaded.document.glossary != before {
        loaded.save_claimed(&claim)?;
    }
    Ok(ScanReport {
        added,
        needs_target,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drift {
    pub region: String,
    pub term: String,
    pub expected: String,
    pub actual: String,
}
pub fn check(doc: &ComicDocument) -> Result<Vec<Drift>, IrError> {
    let mut result = Vec::new();
    visit_drift(doc, |_, drift| result.push(drift))?;
    Ok(result)
}

pub(crate) fn visit_drift(
    doc: &ComicDocument,
    mut visit: impl FnMut(&crate::PageRecord, Drift),
) -> Result<(), IrError> {
    let mut decisions = locked_entries(doc)?;
    let canonical: BTreeSet<_> = decisions
        .iter()
        .map(|d| textmatch::mention_key(d.term.trim()))
        .collect();
    let mut owners = BTreeMap::<String, BTreeSet<usize>>::new();
    for (index, decision) in decisions.iter().enumerate() {
        for alias in &decision.sources[1..] {
            owners
                .entry(textmatch::mention_key(alias))
                .or_default()
                .insert(index);
        }
    }
    // A canonical mention always has its own decision. For a shared nickname,
    // require one approved rendering without assigning the line to either speaker.
    for decision in &mut decisions {
        decision.sources.retain(|name| {
            let key = textmatch::mention_key(name);
            name == decision.term.trim() || (!canonical.contains(&key) && owners[&key].len() == 1)
        });
        check_mentions(doc, decision, &mut visit);
    }
    for (alias, indices) in owners {
        if indices.len() < 2 || canonical.contains(alias.as_str()) {
            continue;
        }
        let targets: Vec<_> = indices
            .iter()
            .flat_map(|&i| decisions[i].targets.iter().cloned())
            .collect();
        let expected = indices
            .iter()
            .map(|&i| decisions[i].target)
            .collect::<Vec<_>>()
            .join(" / ");
        let shared = Decision {
            term: &alias,
            target: &expected,
            sources: vec![alias.clone()],
            targets,
        };
        check_mentions(doc, &shared, &mut visit);
    }
    Ok(())
}

fn check_mentions(
    doc: &ComicDocument,
    decision: &Decision<'_>,
    visit: &mut impl FnMut(&crate::PageRecord, Drift),
) {
    let mentions = textmatch::prepare(&decision.sources);
    let accepted = textmatch::prepare(&decision.targets);
    for (page, r) in doc.iter_regions() {
        // A speaker label attributes the line. Only words in the bubble need translation.
        if !regions::translatable(r, doc.policy())
            || r.target_text.trim().is_empty()
            || !mentions(&r.source_text)
            || accepted(&r.target_text)
        {
            continue;
        }
        visit(
            page,
            Drift {
                region: r.id.clone(),
                term: decision.term.into(),
                expected: decision.target.into(),
                actual: r.target_text.clone(),
            },
        );
    }
}
fn text_array(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|values| values.iter().all(Value::is_string))
}

fn validate_text_arrays<'a>(get: impl Fn(&str) -> Option<&'a Value>) -> Result<(), IrError> {
    for key in ["aliases", "target_forms"] {
        if let Some(value) = get(key)
            && !text_array(value)
        {
            return Err(IrError::refused(
                "invalid_glossary",
                "aliases and target_forms must contain only text",
            ));
        }
    }
    Ok(())
}

pub fn validate(value: &Value) -> Result<ir::Fields, IrError> {
    let invalid = |why: &str| IrError::refused("invalid_glossary", why);
    let changes = if let Some(target) = value.as_str() {
        ir::Fields::from_iter([("target".into(), json!(target))])
    } else {
        value
            .as_object()
            .cloned()
            .ok_or_else(|| invalid("a glossary entry must be text or an object"))?
    };
    if changes.get("locked").is_some_and(|v| !v.is_boolean()) {
        return Err(invalid("locked must be a JSON boolean"));
    }
    validate_text_arrays(|key| changes.get(key))?;
    for key in ["target", "note", "role", "speaker"] {
        if changes.get(key).is_some_and(|v| !v.is_string()) {
            return Err(invalid("target, note, role, and speaker must be text"));
        }
    }
    if changes
        .get("role")
        .and_then(Value::as_str)
        .is_some_and(|r| !r.is_empty() && !ROLES.contains(&r))
    {
        return Err(invalid("unknown role"));
    }
    Ok(changes)
}
pub fn set_entry(doc: &mut ComicDocument, term: &str, value: &Value) -> Result<bool, IrError> {
    if term.trim().is_empty() {
        return Err(IrError::refused(
            "invalid_glossary",
            "glossary source must be nonempty text",
        ));
    }
    let changes = validate(value)?;
    let mut old = entries(doc)
        .find(|(name, _)| name.as_str() == term)
        .map(|(_, value)| value.clone())
        .unwrap_or_else(|| entry(term, "", ""));
    let before = old.clone();
    let record = old
        .as_object_mut()
        .ok_or_else(|| IrError::refused("invalid_glossary", term))?;
    for key in [
        "locked",
        "target",
        "role",
        "aliases",
        "target_forms",
        "note",
        "speaker",
    ] {
        if let Some(value) = changes.get(key) {
            record.insert(key.into(), value.clone());
        }
    }
    approved(term, &old)?;
    // Keep the stored list and revision if the edit only repeats accepted spellings.
    for key in ["aliases", "target_forms"] {
        let Some(replacement) = changes.get(key) else {
            continue;
        };
        if before
            .get(key)
            .is_some_and(|original| !text_array(original))
        {
            continue;
        }
        // A removed form must stay removed even if it becomes the primary target today.
        let supplied: BTreeSet<_> = forms_of(replacement).collect();
        if forms_of(&before[key]).any(|form| !supplied.contains(form)) {
            continue;
        }
        let mut original = old.clone();
        if let Some(list) = before.get(key) {
            original[key] = list.clone();
        } else if let Some(fields) = original.as_object_mut() {
            fields.remove(key);
        }
        let unchanged = if key == "aliases" {
            forms(term, &original) == forms(term, &old)
        } else {
            target_forms(&original) == target_forms(&old)
        };
        if unchanged {
            old = original;
        }
    }
    if old == before {
        return Ok(false);
    }
    let version = before["version"].as_u64().unwrap_or(1).saturating_add(1);
    old["version"] = json!(version);
    object_entries(doc)?.insert(term.into(), old);
    Ok(true)
}
pub fn set_target(
    doc: &mut ComicDocument,
    term: &str,
    target: &str,
    locked: bool,
) -> Result<bool, IrError> {
    set_entry(doc, term, &json!({"target":target,"locked":locked}))
}
pub fn apply_file(doc_path: &Path, entries_path: &Path) -> Result<usize, IrError> {
    let doc_path = &std::fs::canonicalize(doc_path)?;
    let claim = workspace::workspace_lock(ir::doc_dir(doc_path), "glossary")?;
    let mut loaded = workspace::LoadedDocument::open(doc_path)?;
    let value: Value = serde_json::from_str(&ir::read_text(entries_path)?)?;
    let payload = value
        .get("entries")
        .unwrap_or(&value)
        .as_object()
        .ok_or_else(|| IrError::refused("invalid_glossary", "expected an object of entries"))?;
    let mut changed = 0;
    for (term, value) in payload {
        changed += usize::from(set_entry(&mut loaded.document, term, value)?);
    }
    locked_entries(&loaded.document)?;
    if changed > 0 {
        stages::stamp_stage(
            &mut loaded.document,
            "glossary",
            Default::default(),
            None,
            None,
        )?;
        loaded.save_claimed(&claim)?;
    }
    Ok(changed)
}
