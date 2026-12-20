use super::*;
use std::cell::Cell;

thread_local! {
    static WRITTEN: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn record_write(bytes: usize) {
    WRITTEN.set(WRITTEN.get() + bytes);
}

fn paired(root: &Path, repeat: bool) -> Result<(PathBuf, ComicDocument, Journal), IrError> {
    let doc_path = root.join("comic.json");
    let comic = root.join("book.cbz");
    let review = root.join("review.docx");
    let mut doc = ComicDocument::default();
    ir::save_doc(&doc, &doc_path)?;
    if !repeat {
        doc.stages
            .insert("export".into(), json!({"identity":"new"}));
    }
    ir::write_text(&comic, "old comic")?;
    ir::write_text(&review, "old review")?;
    ir::write_text(workspace::suffix(&comic, ".revayat-part")?, "new comic")?;
    ir::write_text(workspace::suffix(&review, ".revayat-part")?, "new review")?;
    let record = write(
        &doc_path,
        &comic,
        BTreeMap::from([
            ("book.cbz".into(), ir::sha256_bytes(b"new comic")),
            (REVIEW_ENTRY.into(), ir::sha256_bytes(b"new review")),
        ]),
        json!({"format":"cbz","review_destination":review}),
        json!({}),
        &doc,
        BTreeMap::new(),
    )?;
    Ok((doc_path, doc, record))
}

#[test]
fn resume_rollback_contract() -> Result<(), IrError> {
    for repeat in [false, true] {
        for restored in 0..=2 {
            let temp = tempfile::tempdir()?;
            let (doc_path, _, mut record) = paired(temp.path(), repeat)?;
            promote(&doc_path, &mut record)?;
            progress(&doc_path, &mut record, "rolling-back", None)?;
            for name in record.previous.keys().rev().take(restored) {
                let (target, _, backup) = locations(&record, name)?;
                fs::rename(backup, target)?;
            }
            let mut resumed = read(&doc_path)?.ok_or_else(|| bad("missing fixture journal"))?;
            assert_eq!(resume(&doc_path, &mut resumed)?, Recovery::RolledBack);
            assert_eq!(
                fs::read_to_string(temp.path().join("book.cbz"))?,
                "old comic"
            );
            assert_eq!(
                fs::read_to_string(temp.path().join("review.docx"))?,
                "old review"
            );
            assert_eq!(ir::sha256_file(&doc_path)?, record.document);
            assert!(read(&doc_path)?.is_none());
            assert!(!checkpoint_path(&doc_path)?.exists());
        }
    }

    let temp = tempfile::tempdir()?;
    let (doc_path, _, mut record) = paired(temp.path(), false)?;
    promote(&doc_path, &mut record)?;
    progress(&doc_path, &mut record, "rolling-back", None)?;
    let (_, _, backup) = locations(&record, REVIEW_ENTRY)?;
    ir::write_text(&backup, "foreign backup")?;
    assert!(resume(&doc_path, &mut record).is_err());
    assert_eq!(fs::read_to_string(&backup)?, "foreign backup");
    assert!(read(&doc_path)?.is_some());
    Ok(())
}

#[test]
fn journal_volume_contract() -> Result<(), IrError> {
    let measure = |count| -> Result<usize, IrError> {
        WRITTEN.set(0);
        let tmp = tempfile::tempdir()?;
        let out = tmp.path().join("book");
        let stage = workspace::suffix(&out, ".revayat-part")?;
        let doc_path = tmp.path().join("comic.json");
        let mut doc = ComicDocument::default();
        ir::save_doc(&doc, &doc_path)?;
        doc.stages.insert("export".into(), json!({"pages":count}));
        let mut published = BTreeMap::new();
        let payload = "synthetic".repeat(128);
        for index in 0..count {
            let name = format!("{index:04}.png");
            ir::write_text(out.join(&name), "previous")?;
            ir::write_text(stage.join(&name), &payload)?;
            published.insert(name, ir::sha256_bytes(payload.as_bytes()));
        }
        let mut record = write(
            &doc_path,
            &out,
            published,
            json!({"format":"dir"}),
            json!({}),
            &doc,
            BTreeMap::new(),
        )?;
        promote(&doc_path, &mut record)?;
        let cp = fs::read(checkpoint_path(&doc_path)?)?;
        assert!(cp.len() < 1024);
        ir::save_doc(&doc, &doc_path)?;
        finish(&doc_path, &record, true)?;
        assert!(!checkpoint_path(&doc_path)?.exists());
        Ok(WRITTEN.get())
    };
    let small = measure(4)?;
    let large = measure(16)?;
    assert!(
        large > small && large < 5 * small,
        "{small} to {large} bytes"
    );

    let tmp = tempfile::tempdir()?;
    let (doc_path, _, mut record) = paired(tmp.path(), true)?;
    promote(&doc_path, &mut record)?;
    let checkpoint = checkpoint_path(&doc_path)?;
    let mut raw: Value = serde_json::from_slice(&fs::read(&checkpoint)?)?;
    raw["intent"] = json!(ir::sha256_bytes(b"different generation"));
    ir::write_bytes(&checkpoint, &ir::json_bytes(&raw)?)?;
    assert!(read(&doc_path).is_err());
    assert!(finish(&doc_path, &record, true).is_err());
    assert!(path_for(&doc_path)?.exists() && checkpoint.exists());
    Ok(())
}

#[test]
fn resume_rollback_contract_legacy_requires_every_expected_backup() -> Result<(), IrError> {
    for lost in [false, true] {
        let temp = tempfile::tempdir()?;
        let (doc_path, _, mut record) = paired(temp.path(), false)?;
        record.transaction.clear();
        record.schema = 3;
        record.intent = intent(&record)?;
        record.progress_hash = progress_hash(&record)?;
        persist(&doc_path, &record)?;
        promote(&doc_path, &mut record)?;
        let (target, _, backup) = locations(&record, REVIEW_ENTRY)?;
        unlink(&target)?;
        if lost {
            unlink(&backup)?;
        }
        let mut resumed = read(&doc_path)?.ok_or_else(|| bad("missing legacy journal"))?;
        if lost {
            assert!(resume(&doc_path, &mut resumed).is_err());
            assert_eq!(fs::read_to_string(&record.destination)?, "new comic");
            assert!(read(&doc_path)?.is_some());
        } else {
            assert_eq!(resume(&doc_path, &mut resumed)?, Recovery::RolledBack);
            assert_eq!(fs::read_to_string(&record.destination)?, "old comic");
            assert_eq!(fs::read_to_string(&target)?, "old review");
        }
    }
    Ok(())
}
