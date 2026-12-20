#![forbid(unsafe_code)]

use image::{GrayImage, Luma, Rgb, RgbImage};
use revayat_ir::ir::{sha256_bytes, sha256_file};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const DOC: &str = "work/comic.json";
const LEFT: [u32; 4] = [26, 33, 4, 6];
const RIGHT: [u32; 4] = [61, 33, 4, 6];
const SHARED: [u32; 2] = [46, 37];

struct Fixture {
    root: PathBuf,
    dir: PathBuf,
    cleaned: RgbImage,
    edited: RgbImage,
}

impl Fixture {
    fn new(shared: bool) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let dir = loop {
            let path = root.join(format!(
                "external-ink-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(error) => panic!("create native fixture: {error}"),
            }
        };
        let blank = RgbImage::from_pixel(100, 80, Rgb([245; 3]));
        let mut fixture = Self {
            root,
            dir,
            cleaned: blank.clone(),
            edited: blank,
        };
        fs::create_dir(fixture.dir.join("source")).unwrap();
        let mut source = fixture.cleaned.clone();
        draw(&mut source, [23, 27, 5, 9]);
        draw(&mut source, [54, 27, 5, 9]);
        source.save(fixture.dir.join("source/page.png")).unwrap();
        fixture.ok(&[
            "import",
            "source",
            "--out",
            "work",
            "--source-language",
            "en",
        ]);
        let mut doc = fixture.document();
        doc["pages"][0]["regions"] = json!([
            {"id":"left", "locked":true, "bbox":[20,20,25,35], "kind":"sign",
             "source_text":"LEFT", "target_text":"چپ"},
            {"id":"right", "locked":true, "bbox":[47,20,25,35], "kind":"sign",
             "source_text":"RIGHT", "target_text":"راست"}
        ]);
        fixture.save(&doc);
        fixture.ok(&["mask", "--doc", DOC]);
        fixture.ok(&["clean", "--doc", DOC]);
        let doc = fixture.document();
        let clean = doc["pages"][0]["clean"].as_str().unwrap();
        fixture.cleaned = image::open(fixture.dir.join("work").join(clean))
            .unwrap()
            .into_rgb8();
        fixture.edited = fixture.cleaned.clone();
        draw(&mut fixture.edited, LEFT);
        draw(&mut fixture.edited, RIGHT);
        if shared {
            fixture.edited.put_pixel(SHARED[0], SHARED[1], Rgb([12; 3]));
        }
        fs::create_dir(fixture.dir.join("ext")).unwrap();
        fixture
            .edited
            .save(fixture.dir.join("ext/p0001.png"))
            .unwrap();
        fs::create_dir(fixture.dir.join("work/reviewed-external-ink")).unwrap();
        fixture
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_revayat-comic"))
            .current_dir(&self.dir)
            .env("RAYON_NUM_THREADS", "1")
            .env("REVAYAT_DEVICE", "cpu")
            .args(args)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) {
        let output = self.run(args);
        assert!(output.status.success(), "{output:?}");
    }

    fn typeset(&self) {
        self.ok(&["typeset", "--doc", DOC, "--external-dir", "ext"]);
    }

    fn document(&self) -> Value {
        serde_json::from_slice(&fs::read(self.dir.join(DOC)).unwrap()).unwrap()
    }

    fn save(&self, doc: &Value) {
        fs::write(self.dir.join(DOC), serde_json::to_vec(doc).unwrap()).unwrap();
    }

    fn has_overlap(&self) -> bool {
        let output = self.run(&["qa", "check", "--strict", "--doc", DOC]);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["artwork_pixels_changed"], 0);
        report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["finding"]["code"] == "text-overlap")
    }

    fn evidence(&self, index: usize, ink_shared: bool, background: bool) -> Value {
        let doc = self.document();
        let page = &doc["pages"][0];
        let region = &page["regions"][index];
        let id = region["id"].as_str().unwrap();
        let bounds = if index == 0 {
            [24, 29, 24, 15]
        } else {
            [46, 29, 22, 15]
        };
        let mark = if index == 0 { LEFT } else { RIGHT };
        let mut mask = GrayImage::new(bounds[2], bounds[3]);
        for y in mark[1]..mark[1] + mark[3] {
            for x in mark[0]..mark[0] + mark[2] {
                mask.put_pixel(x - bounds[0], y - bounds[1], Luma([255]));
            }
        }
        if ink_shared {
            mask.put_pixel(SHARED[0] - bounds[0], SHARED[1] - bounds[1], Luma([255]));
        }
        let path = format!("reviewed-external-ink/{id}.png");
        let full = self.dir.join("work").join(&path);
        mask.save(&full).unwrap();
        let mut evidence = json!({
            "region_id": id,
            "text_bounds": region["bbox"],
            "target_text_sha256": sha256_bytes(region["target_text"].as_str().unwrap().as_bytes()),
            "source_sha256": page["sha256"],
            "bounds": bounds,
            "path": path,
            "sha256": sha256_file(&full).unwrap(),
            "clean_rgb_sha256": crop_digest(&self.cleaned, bounds),
            "external_rgb_sha256": crop_digest(&self.edited, bounds),
            "reviewer": "fixture reviewer"
        });
        if background {
            let mut mask = GrayImage::new(bounds[2], bounds[3]);
            mask.put_pixel(SHARED[0] - bounds[0], SHARED[1] - bounds[1], Luma([255]));
            let path = format!("reviewed-external-ink/{id}-background.png");
            let full = self.dir.join("work").join(&path);
            mask.save(&full).unwrap();
            evidence["background"] = json!({"path": path, "sha256": sha256_file(&full).unwrap()});
        }
        evidence
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let Ok(path) = fs::canonicalize(&self.dir) else {
            return;
        };
        if path.parent() == Some(self.root.as_path()) {
            let result = fs::remove_dir_all(path);
            if !std::thread::panicking() {
                result.unwrap();
            }
        }
    }
}

