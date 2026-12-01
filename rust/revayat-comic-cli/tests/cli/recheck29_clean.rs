use super::*;
use image::{Rgb, RgbImage};

const DOC: &str = "work/comic.json";

#[test]
fn normal_mask_growth_at_page_edges_cleans_and_delivers_without_losing_artwork() {
    for [left, top, width, height] in [
        [1, 24, 36, 24],
        [59, 24, 36, 24],
        [30, 1, 36, 24],
        [30, 55, 36, 24],
        [1, 1, 36, 24],
        [59, 1, 36, 24],
        [1, 55, 36, 24],
        [59, 55, 36, 24],
        [30, 28, 36, 24],
    ] {
        let fixture = Fixture::staged();
        fs::create_dir(fixture.cwd.join("source")).unwrap();
        let source = RgbImage::from_fn(96, 80, |x, y| {
            let ink = (left..left + width).contains(&x) && (top..top + height).contains(&y);
            Rgb([if ink {
                15
            } else if (x + 2 * y) % 5 < 2 {
                187
            } else {
                246
            }; 3])
        });
        source.save(fixture.cwd.join("source/0.png")).unwrap();
        success(&fixture.run(
            &[
                "import",
                "source",
                "--out",
                "work",
                "--source-language",
                "en",
            ],
            b"",
        ));
        let path = fixture.cwd.join(DOC);
        let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        doc["meta"]["sfx_policy"] = json!("translate");
        doc["pages"][0]["regions"] = json!([{
            "id": "edge-title", "kind": "sfx", "bbox": [0, 0, 96, 80],
            "source_text": "EDGE", "target_text": "لبه", "locked": true,
        }]);
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        let source_path = fixture
            .cwd
            .join("work")
            .join(doc["pages"][0]["image"].as_str().unwrap());
        let original_bytes = fs::read(&source_path).unwrap();

        success(&fixture.run(&["mask", "--doc", DOC, "--free-lettering", "glyph"], b""));
        let masked: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mask = image::open(
            fixture
                .cwd
                .join("work")
                .join(masked["pages"][0]["mask"].as_str().unwrap()),
        )
        .unwrap()
        .into_luma8();
        assert!(mask.pixels().any(|pixel| pixel[0] != 0));
        if left == 1 {
            assert_ne!(mask.get_pixel(0, top + height / 2)[0], 0);
        }
        if left == 59 {
            assert_ne!(mask.get_pixel(95, top + height / 2)[0], 0);
        }
        if top == 1 {
            assert_ne!(mask.get_pixel(left + width / 2, 0)[0], 0);
        }
        if top == 55 {
            assert_ne!(mask.get_pixel(left + width / 2, 79)[0], 0);
        }

        success(&fixture.run(&["clean", "--doc", DOC], b""));
        let cleaned_doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let cleaned = image::open(
            fixture
                .cwd
                .join("work")
                .join(cleaned_doc["pages"][0]["clean"].as_str().unwrap()),
        )
        .unwrap()
        .into_rgb8();
        assert_eq!(cleaned.dimensions(), source.dimensions());
        for (x, y, pixel) in source.enumerate_pixels() {
            if mask.get_pixel(x, y)[0] == 0 {
                assert_eq!(cleaned.get_pixel(x, y), pixel, "unmasked pixel ({x}, {y})");
            }
            if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                assert!(
                    cleaned.get_pixel(x, y)[0] >= 180,
                    "remaining source ink at ({x}, {y})"
                );
            }
        }
        success(&fixture.run(&["typeset", "--doc", DOC], b""));
        success(&fixture.run(&["qa", "check", "--strict", "--doc", DOC], b""));
        success(&fixture.run(&["export", "--doc", DOC, "--out", "delivered.cbz"], b""));
        assert!(fixture.cwd.join("delivered.cbz").is_file());
        assert_eq!(fs::read(source_path).unwrap(), original_bytes);
    }
}
