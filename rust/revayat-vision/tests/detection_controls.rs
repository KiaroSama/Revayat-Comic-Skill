#![forbid(unsafe_code)]

use image::{Rgb, RgbImage};
use revayat_vision::detect::{DetectionOptions, detect_page};
use serde_json::json;

#[test]
fn gutter_ink_tolerance_changes_actual_panel_detection() {
    let mut image = RgbImage::from_pixel(128, 128, Rgb([0; 3]));
    for y in 0..128 {
        for x in 62..66 {
            if y != 64 {
                image.put_pixel(x, y, Rgb([255; 3]));
            }
        }
    }
    let strict: DetectionOptions = serde_json::from_value(json!({
        "find_sfx": false, "gutter_max_ink": 0.0,
    }))
    .unwrap();
    let tolerant: DetectionOptions = serde_json::from_value(json!({
        "find_sfx": false, "gutter_max_ink": 0.02,
    }))
    .unwrap();
    assert!(detect_page(&image, &strict).unwrap().panels.len() < 2);
    assert_eq!(detect_page(&image, &tolerant).unwrap().panels.len(), 2);
}

#[test]
fn minimum_sfx_glyphs_changes_actual_lettering_detection() {
    let mut image = RgbImage::from_pixel(128, 128, Rgb([255; 3]));
    for x0 in [50, 60] {
        for y in 50..60 {
            for x in x0..x0 + 5 {
                image.put_pixel(x, y, Rgb([0; 3]));
            }
        }
    }
    let strict = DetectionOptions::default();
    let relaxed: DetectionOptions = serde_json::from_value(json!({
        "sfx_min_glyphs": 2,
    }))
    .unwrap();
    assert!(
        !detect_page(&image, &strict)
            .unwrap()
            .regions
            .iter()
            .any(|r| r.kind == "sfx")
    );
    assert!(
        detect_page(&image, &relaxed)
            .unwrap()
            .regions
            .iter()
            .any(|r| r.kind == "sfx")
    );
}

#[test]
fn sfx_budget_contract() {
    for bright in [false, true] {
        let fg = if bright { 255 } else { 0 };
        for seeds in [400, 401] {
            let mut image = RgbImage::from_pixel(256, 256, Rgb([255 - fg; 3]));
            for i in 0..seeds {
                let (x, y) = (5 + i % 23 * 10, 5 + i / 23 * 10);
                for row in y..y + 3 {
                    for column in x..x + 3 {
                        image.put_pixel(column, row, Rgb([fg; 3]));
                    }
                }
            }
            let options = DetectionOptions {
                sfx_min_glyphs: 400,
                ..Default::default()
            };
            let detected = detect_page(&image, &options).unwrap();
            assert_eq!(detected.sfx_truncations.len(), usize::from(seeds > 400));
            if let Some(warning) = detected.sfx_truncations.first() {
                assert_eq!(warning.seeds, seeds as usize);
                assert_eq!(warning.limit, 400);
            }
            let invalid = DetectionOptions {
                sfx_min_glyphs: 401,
                ..options
            };
            assert!(detect_page(&image, &invalid).is_err());
        }
    }
}

#[test]
fn reading_order_contract_keeps_detector_ids_in_saved_order() {
    use revayat_ir::ir;
    use revayat_vision::{
        Rect,
        detect::{DetectedRegion, order_regions},
    };
    let boxes = [Rect([5, 0, 10, 10]), Rect([80, 20, 10, 10])];
    let detections = boxes.map(|bbox| DetectedRegion {
        bbox,
        balloon: None,
        kind: "sfx".into(),
        confidence: 0.35,
        orientation: "horizontal".into(),
        detector: "free".into(),
        polarity: "light".into(),
    });
    let detected = order_regions(&detections, &[], true, 1000).unwrap();
    assert_eq!(detected, [1, 0]);
    assert_eq!(
        order_regions(&detections, &[], false, 1000).unwrap(),
        [0, 1]
    );
    let mut page = ir::new_page("p0001", 1, "page.png", 100, 1000, "");
    for (index, &position) in detected.iter().enumerate() {
        page.regions.push(
            ir::new_region(
                ir::region_id_for("p0001", index + 1),
                boxes[position].0.map(f64::from),
                "sfx",
                "horizontal",
                "free",
                0.35,
            )
            .unwrap(),
        );
    }
    ir::assign_reading_order(&mut page, "rtl", 0.35).unwrap();
    assert_eq!(page.regions[0].id, ir::region_id_for("p0001", 2));
    assert_eq!(page.regions[0].reading_order, 1);
    assert_eq!(page.regions[1].id, ir::region_id_for("p0001", 1));
    assert_eq!(page.regions[1].reading_order, 2);
}
