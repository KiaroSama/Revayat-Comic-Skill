use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";
const FLAGS: &str = "work/review/flags.json";

fn setup(source: &RgbImage, rendered: &RgbImage, regions: Value) -> Fixture {
    let fixture = Fixture::new("review28b");
    fs::create_dir(fixture.cwd.join("source")).unwrap();
    source.save(fixture.cwd.join("source/0.png")).unwrap();
    success(&fixture.run(&["import", "source", "--out", "work"], b""));
    rendered
        .save(fixture.cwd.join("work/review-target.png"))
        .unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap();
    doc["meta"]["sfx_policy"] = json!("translate");
    doc["pages"][0]["regions"] = regions;
    doc["pages"][0]["final"] = json!("review-target.png");
    fs::write(fixture.cwd.join(DOC), serde_json::to_vec(&doc).unwrap()).unwrap();
    fixture
}

fn generate(fixture: &Fixture, scale: &str) -> Value {
    success(&fixture.run(&["qa", "review-pack", "--doc", DOC, "--scale", scale], b""));
    serde_json::from_slice(&fs::read(fixture.cwd.join(FLAGS)).unwrap()).unwrap()
}

fn comparison(fixture: &Fixture, flags: &Value, region_id: &str) -> RgbImage {
    let item = flags["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["region_id"] == region_id)
        .unwrap();
    let image::DynamicImage::ImageRgb8(rgb) = image::open(
        fixture
            .cwd
            .join("work/review")
            .join(item["crop_path"].as_str().unwrap()),
    )
    .unwrap() else {
        panic!("review comparison must be encoded as RGB8");
    };
    rgb
}

fn source_page(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        Rgb([((x % 2) * 255) as u8, (y % 256) as u8, (x % 251) as u8])
    })
}

fn rendered_page(source: &RgbImage) -> RgbImage {
    RgbImage::from_fn(source.width(), source.height(), |x, y| {
        let Rgb([r, g, b]) = *source.get_pixel(x, y);
        Rgb([255 - r, b, g])
    })
}

#[test]
fn full_page_reviews_keep_every_native_pixel_beyond_the_old_width_cap() {
    for (width, height, expected) in [(901, 93, (1806, 93)), (2400, 1800, (4804, 1800))] {
        let source = source_page(width, height);
        let rendered = rendered_page(&source);
        let fixture = setup(&source, &rendered, json!([]));
        for scale in ["1", "2"] {
            let flags = generate(&fixture, scale);
            let page = comparison(&fixture, &flags, "*");
            assert_eq!(
                page.dimensions(),
                expected,
                "full-page review is always 1:1"
            );
            assert_eq!(page.get_pixel(width, 0), &Rgb([210, 40, 120]));
            assert_eq!(page.get_pixel(width + 3, height - 1), &Rgb([210, 40, 120]));
            for (x, y, pixel) in source.enumerate_pixels() {
                assert_eq!(page.get_pixel(x, y), pixel, "source pixel {x},{y}");
                assert_eq!(
                    page.get_pixel(x + width + 4, y),
                    rendered.get_pixel(x, y),
                    "rendered pixel {x},{y}"
                );
            }
            assert_eq!(generate(&fixture, scale), flags);
        }
    }
}

#[test]
fn wide_risk_crops_keep_the_requested_integer_scale_and_side_order() {
    let source = source_page(1200, 180);
    let rendered = rendered_page(&source);
    let fixture = setup(
        &source,
        &rendered,
        json!([{
            "id":"wide_title", "kind":"title", "bbox":[100,40,800,100],
            "source_text":"Chapter title", "target_text":"عنوان فصل", "locked":true
        }]),
    );
    // The 28-pixel padding gives source rectangle [72, 12, 856, 156].
    for (scale, expected) in [(1, (1716, 156)), (2, (3428, 312))] {
        let flags = generate(&fixture, &scale.to_string());
        assert_eq!(flags["scale"], scale);
        let crop = comparison(&fixture, &flags, "wide_title");
        assert_eq!(crop.dimensions(), expected);
        for y in 0..156 * scale {
            for x in 0..856 * scale {
                let source_position = (72 + x / scale, 12 + y / scale);
                assert_eq!(
                    crop.get_pixel(x, y),
                    source.get_pixel(source_position.0, source_position.1)
                );
                assert_eq!(
                    crop.get_pixel(x + 856 * scale + 4, y),
                    rendered.get_pixel(source_position.0, source_position.1)
                );
            }
        }
    }
}

#[test]
fn oversized_review_comparisons_refuse_without_replacing_the_manifest_and_recover_at_1x() {
    let source = RgbImage::from_pixel(4500, 4500, Rgb([245; 3]));
    let fixture = setup(&source, &source, json!([]));
    generate(&fixture, "2");
    let before = fs::read(fixture.cwd.join(FLAGS)).unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(fixture.cwd.join(DOC)).unwrap()).unwrap();
    doc["pages"][0]["regions"] = json!([{
        "id":"wide_title", "kind":"title", "bbox":[0,0,4500,4500],
        "source_text":"Chapter title", "target_text":"عنوان فصل", "locked":true
    }]);
    fs::write(fixture.cwd.join(DOC), serde_json::to_vec(&doc).unwrap()).unwrap();
    let document_before = fs::read(fixture.cwd.join(DOC)).unwrap();
    // Each true 2x panel would have 81,000,000 pixels, above its 80M budget.
    let refused = fixture.run(&["qa", "review-pack", "--doc", DOC], b"");
    assert_eq!(refused.status.code(), Some(4), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("review comparison"));
    assert!(!String::from_utf8_lossy(&refused.stderr).contains("panicked"));
    assert_eq!(fs::read(fixture.cwd.join(FLAGS)).unwrap(), before);
    assert_eq!(fs::read(fixture.cwd.join(DOC)).unwrap(), document_before);
    let recovered = generate(&fixture, "1");
    assert_eq!(recovered["scale"], 1);
    assert_eq!(
        comparison(&fixture, &recovered, "wide_title").dimensions(),
        (9004, 4500)
    );
    let ledger = fs::read_to_string(fixture.cwd.join("work/review/ledger.template.tsv"))
        .unwrap()
        .replace("\tPENDING\t", "\tPASS\t");
    fs::write(fixture.cwd.join("work/review/ledger.tsv"), ledger).unwrap();
    success(&fixture.run(&["qa", "review-pack", "--doc", DOC, "--verify-ledger"], b""));
}
