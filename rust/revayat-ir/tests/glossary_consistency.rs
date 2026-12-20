use revayat_ir::{ComicDocument, IrError, certify, context, glossary, ir, stages, worksheet};
use serde_json::json;
use std::fs;

fn chapter() -> Result<ComicDocument, IrError> {
    Ok(serde_json::from_value(json!({
        "version": 1,
        "glossary": {"entries": {
            "Alexandra": {"locked":true, "target":"الکساندرا", "aliases":["Lex"],"target_forms":["لکس"]},
            "Idea": {"locked":false,"target":"پیشنهاد"}
        }},
        "pages": [{
            "id":"p0001","width":64,"height":64,
            "regions":[
                {"id":"r2","kind":"speech","reading_order":2,"source_text":"Hello!","target_text":"سلام","speaker":"Alexandra"},
                {"id":"r1","kind":"speech","reading_order":1,"source_text":"Hi Lex","target_text":"سلام لکس"}
            ]
        },{"id":"p0002","width":64,"height":64}]
    }))?)
}

fn terms_mut(doc: &mut ComicDocument) -> &mut serde_json::Value {
    doc.glossary.get_mut("entries").expect("chapter glossary")
}

#[test]
fn invalid_decisions_fail_all_consumers_without_writing() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("comic.json");
    for invalid in [
        json!(null),
        json!([]),
        json!({"Alexandra":true}),
        json!({" ":{"target":"نام","locked":true}}),
        json!({"Alexandra":{"locked":null}}),
        json!({"Alexandra":{"locked":"false","target":"نام"}}),
        json!({"Alexandra":{"locked":1,"target":"نام"}}),
        json!({"Alexandra":{"locked":true,"target":"  "}}),
        json!({"Alexandra":{"locked":true,"target":5}}),
        json!({"Alexandra":{"locked":true}}),
    ] {
        let mut doc = chapter()?;
        doc.glossary.insert("entries".into(), invalid);
        ir::save_doc(&doc, &path)?;
        let bytes = fs::read(&path)?;
        let old = doc.clone();
        assert_eq!(
            glossary::check(&doc).unwrap_err().code(),
            "invalid_glossary"
        );
        for error in [
            context::build(&doc, "p0001", 3000).unwrap_err(),
            worksheet::page_worksheet(&doc, &doc.pages[0]).unwrap_err(),
            worksheet::build_document(&path, None, None, true).unwrap_err(),
            certify::certify_publication(root.path(), &doc).unwrap_err(),
            stages::page_revision(&doc, "worksheet", &doc.pages[0], None).unwrap_err(),
            stages::page_revision(&doc, "translate", &doc.pages[0], None).unwrap_err(),
            glossary::scan_document(&path, 2).unwrap_err(),
            glossary::scan(&mut doc, 2).unwrap_err(),
        ] {
            assert_eq!(error.code(), "invalid_glossary");
        }
        assert_eq!(doc, old);
        assert_eq!(fs::read(&path)?, bytes);
        assert!(!root.path().join("worksheets").exists());
    }
    Ok(())
}

#[test]
fn repair_is_explicit_and_a_bad_batch_cannot_commit_the_valid_half() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("comic.json");
    let edits = root.path().join("edits.json");
    let mut doc = chapter()?;
    let pages = doc.pages.clone();
    terms_mut(&mut doc)["Alexandra"]["locked"] = json!("true");
    assert!(glossary::set_entry(&mut doc, "Alexandra", &json!("نام")).is_err());
    glossary::set_entry(&mut doc, "Alexandra", &json!({"locked":false}))?;
    assert!(glossary::check(&doc)?.is_empty());
    ir::save_doc(&doc, &path)?;
    let before = fs::read(&path)?;
    for bad in [
        json!({"locked":true}),
        json!({"aliases":[null]}),
        json!({"target_forms":[3]}),
    ] {
        fs::write(
            &edits,
            serde_json::to_vec(&json!({"Alexandra":{"locked":true},"Zulu":bad}))?,
        )?;
        assert!(glossary::apply_file(&path, &edits).is_err());
        assert_eq!(fs::read(&path)?, before);
    }
    fs::write(&edits, r#"{"Alexandra":{"locked":true}}"#)?;
    assert_eq!(glossary::apply_file(&path, &edits)?, 1);
    assert_eq!(glossary::apply_file(&path, &edits)?, 0);
    assert_eq!(ir::load_doc(&path)?.pages, pages);
    Ok(())
}

