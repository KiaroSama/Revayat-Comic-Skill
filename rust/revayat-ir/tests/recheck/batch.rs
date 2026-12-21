use revayat_ir::{ComicDocument, IrError, PageRecord, batch, ir};
use serde_json::json;
use std::{fs, io::Cursor, path::Path};

pub(super) fn content_asset(
    root: &Path,
    directory: &str,
    id: &str,
    color: u8,
) -> Result<String, IrError> {
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 5, image::Rgb([color; 3])))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| IrError::refused("fixture", error.to_string()))?;
    let bytes = bytes.into_inner();
    let name = format!("{directory}/{id}-{}.png", ir::sha256_bytes(&bytes));
    ir::write_bytes(root.join(&name), &bytes)?;
    Ok(name)
}

pub(super) fn batch_chapter(root: &Path, processed: bool) -> Result<ComicDocument, IrError> {
    let mut doc = ComicDocument::default();
    for index in 0..2 {
        let id = ir::page_id_for(index);
        let image = content_asset(root, "pages", &id, index as u8)?;
        let mut page = ir::new_page(
            &id,
            index,
            &image,
            4,
            5,
            ir::sha256_file(root.join(&image))?,
        );
        if processed {
            let region_id = ir::region_id_for(&id, 1);
            let mut region = ir::new_region(
                &region_id,
                [0., 0., 4., 5.],
                "speech",
                "horizontal",
                "reader",
                1.,
            )?;
            region.mask = Some(content_asset(root, "masks", &region_id, 10)?);
            region.extra.insert(
                "crop".into(),
                json!(content_asset(root, "crops", &region_id, 11)?),
            );
            page.regions.push(region);
            page.cleaned = Some(content_asset(root, "clean", &id, 12)?);
            page.rendered = Some(content_asset(root, "rendered", &id, 13)?);
            for (field, directory, stem, color) in [
                ("mask", "masks", id.clone(), 14),
                ("clean_mask", "clean", format!("{id}-mask"), 15),
                ("authorized_mask", "rendered", format!("{id}-mask"), 16),
                ("overview", "sheets", id.clone(), 17),
            ] {
                page.extra.insert(
                    field.into(),
                    json!(content_asset(root, directory, &stem, color)?),
                );
            }
            page.extra.insert(
                "sheets".into(),
                json!([content_asset(root, "sheets", &format!("{id}-sheet-1"), 18)?]),
            );
        }
        doc.pages.push(page);
    }
    ir::save_doc(&doc, root.join("comic.json"))?;
    Ok(doc)
}

fn page_asset_names(page: &PageRecord) -> Vec<&str> {
    let mut names = vec![page.image.as_str()];
    names.extend(page.cleaned.as_deref());
    names.extend(page.rendered.as_deref());
    for field in ["mask", "clean_mask", "authorized_mask", "overview"] {
        names.extend(page.extra.get(field).and_then(serde_json::Value::as_str));
    }
    names.extend(
        page.extra
            .get("sheets")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str),
    );
    for region in &page.regions {
        names.extend(region.mask.as_deref());
        names.extend(region.extra.get("crop").and_then(serde_json::Value::as_str));
    }
    names
}

#[test]
fn shards_preserve_current_rust_content_addressed_artifacts_and_replay() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let doc = batch_chapter(tmp.path(), true)?;
    batch::plan_shards(tmp.path(), 2, None)?;
    let batch = tmp.path().join("batch");
    for (index, page) in doc.pages.iter().enumerate() {
        let worker = batch.join(format!("shard-{:03}", index + 1));
        for name in page_asset_names(page) {
            assert_eq!(
                fs::read(worker.join(name))?,
                fs::read(tmp.path().join(name))?,
                "missing {name}"
            );
        }
    }
    let worker = batch.join("shard-001");
    let worker_doc = worker.join("comic.json");
    let mut changed = ir::load_doc(&worker_doc)?;
    changed.pages[0].rendered = Some(content_asset(&worker, "rendered", "p0001", 19)?);
    changed.pages[0].extra.insert(
        "authorized_mask".into(),
        json!(content_asset(&worker, "rendered", "p0001-mask", 20)?),
    );
    ir::save_doc(&changed, &worker_doc)?;
    batch::merge_shards(&batch, tmp.path())?;
    let merged = ir::load_doc(tmp.path().join("comic.json"))?;
    assert_eq!(merged.pages[0], changed.pages[0]);
    for name in page_asset_names(&changed.pages[0]) {
        assert_eq!(
            fs::read(worker.join(name))?,
            fs::read(tmp.path().join(name))?
        );
    }
    let committed = fs::read(tmp.path().join("comic.json"))?;
    batch::merge_shards(&batch, tmp.path())?;
    assert_eq!(fs::read(tmp.path().join("comic.json"))?, committed);
    Ok(())
}