fn draw(image: &mut RgbImage, [x, y, width, height]: [u32; 4]) {
    for yy in y..y + height {
        for xx in x..x + width {
            image.put_pixel(xx, yy, Rgb([12; 3]));
        }
    }
}

fn crop_digest(image: &RgbImage, [x, y, width, height]: [u32; 4]) -> String {
    sha256_bytes(
        image::imageops::crop_imm(image, x, y, width, height)
            .to_image()
            .as_raw(),
    )
}

#[test]
fn unchanged_shared_padding_does_not_count_as_external_ink() {
    let fixture = Fixture::new(false);
    fixture.typeset();
    let doc = fixture.document();
    let page = &doc["pages"][0];
    for (index, bounds) in [LEFT, RIGHT].into_iter().enumerate() {
        assert_eq!(page["regions"][index]["typeset"]["ink_box"], json!(bounds));
        assert_eq!(
            page["regions"][index]["typeset"]["ink_box_basis"],
            "pixel-delta"
        );
    }
    let permission = page["authorized_mask"].as_str().unwrap();
    let allowed = image::open(fixture.dir.join("work").join(permission))
        .unwrap()
        .into_luma8();
    assert_eq!(allowed.get_pixel(SHARED[0], SHARED[1])[0], 255);
    assert!(!fixture.has_overlap());
}

#[test]
fn overlapping_unattributed_pixels_keep_legacy_bounds() {
    let fixture = Fixture::new(true);
    fixture.typeset();
    let doc = fixture.document();
    for index in 0..2 {
        assert_eq!(
            doc["pages"][0]["regions"][index]["typeset"]["ink_box_basis"],
            "legacy-patch"
        );
    }
    assert!(fixture.has_overlap());
}

#[test]
fn reviewed_background_and_genuine_shared_ink_have_distinct_qa_results() {
    let fixture = Fixture::new(true);
    let mut doc = fixture.document();
    for index in 0..2 {
        doc["pages"][0]["regions"][index]["reviewed_external_ink"] =
            fixture.evidence(index, false, index == 0);
    }
    fixture.save(&doc);
    fixture.typeset();
    let reviewed = fixture.document();
    for (index, bounds) in [LEFT, RIGHT].into_iter().enumerate() {
        assert_eq!(
            reviewed["pages"][0]["regions"][index]["typeset"]["ink_box"],
            json!(bounds)
        );
        assert_eq!(
            reviewed["pages"][0]["regions"][index]["typeset"]["ink_box_basis"],
            "reviewed-mask"
        );
    }
    assert!(!fixture.has_overlap());

    // Both authored layers own the same changed pixel in the native edit.
    let mut collision = reviewed;
    for index in 0..2 {
        collision["pages"][0]["regions"][index]["reviewed_external_ink"] =
            fixture.evidence(index, true, false);
    }
    fixture.save(&collision);
    fixture.typeset();
    assert!(fixture.has_overlap());
}

#[test]
fn stale_and_incomplete_reviewed_authorship_fail_closed() {
    let fixture = Fixture::new(true);
    let mut doc = fixture.document();
    for index in 0..2 {
        doc["pages"][0]["regions"][index]["reviewed_external_ink"] =
            fixture.evidence(index, false, false);
    }
    fixture.save(&doc);
    let args = ["typeset", "--doc", DOC, "--external-dir", "ext"];
    let incomplete = fixture.run(&args);
    assert_eq!(incomplete.status.code(), Some(4), "{incomplete:?}");
    assert!(String::from_utf8_lossy(&incomplete.stderr).contains("unclassified or conflicting"));
    assert_eq!(fixture.document(), doc);

    doc["pages"][0]["regions"][0]["target_text"] = json!("سمت چپ");
    fixture.save(&doc);
    let stale = fixture.run(&args);
    assert_eq!(stale.status.code(), Some(4), "{stale:?}");
    assert!(String::from_utf8_lossy(&stale.stderr).contains("identity or review is stale"));
    assert_eq!(fixture.document(), doc);
}

#[test]
fn reviewed_claim_cannot_label_an_unchanged_pixel_as_ink() {
    let fixture = Fixture::new(false);
    let mut evidence = fixture.evidence(0, false, false);
    let file = fixture
        .dir
        .join("work")
        .join(evidence["path"].as_str().unwrap());
    let mut mask = image::open(&file).unwrap().into_luma8();
    mask.put_pixel(0, 0, Luma([255]));
    mask.save(&file).unwrap();
    evidence["sha256"] = json!(sha256_file(&file).unwrap());
    let mut doc = fixture.document();
    doc["pages"][0]["regions"][0]["reviewed_external_ink"] = evidence;
    fixture.save(&doc);
    let output = fixture.run(&["typeset", "--doc", DOC, "--external-dir", "ext"]);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("unchanged or clipped"));
    assert_eq!(fixture.document(), doc);
}

#[test]
fn external_no_ink_contract() {
    let fixture = Fixture::new(false);
    fixture
        .cleaned
        .save(fixture.dir.join("ext/p0001.png"))
        .unwrap();
    fixture.typeset();
    let doc = fixture.document();
    for region in doc["pages"][0]["regions"].as_array().unwrap() {
        assert_ne!(region["typeset"]["status"], "external");
        assert!(region["typeset"].get("ink_box_basis").is_none());
    }
}
