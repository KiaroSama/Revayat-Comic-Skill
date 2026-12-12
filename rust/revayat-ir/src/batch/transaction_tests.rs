use super::*;

#[test]
fn failed_document_commit_rolls_back_existing_and_new_assets() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let worker = tempfile::tempdir()?;
    let doc_path = root.path().join("comic.json");
    ir::save_doc(&ComicDocument::default(), &doc_path)?;
    let mut loaded = workspace::LoadedDocument::open(&doc_path)?;
    ir::write_text(root.path().join("existing.txt"), "previous")?;
    ir::write_text(worker.path().join("existing.txt"), "worker update")?;
    ir::write_text(worker.path().join("new.txt"), "new worker asset")?;
    let pending = ["existing.txt", "new.txt"]
        .into_iter()
        .map(|name| (root.path().join(name), worker.path().join(name)))
        .collect();
    let mut concurrent = loaded.document.clone();
    concurrent
        .meta
        .insert("title".into(), json!("newer canonical answer"));
    let concurrent = ir::json_bytes(&concurrent)?;
    ir::write_bytes(&doc_path, &concurrent)?;
    let claim = workspace::workspace_lock(root.path(), "merge-test")?;
    assert_eq!(
        publish(root.path(), &mut loaded, &claim, &pending)
            .err()
            .map(|error| error.code()),
        Some("document_changed")
    );
    assert_eq!(
        fs::read_to_string(root.path().join("existing.txt"))?,
        "previous"
    );
    assert!(!root.path().join("new.txt").exists());
    assert_eq!(fs::read(doc_path)?, concurrent);
    assert!(fs::read_dir(root.path())?.all(|entry| {
        entry.is_ok_and(|entry| {
            !entry
                .file_name()
                .to_string_lossy()
                .starts_with(".revayat-merge-")
        })
    }));
    Ok(())
}