#[test]
fn shard_merge_preserves_imported_paper_dimensions() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let chapter = tmp.path().join("comic.json");
    let mut doc = batch_chapter(tmp.path(), false)?;
    let paper = json!([48.0, 60.0]);
    doc.pages[0]
        .extra
        .insert("pdf_points".into(), paper.clone());
    ir::save_doc(&doc, &chapter)?;
    let before = fs::read(&chapter)?;

    batch::plan_shards(tmp.path(), 2, None)?;
    let batch = tmp.path().join("batch");
    let worker = batch.join("shard-001/comic.json");
    let mut local = ir::load_doc(&worker)?;
    for changed in [None, Some(json!([60.0, 48.0]))] {
        local.pages[0].extra.remove("pdf_points");
        if let Some(changed) = changed {
            local.pages[0].extra.insert("pdf_points".into(), changed);
        }
        ir::save_doc(&local, &worker)?;
        assert_eq!(
            batch::merge_shards(&batch, tmp.path())
                .err()
                .map(|error| error.code()),
            Some("page_identity")
        );
        assert_eq!(fs::read(&chapter)?, before);
    }

    local.pages[0].extra.insert("pdf_points".into(), paper);
    local.pages[0].notes.push(json!("Reviewed lettering"));
    ir::save_doc(&local, &worker)?;
    batch::merge_shards(&batch, tmp.path())?;
    assert_eq!(ir::load_doc(&chapter)?.pages[0], local.pages[0]);
    Ok(())
}

#[test]
fn shards_refuse_cross_page_authorized_mask_before_publication() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    batch_chapter(tmp.path(), false)?;
    batch::plan_shards(tmp.path(), 2, None)?;
    let batch = tmp.path().join("batch");
    let worker = batch.join("shard-001");
    let worker_doc = worker.join("comic.json");
    let mut local = ir::load_doc(&worker_doc)?;
    let foreign = content_asset(&worker, "rendered", "p0002-mask", 21)?;
    local.pages[0]
        .extra
        .insert("authorized_mask".into(), json!(foreign));
    ir::save_doc(&local, worker_doc)?;
    let before = fs::read(tmp.path().join("comic.json"))?;
    assert_eq!(
        batch::merge_shards(&batch, tmp.path())
            .err()
            .map(|error| error.code()),
        Some("unsafe_asset")
    );
    assert_eq!(fs::read(tmp.path().join("comic.json"))?, before);
    assert!(!tmp.path().join(foreign).exists());
    Ok(())
}

#[test]
fn legacy_shards_contract() -> Result<(), IrError> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut canonical = serde_json::to_value(batch_chapter(root, false)?)?;
    canonical["meta"]["stage_seq"] = json!(9);
    let mut legacy = canonical.clone();
    let fields = legacy
        .as_object_mut()
        .ok_or_else(|| IrError::refused("fixture", "document object"))?;
    let version = fields
        .remove("version")
        .ok_or_else(|| IrError::refused("fixture", "version"))?;
    fields.insert("schema_version".into(), version);
    assert_eq!(
        batch::shared_digest(&legacy, false)?,
        batch::shared_digest(&canonical, false)?
    );
    let path = root.join("comic.json");
    ir::write_bytes(&path, &ir::json_bytes(&legacy)?)?;
    batch::plan_shards(root, 2, None)?;
    let batch = root.join("batch");
    let worker = batch.join("shard-001/comic.json");
    let mut edited = ir::load_doc(&worker)?;
    edited.pages[0].notes.push(json!("worker note"));
    ir::save_doc(&edited, &worker)?;
    batch::merge_shards(&batch, root)?;
    assert_eq!(ir::load_doc(&path)?.pages[0].notes, [json!("worker note")]);
    batch::merge_shards(&batch, root)?;

    let mut worker_raw: serde_json::Value = serde_json::from_slice(&fs::read(&worker)?)?;
    worker_raw["schema_version"] = json!(1);
    ir::write_bytes(&worker, &ir::json_bytes(&worker_raw)?)?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "schema"
    );
    worker_raw
        .as_object_mut()
        .ok_or_else(|| IrError::refused("fixture", "document object"))?
        .remove("schema_version");
    worker_raw["meta"]["sfx_policy"] = json!("translate");
    ir::write_bytes(&worker, &ir::json_bytes(&worker_raw)?)?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "shared_drift"
    );
    Ok(())
}

