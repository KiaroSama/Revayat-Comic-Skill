use revayat_ir::{PageRecord, ir};
use serde_json::json;

fn page(raw: bool) -> PageRecord {
    let mut page = PageRecord {
        id: "p0001".into(),
        width: 100,
        height: 100,
        ..PageRecord::default()
    };
    page.panels = if raw {
        vec![json!([0, 0, 45, 100]), json!([55, 0, 45, 100])]
    } else {
        vec![
            json!({"id":"left","bbox":[0,0,45,100]}),
            json!({"id":"right","bbox":[55,0,45,100]}),
        ]
    };
    for (id, x, y) in [
        ("rt", 60., 5.),
        ("lt", 5., 5.),
        ("rb", 60., 60.),
        ("lb", 5., 60.),
    ] {
        page.regions.push(
            ir::new_region(id, [x, y, 20., 20.], "speech", "horizontal", "manual", 1.).unwrap(),
        );
    }
    page
}

#[test]
fn panel_reading_order_does_not_interleave_adjacent_scenes() {
    for (direction, wanted) in [
        ("rtl", ["rt", "rb", "lt", "lb"]),
        ("ltr", ["lt", "lb", "rt", "rb"]),
    ] {
        let mut page = page(false);
        ir::assign_reading_order(&mut page, direction, 0.35).unwrap();
        assert_eq!(
            page.regions
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            wanted
        );
        for region in &page.regions {
            assert_eq!(
                region.panel,
                Some(json!(if region.bbox[0] < 50 { "left" } else { "right" }))
            );
        }
        assert_eq!(
            page.regions
                .iter()
                .map(|r| r.reading_order)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
    }
}

#[test]
fn raw_v2_panels_gain_stable_identity_without_changing_region_ids() {
    let mut page = page(true);
    ir::assign_reading_order(&mut page, "rtl", 0.35).unwrap();
    let panels = page.panels.clone();
    assert!(
        panels
            .iter()
            .all(|panel| panel["id"].is_string() && panel["bbox"].is_array())
    );
    let before = page.regions.clone();
    ir::assign_reading_order(&mut page, "rtl", 0.35).unwrap();
    assert_eq!(page.panels, panels);
    assert_eq!(page.regions, before);
}

#[test]
fn reading_order_contract_contract() -> Result<(), revayat_ir::IrError> {
    for (direction, panels, expected) in [
        ("rtl", false, ["p0001_r001", "p0001_r002"]),
        ("ltr", false, ["p0001_r001", "p0001_r002"]),
        ("rtl", true, ["p0001_r002", "p0001_r001"]),
        ("ltr", true, ["p0001_r001", "p0001_r002"]),
    ] {
        let mut page = PageRecord {
            id: "p0001".into(),
            width: 1_000,
            height: 1_000,
            ..Default::default()
        };
        if panels {
            page.panels = vec![
                json!({"id":"left","bbox":[0,0,450,100]}),
                json!({"id":"right","bbox":[550,0,450,100]}),
            ];
        }
        for (id, x, y) in [("p0001_r002", 600., 20.), ("p0001_r001", 50., 0.)] {
            page.regions.push(ir::new_region(
                id,
                [x, y, 10., 10.],
                "speech",
                "horizontal",
                "manual",
                1.,
            )?);
        }
        ir::assign_reading_order(&mut page, direction, 0.35)?;
        assert_eq!(
            page.regions
                .iter()
                .map(|region| region.reading_order)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        let doc = revayat_ir::ComicDocument {
            pages: vec![page.clone()],
            ..Default::default()
        };
        let worksheet = revayat_ir::worksheet::page_worksheet(&doc, &page)?;
        assert_eq!(
            revayat_ir::worksheet::parse(&worksheet)?
                .blocks
                .iter()
                .map(|block| block.id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        let saved = page.regions.clone();
        ir::assign_reading_order(&mut page, direction, 0.35)?;
        assert_eq!(page.regions, saved);
    }
    Ok(())
}

#[test]
fn tall_neighbor_cannot_reverse_stacked_panels() -> Result<(), revayat_ir::IrError> {
    for direction in ["rtl", "ltr"] {
        let mut page = PageRecord {
            id: "p0001".into(),
            width: 100,
            height: 100,
            ..Default::default()
        };
        let mirror = |[x, y, w, h]: [i64; 4]| {
            if direction == "rtl" {
                [x, y, w, h]
            } else {
                [100 - x - w, y, w, h]
            }
        };
        page.panels = vec![
            json!({"id":"bottom","bbox":mirror([10,50,45,50])}),
            json!({"id":"tall","bbox":mirror([60,0,40,100])}),
            json!({"id":"top","bbox":mirror([0,0,45,40])}),
        ];
        for (id, bbox) in [
            ("bottom_text", [20, 60, 10, 10]),
            ("top_text", [10, 10, 10, 10]),
            ("tall_text", [70, 20, 10, 10]),
        ] {
            let b = mirror(bbox).map(|n| n as f64);
            page.regions.push(ir::new_region(
                id,
                b,
                "speech",
                "horizontal",
                "manual",
                1.,
            )?);
        }
        let panels = page.panels.clone();
        let expected = ["tall_text", "top_text", "bottom_text"];
        ir::assign_reading_order(&mut page, direction, 0.35)?;
        assert_eq!(
            page.regions
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            page.regions
                .iter()
                .map(|r| r.panel.clone())
                .collect::<Vec<_>>(),
            [
                Some(json!("tall")),
                Some(json!("top")),
                Some(json!("bottom"))
            ]
        );
        assert_eq!(page.panels, panels);
        assert_eq!((page.width, page.height), (100, 100));
        let doc = revayat_ir::ComicDocument {
            pages: vec![page.clone()],
            ..Default::default()
        };
        let worksheet = revayat_ir::worksheet::page_worksheet(&doc, &page)?;
        assert_eq!(
            revayat_ir::worksheet::parse(&worksheet)?
                .blocks
                .iter()
                .map(|block| block.id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        let ordered = page.regions.clone();
        ir::assign_reading_order(&mut page, direction, 0.35)?;
        assert_eq!(page.regions, ordered);
    }
    Ok(())
}