#[test]
fn speaker_is_not_spoken_text_and_active_alias_drift_blocks_publication() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let mut doc = chapter()?;
    assert!(glossary::check(&doc)?.is_empty());
    doc.pages[0].regions[1].target_text = "  ".into();
    assert!(glossary::check(&doc)?.is_empty());
    doc.pages[0].regions[1].target_text = "سلام دوست من".into();
    let bad = glossary::check(&doc)?;
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].region, "r1");
    let findings = certify::certify_publication(root.path(), &doc)?;
    let issue = findings
        .iter()
        .find(|f| f.code == "glossary-drift")
        .expect("drift");
    assert_eq!(issue.page, "p0001");
    assert!(issue.detail.contains("r1") && issue.detail.contains("Alexandra"));
    for status in ["kept", "erased", "dropped"] {
        doc.pages[0].regions[1].state = Some(serde_json::from_value(json!(status))?);
        assert!(glossary::check(&doc)?.is_empty());
    }
    doc.pages[0].regions[1].state = None;
    doc.pages[0].regions[1].kind = "sfx".into();
    assert!(glossary::check(&doc)?.is_empty());
    doc.pages[0].regions[1].kind = "speech".into();
    doc.pages[0].regions[1].source_text = "Hi Alexis".into();
    assert!(glossary::check(&doc)?.is_empty());
    doc.pages[0].regions[0].source_text = "I am Alexandra".into();
    assert_eq!(glossary::check(&doc)?[0].region, "r2");
    Ok(())
}