#[test]
fn shard_assets_contract() -> Result<(), IrError> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let mut doc = batch_chapter(root, true)?;
    let page = &mut doc.pages[0];
    let mut paths = Vec::new();
    for (edition, color) in [("balloons", 52), ("all-lettering", 53)] {
        let image = content_asset(root, "clean", &page.id, color)?;
        let mask = content_asset(root, "clean", &format!("{}-mask", page.id), color + 2)?;
        let editions = page
            .extra
            .entry("cleanup_editions")
            .or_insert_with(|| json!({}));
        editions[edition] = json!({
            "edition": edition, "image":image, "image_sha256":ir::sha256_file(root.join(&image))?,
            "mask":mask, "mask_sha256":ir::sha256_file(root.join(&mask))?, "input":"fixture",
        });
        paths.extend([image, mask]);
    }
    let region = &mut page.regions[0];
    let ink = format!("reviewed-masks/{}.png", region.id);
    let external = format!("reviewed-external-ink/{}.png", region.id);
    let background = format!("reviewed-external-ink/{}-background.png", region.id);
    let keep_id = ir::region_id_for(&page.id, 2);
    let keep = format!("reviewed-keeps/{keep_id}.png");
    for path in [&ink, &external, &background, &keep] {
        ir::write_bytes(root.join(path), &fs::read(root.join(&page.image))?)?;
    }
    let hash = ir::sha256_file(root.join(&ink))?;
    region.extra.insert(
        "reviewed_ink".into(),
        json!({"path":ink,"sha256":hash,"bounds":[0,0,4,5]}),
    );
    region.extra.insert("reviewed_external_ink".into(), json!({
        "path":external,"sha256":hash,"bounds":[0,0,4,5],"source_sha256":page.sha256,"region_id":region.id,
        "background":{"path":background,"sha256":hash}
    }));
    let mut kept = ir::new_region(
        &keep_id,
        [0., 0., 4., 5.],
        "sfx",
        "horizontal",
        "reader",
        1.,
    )?;
    kept.extra.insert("reviewed_keep".into(), json!({
        "path":keep,"sha256":hash,"text_bounds":[0,0,4,5],"source_sha256":page.sha256,"gloss_id":region.id,"ink_sha256":hash
    }));
    page.regions.push(kept);
    paths.extend([ink, external, background.clone(), keep]);
    ir::save_doc(&doc, root.join("comic.json"))?;
    batch::plan_shards(root, 2, None)?;
    let batch = root.join("batch");
    let worker = batch.join("shard-001");
    for path in &paths {
        assert_eq!(fs::read(root.join(path))?, fs::read(worker.join(path))?);
        assert!(!batch.join("shard-002").join(path).exists());
    }
    batch::merge_shards(&batch, root)?;
    let before = fs::read(root.join("comic.json"))?;
    ir::write_bytes(worker.join(&background), b"tampered")?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "asset_digest"
    );
    assert_eq!(fs::read(root.join("comic.json"))?, before);
    Ok(())
}

#[test]
fn shard_fonts_contract() -> Result<(), IrError> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let mut doc = batch_chapter(root, false)?;
    let font = "fonts/face.ttf";
    let bytes = include_bytes!("../../../../skills/revayat-comic/assets/fonts/Vazir-Regular.ttf");
    ir::write_bytes(root.join(font), bytes)?;
    ir::write_bytes(root.join("fonts/unbound.ttf"), bytes)?;
    doc.meta.insert(
        "lettering_fonts".into(),
        json!({"reader":{"path":font,"sha256":ir::sha256_bytes(bytes)}}),
    );
    ir::save_doc(&doc, root.join("comic.json"))?;
    batch::plan_shards(root, 2, None)?;
    let batch = root.join("batch");
    for shard in ["shard-001", "shard-002"] {
        assert_eq!(fs::read(batch.join(shard).join(font))?.as_slice(), bytes);
        assert!(!batch.join(shard).join("fonts/unbound.ttf").exists());
    }
    batch::merge_shards(&batch, root)?;
    let worker = batch.join("shard-001").join(font);
    fs::remove_file(&worker)?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "invalid_font"
    );
    ir::write_bytes(&worker, bytes)?;
    ir::write_bytes(root.join(font), b"changed")?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "invalid_font"
    );
    Ok(())
}

#[test]
fn worksheet_index_contract() -> Result<(), IrError> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let mut doc = batch_chapter(root, false)?;
    let worksheets = root.join("worksheets");
    for i in 0..20 {
        let id = ir::page_id_for(i);
        if i >= doc.pages.len() {
            let image = content_asset(root, "pages", &id, i as u8)?;
            doc.pages.push(ir::new_page(
                &id,
                i,
                &image,
                4,
                5,
                ir::sha256_file(root.join(&image))?,
            ));
        }
        ir::write_text(worksheets.join(format!("{id}.draft.locale.txt")), "draft")?;
        ir::write_text(worksheets.join(format!("{id}.done.txt")), "answer")?;
    }
    ir::write_text(worksheets.join("p0001other.txt"), "unowned")?;
    ir::write_text(worksheets.join("p0001.ignore"), "ignored")?;
    ir::save_doc(&doc, root.join("comic.json"))?;
    batch::plan_shards(root, 2, None)?;
    let batch = root.join("batch");
    assert_eq!(
        fs::read_dir(batch.join("shard-001/worksheets"))?.count(),
        20
    );
    assert_eq!(
        fs::read_dir(batch.join("shard-002/worksheets"))?.count(),
        20
    );
    let changed = worksheets.join("p0001.done.txt");
    ir::write_text(&changed, "changed")?;
    assert_eq!(
        batch::merge_shards(&batch, root).unwrap_err().code(),
        "snapshot_drift"
    );
    ir::write_text(&changed, "answer")?;
    #[cfg(unix)]
    {
        let worker = batch.join("shard-001/worksheets/p0001.done.txt");
        fs::remove_file(&worker)?;
        std::os::unix::fs::symlink(&changed, &worker)?;
        assert_eq!(
            batch::merge_shards(&batch, root).unwrap_err().code(),
            "unsafe_asset"
        );
    }
    Ok(())
}
