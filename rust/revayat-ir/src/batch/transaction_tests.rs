use super::*;
use std::cell::RefCell;

thread_local! {
    static LISTINGS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn record_listing(path: &Path) {
    LISTINGS.with(|paths| paths.borrow_mut().push(path.to_owned()));
}

#[test]
fn worksheet_index_contract_lists_each_root_once_per_phase() -> Result<(), IrError> {
    let temp = tempfile::tempdir()?;
    let root = fs::canonicalize(temp.path())?;
    let worksheets = root.join("worksheets");
    fs::create_dir(root.join("pages"))?;
    let mut doc = ComicDocument::default();
    for index in 0..20 {
        let id = ir::page_id_for(index);
        let path = format!("pages/{id}.png");
        image::RgbImage::new(8, 8)
            .save(root.join(&path))
            .map_err(|error| bad("fixture", error.to_string()))?;
        doc.pages.push(ir::new_page(
            &id,
            index,
            &path,
            8,
            8,
            ir::sha256_file(root.join(&path))?,
        ));
        ir::write_text(worksheets.join(format!("{id}.draft.locale.txt")), "draft")?;
        ir::write_text(worksheets.join(format!("{id}.done.txt")), "answer")?;
    }
    ir::save_doc(&doc, root.join("comic.json"))?;
    let take_worksheets = || {
        LISTINGS.with(|paths| {
            paths
                .take()
                .into_iter()
                .filter(|path| path.ends_with("worksheets"))
                .collect::<Vec<_>>()
        })
    };
    plan_shards(&root, 2, None)?;
    assert_eq!(take_worksheets(), vec![worksheets.clone(); 3]);
    let batch = root.join("batch");
    merge_shards(&batch, &root)?;
    assert_eq!(
        take_worksheets(),
        [
            batch.join("shard-001/worksheets"),
            batch.join("shard-002/worksheets"),
            worksheets,
        ]
    );
    Ok(())
}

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