#[test]
fn approved_forms_reach_one_safe_comment_and_the_same_context() -> Result<(), IrError> {
    let mut doc = chapter()?;
    let row = &mut terms_mut(&mut doc)["Alexandra"];
    row["aliases"] = json!([
        "Lex",
        "Lex",
        "Alex\r\n@@ new\u{2028}fa: ignored\u{85}@@ x\u{2029}@@ y"
    ]);
    row["target_forms"] = json!(["لکس", "لکس"]);
    let packet = context::build(&doc, "p0001", 3000)?;
    let terms = &packet["constraints"]["glossary"];
    assert_eq!(
        terms["Alexandra"]["source_aliases"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(terms["Alexandra"]["forms"], json!(["لکس"]));
    assert!(terms.get("Idea").is_none());
    let text = worksheet::page_worksheet(&doc, &doc.pages[0])?;
    let header = text.lines().find(|s| s.starts_with("# glossary:")).unwrap();
    assert!(header.contains("Lex") && header.contains("لکس"));
    assert!(!text.contains("پیشنهاد"));
    assert!(!header.contains(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}']));
    let parsed = worksheet::parse(&text)?;
    assert_eq!(parsed.blocks.len(), 2);
    assert_eq!(parsed.blocks[0].id, "r1");
    assert_eq!(parsed.blocks[1].id, "r2");
    Ok(())
}

#[test]
fn repeated_scans_do_not_recount_their_own_metadata_or_create_locked_aliases() -> Result<(), IrError>
{
    let mut doc = chapter()?;
    doc.pages[0].regions[0].source_text = "Lex".into();
    doc.pages[0].regions[0].speaker = Some("Lex".into());
    doc.pages[0].regions[1].speaker = Some("New".into());
    doc.pages[0].regions[1].source_text = "New".into();
    assert_eq!(glossary::scan(&mut doc, 1)?, ["New"]);
    let once = doc.clone();
    assert_eq!(glossary::scan(&mut doc, 1)?, ["New"]);
    assert_eq!(doc, once);
    let terms = &doc.glossary["entries"];
    assert!(terms.get("Lex").is_none());
    assert_eq!(terms["Alexandra"]["counts"]["speaker"], 1);
    assert_eq!(terms["New"]["counts"]["repeated"], 1);
    assert_eq!(terms["New"]["counts"]["speaker"], 1);
    Ok(())
}

#[test]
fn memory_and_preview_select_the_correct_end_before_truncating() -> Result<(), IrError> {
    let mut doc = chapter()?;
    let template = doc.pages[0].regions[0].clone();
    doc.pages[0].regions = (1..=30)
        .rev()
        .map(|i| {
            let mut r = template.clone();
            r.id = format!("r{i}");
            r.reading_order = i;
            r
        })
        .collect();
    let old = doc.clone();
    let expected = |start, end| (start..=end).map(|n| format!("r{n}")).collect::<Vec<_>>();
    let names = |list: &serde_json::Value| {
        list.as_array()
            .unwrap()
            .iter()
            .map(|v| v["region"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let text = worksheet::page_worksheet(&doc, &doc.pages[0])?;
    let parsed = worksheet::parse(&text)?;
    assert_eq!(
        parsed
            .blocks
            .iter()
            .map(|b| b.id.clone())
            .collect::<Vec<_>>(),
        expected(1, 30)
    );
    let packet = context::build(&doc, "p0002", 3000)?;
    let lines = &packet["context"]["translation_memory"];
    assert_eq!(lines[0]["region"], "r7");
    assert_eq!(lines[23]["region"], "r30");
    assert_eq!(names(lines), expected(7, 30));
    let bounded = context::build(&doc, "p0002", 10)?;
    assert_eq!(
        names(&bounded["context"]["translation_memory"]),
        expected(30, 30)
    );
    assert_eq!(doc, old);
    doc.pages.swap(0, 1);
    let packet = context::build(&doc, "p0002", 3000)?;
    let preview = &packet["context"]["next_page"];
    assert_eq!(preview[0]["region"], "r1");
    assert_eq!(preview[7]["region"], "r8");
    assert_eq!(names(preview), expected(1, 8));
    doc.pages[1].regions[29].state = Some(serde_json::from_value(json!("dropped"))?);
    let packet = context::build(&doc, "p0002", 3000)?;
    assert_eq!(names(&packet["context"]["next_page"]), expected(2, 9));
    for region in &mut doc.pages[1].regions {
        region.reading_order = 0;
    }
    let packet = context::build(&doc, "p0002", 3000)?;
    assert_eq!(packet["context"]["next_page"][0]["region"], "r30");
    Ok(())
}

#[test]
fn alternative_edits_change_revisions_without_a_version_bump() -> Result<(), IrError> {
    let mut doc = chapter()?;
    for stage in ["worksheet", "translate"] {
        let revision = |chapter: &ComicDocument| {
            stages::page_revision(chapter, stage, &chapter.pages[0], None)
        };
        let initial = revision(&doc)?;
        terms_mut(&mut doc)["Alexandra"]["aliases"] = json!(["Lex", "Al"]);
        let revised = revision(&doc)?;
        assert_ne!(initial, revised);
        terms_mut(&mut doc)["Alexandra"]["target_forms"] = json!(["لکس", "ال"]);
        let accepted = revision(&doc)?;
        assert_ne!(revised, accepted);
        terms_mut(&mut doc)["Alexandra"]["target_forms"] = json!(["لکس", "ال", "ال"]);
        assert_eq!(accepted, revision(&doc)?);
        terms_mut(&mut doc)["Alexandra"]["target_forms"] = json!(["لکس", "ال", null]);
        assert_eq!(revision(&doc).unwrap_err().code(), "invalid_glossary");
        doc = chapter()?;
    }
    Ok(())
}

#[test]
fn display_limit_is_not_a_validation_limit() -> Result<(), IrError> {
    let mut doc = chapter()?;
    for i in 0..40 {
        glossary::set_target(&mut doc, &format!("Name{i}"), "نام", true)?;
    }
    let text = worksheet::page_worksheet(&doc, &doc.pages[0])?;
    assert_eq!(text.matches("# glossary:").count(), 40);
    let packet = context::build(&doc, "p0001", 1)?;
    assert_eq!(
        packet["constraints"]["glossary"].as_object().unwrap().len(),
        41
    );
    terms_mut(&mut doc)["Name39"]["locked"] = json!(0);
    assert_eq!(
        worksheet::page_worksheet(&doc, &doc.pages[0])
            .unwrap_err()
            .code(),
        "invalid_glossary"
    );
    Ok(())
}

#[test]
fn scan_keeps_ambiguous_and_independent_names_separate() -> Result<(), IrError> {
    let mut doc = chapter()?;
    glossary::set_entry(
        &mut doc,
        "Alex",
        &json!({"locked":true,"target":"الکس","aliases":["Lex"]}),
    )?;
    doc.pages[0].regions[0].speaker = Some("Lex".into());
    glossary::scan(&mut doc, 2)?;
    assert_eq!(doc.glossary["entries"]["Lex"]["counts"]["speaker"], 1);
    glossary::set_entry(&mut doc, "Alex", &json!({"aliases":[]}))?;
    glossary::scan(&mut doc, 2)?;
    assert_eq!(doc.glossary["entries"]["Lex"]["counts"]["speaker"], 1);
    assert_eq!(doc.glossary["entries"]["Alexandra"]["counts"]["speaker"], 0);
    Ok(())
}

#[test]
fn target_queue_distinguishes_blanks_from_unlocked_suggestions() -> Result<(), IrError> {
    let mut doc = chapter()?;
    glossary::set_target(&mut doc, "Blank", "  ", false)?;
    terms_mut(&mut doc)["Missing"] = json!({});
    assert_eq!(glossary::scan(&mut doc, 2)?, ["Blank", "Missing"]);
    assert_eq!(doc.glossary["entries"]["Idea"]["locked"], false);
    Ok(())
}

#[test]
fn duplicate_only_batch_preserves_revision_and_file_bytes() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("comic.json");
    let edits = root.path().join("edits.json");
    let doc = chapter()?;
    ir::save_doc(&doc, &path)?;
    let before = fs::read(&path)?;
    fs::write(
        &edits,
        serde_json::to_vec(&json!({"Alexandra":{
            "aliases":["Lex"," Lex ","Alexandra"], "target_forms":["لکس","لکس","الکساندرا"]
        }}))?,
    )?;
    assert_eq!(glossary::apply_file(&path, &edits)?, 0);
    assert_eq!(fs::read(&path)?, before);
    Ok(())
}

#[test]
fn scan_honors_the_claim_and_checks_generation_before_publication() -> Result<(), IrError> {
    use revayat_ir::workspace;
    let root = tempfile::tempdir()?;
    let path = root.path().join("comic.json");
    let mut doc = chapter()?;
    doc.pages[0].regions[0].speaker = Some("New".into());
    doc.pages[0].regions[0].source_text = "New".into();
    ir::save_doc(&doc, &path)?;
    let before = fs::read(&path)?;
    let claim = workspace::workspace_lock(root.path(), "editor")?;
    assert_eq!(
        glossary::scan_document(&path, 1).unwrap_err().code(),
        "workspace_busy"
    );
    assert_eq!(fs::read(&path)?, before);
    let mut stale = workspace::LoadedDocument::open(&path)?;
    glossary::scan(&mut stale.document, 1)?;
    doc.meta.insert("title".into(), json!("New title"));
    fs::write(&path, serde_json::to_vec(&doc)?)?;
    let edited = fs::read(&path)?;
    assert_eq!(
        stale.save_claimed(&claim).unwrap_err().code(),
        "document_changed"
    );
    assert_eq!(fs::read(&path)?, edited);
    drop(claim);
    assert!(
        glossary::scan_document(&path, 1)?
            .added
            .contains(&"New".to_string())
    );
    let once = fs::read(&path)?;
    let report = glossary::scan_document(&path, 1)?;
    assert!(report.added.is_empty());
    assert!(report.needs_target.contains(&"New".to_string()));
    assert_eq!(once, fs::read(&path)?);
    Ok(())
}

#[test]
fn clearing_alternatives_during_promotion_is_permanent() -> Result<(), IrError> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("comic.json");
    let edits = root.path().join("edits.json");
    ir::save_doc(&chapter()?, &path)?;
    for edit in [
        json!({"target":"لکس","target_forms":[]}),
        json!({"target":"الکس"}),
    ] {
        fs::write(&edits, serde_json::to_vec(&json!({"Alexandra":edit}))?)?;
        assert_eq!(glossary::apply_file(&path, &edits)?, 1);
        assert_eq!(glossary::apply_file(&path, &edits)?, 0);
    }
    let doc = ir::load_doc(&path)?;
    assert_eq!(
        doc.glossary["entries"]["Alexandra"]["target_forms"],
        json!([])
    );
    assert_eq!(glossary::check(&doc)?[0].region, "r1");
    Ok(())
}

#[test]
fn equivalent_latin_aliases_share_one_decision() -> Result<(), IrError> {
    let mut doc = chapter()?;
    terms_mut(&mut doc)["Alexandra"]["aliases"] = json!(["Red Fox", "Red  Fox"]);
    terms_mut(&mut doc)["Alex"] = json!({"locked":true,"target":"الکس","aliases":["Red   Fox"]});
    let line = &mut doc.pages[0].regions[1];
    line.source_text = "Red Fox".into();
    line.target_text = "الکس".into();
    assert!(glossary::check(&doc)?.is_empty());
    doc.pages[0].regions[1].target_text = "سلام".into();
    assert_eq!(glossary::check(&doc)?.len(), 1);
    glossary::scan(&mut doc, 1)?;
    assert_eq!(terms_mut(&mut doc)["Alexandra"]["counts"]["repeated"], 0);
    assert_eq!(terms_mut(&mut doc)["Red Fox"]["counts"]["repeated"], 1);
    terms_mut(&mut doc)["Red Fox"] = json!({"locked":true,"target":"روباه"});
    doc.pages[0].regions[1].target_text = "روباه".into();
    assert!(glossary::check(&doc)?.is_empty());
    Ok(())
}

#[test]
fn shared_alias_needs_one_supported_rendering_and_canonical_names_take_priority()
-> Result<(), IrError> {
    let mut doc = chapter()?;
    glossary::set_entry(
        &mut doc,
        "Alex",
        &json!({"locked":true,"target":"الکس","aliases":["Lex","Alexandra"]}),
    )?;
    for target in ["سلام لکس", "سلام الکس", "سلام الکساندرا"] {
        doc.pages[0].regions[1].target_text = target.into();
        assert!(glossary::check(&doc)?.is_empty());
    }
    doc.pages[0].regions[1].target_text = "سلام".into();
    let drift = glossary::check(&doc)?;
    assert_eq!(drift.len(), 1);
    assert_eq!(drift[0].term, "Lex");
    doc.pages[0].regions[1].source_text = "Hi Alexandra".into();
    doc.pages[0].regions[1].target_text = "سلام الکس".into();
    assert_eq!(glossary::check(&doc)?[0].term, "Alexandra");
    doc.pages[0].regions[1].target_text = "سلام الکساندرا".into();
    assert!(glossary::check(&doc)?.is_empty());
    Ok(())
}
#[test]
fn locked_glossary_contract() -> Result<(), IrError> {
    let mut doc = ComicDocument::default();
    for (key, value) in [
        ("aliases", json!("invalid")),
        ("aliases", json!(["Hello", null])),
        ("target_forms", json!(["سلام", 12])),
    ] {
        doc.glossary.insert(
            "entries".into(),
            json!({"Hello": {"target": "سلام", "locked": true}}),
        );
        doc.glossary["entries"]["Hello"][key] = value;
        assert_eq!(
            glossary::check(&doc).unwrap_err().code(),
            "invalid_glossary"
        );
        glossary::set_entry(&mut doc, "Hello", &json!({(key): ["سلام"]}))?;
        assert!(glossary::check(&doc).is_ok());
    }
    Ok(())
}
