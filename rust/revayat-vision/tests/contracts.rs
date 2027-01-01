use image::{GrayImage, ImageBuffer, Luma, Rgb, RgbImage};
use revayat_vision::{
    Rect, Result, bidi, crops, falint, lettering, qa, qachecks, sheet, watermark,
};

#[test]
fn falint_fixes_persian_but_leaves_structured_spans_and_ambiguous_words() -> Result<()> {
    let normal = falint::fix_text(
        "كيان , گفت: \"سلام Bob\" 25 ... https://example.org/a.2",
        falint::Options::default(),
    )?;
    assert_eq!(normal, "کیان، گفت: «سلام Bob» ۲۵… https://example.org/a.2");
    assert_eq!(
        falint::fix_text("موهایم تر شد.", falint::Options::default())?,
        "موهایم تر شد."
    );
    assert_eq!(falint::ambiguous_spans("موهایم تر شد.")?, ["موهایم تر"]);
    assert!(
        falint::lint_acknowledged("موهایم تر شد.", &["zwnj-review"], Some(&["موهایم تر"]))?
            .is_empty()
    );
    assert_eq!(
        falint::fix_text(&normal, falint::Options::default())?,
        normal
    );
    Ok(())
}

#[test]
fn falint_defaults_to_persian_digits_and_preserves_exact_tokens() -> Result<()> {
    let source = "ساعت ٠٥:30 رسیدم و 15 کتاب دارم. https://example.test/15";
    let persian = "ساعت ۰۵:۳۰ رسیدم و ۱۵ کتاب دارم. https://example.test/15";
    assert_eq!(falint::fix_text(source, Default::default())?, persian);
    assert_eq!(falint::fix_text("97", Default::default())?, "۹۷");
    let protected = "PM250 و v1.2.3 و p0001_r002 و _id15 و user12@example.test";
    assert!(falint::fix_text(protected, Default::default())?.contains(protected));
    let latin = falint::Options {
        digits: falint::Digits::Latin,
        ..Default::default()
    };
    assert_eq!(
        falint::fix_text(persian, latin)?,
        "ساعت 05:30 رسیدم و 15 کتاب دارم. https://example.test/15"
    );
    Ok(())
}

#[test]
fn falint_distinguishes_underscore_identifiers_from_persian_text() -> Result<()> {
    let source = "برای _كتاب و _42كتاب 15 مورد داری؟ _id15 __id15 _42id15 _15";
    let expected = "برای _کتاب و _۴۲کتاب ۱۵ مورد داری؟ _id15 __id15 _42id15 _15";
    assert_eq!(falint::fix_text(source, Default::default())?, expected);
    Ok(())
}

#[test]
fn falint_distinguishes_digit_prefixed_identifiers_from_numbers() -> Result<()> {
    let source = "شناسه 123abc و 123_abc با 15 و 2e+3 و 2e-٣ و 123كتاب فرق دارد.";
    let expected = "شناسه 123abc و 123_abc با ۱۵ و ۲e+۳ و ۲e-۳ و ۱۲۳کتاب فرق دارد.";
    assert_eq!(falint::fix_text(source, Default::default())?, expected);
    Ok(())
}

#[test]
fn bidi_isolates_mixed_sentences_without_reversing_ocr_or_punctuation() -> Result<()> {
    let text = "Dr. Asano رسید؟! Oslo نرسید.";
    let isolated = "\u{2067}Dr. Asano رسید؟!\u{2069} \u{2067}Oslo نرسید.\u{2069}";
    assert_eq!(bidi::ensure_rli_pdi(text)?, isolated);
    assert_eq!(bidi::ensure_rli_pdi(isolated)?, isolated);
    assert!(bidi::has_logical_order(isolated)?);
    assert!(!bidi::has_logical_order("سلام\u{2069}")?);
    assert!(!bidi::has_logical_order("\u{fe8e}")?);
    Ok(())
}

#[test]
fn package_qa_checks_page_order_and_raster_bytes() {
    let a = RgbImage::from_pixel(3, 2, Rgb([1, 2, 3]));
    let b = RgbImage::from_pixel(3, 2, Rgb([2, 3, 4]));
    assert!(qa::check_package(&[a.clone(), b.clone()], &[a.clone(), b.clone()]).ok);
    let report = qa::check_package(&[a.clone(), b.clone()], &[b, a]);
    assert!(!report.ok);
    assert_eq!(report.errors, 2);
}

#[test]
fn qa_ignores_touching_bounds_and_locates_real_overlap() {
    let boxes = [
        ("title", Rect([0, 0, 25, 20])),
        ("badge", Rect([20, 2, 5, 12])),
        ("text", Rect([25, 0, 10, 10])),
    ];
    let collisions = qachecks::rendered_text_overlaps(&boxes);
    assert_eq!(collisions.len(), 1);
    assert_eq!(collisions[0].intersection, Rect([20, 2, 5, 12]));
}

#[test]
fn watermark_requires_a_small_locked_patch_and_preserves_neighbors() -> Result<()> {
    let mut page = RgbImage::from_pixel(64, 64, Rgb([255; 3]));
    for y in 8..15 {
        for x in 12..23 {
            page.put_pixel(x, y, Rgb([0; 3]));
        }
    }
    let bounds = watermark::parse_box("12, 8, 11, 7")?;
    assert!(watermark::mark_page("large", Rect([0, 0, 64, 64]), page.dimensions()).is_err());
    let mark = watermark::mark_page("stamp", bounds, page.dimensions())?;
    let (clean, mask, _) = watermark::remove_watermark(&page, &mark, None)?;
    assert_eq!(clean.get_pixel(17, 11), &Rgb([255; 3]));
    assert_eq!(qa::compare_outside_mask(&page, &clean, &mask)?.changed, 0);
    Ok(())
}

#[test]
fn crop_sheets_and_worksheet_keep_page_coordinates() -> Result<()> {
    let page = RgbImage::from_pixel(150, 1800, Rgb([240; 3]));
    let bbox = Rect([10, 100, 24, 35]);
    let crop = crops::CropRegion {
        id: "p1r1".into(),
        bounds: bbox,
        balloon: None,
        kind: "speech".into(),
    };
    let overview = crops::render_overview(&page, std::slice::from_ref(&crop))?;
    assert_eq!(overview.image.height(), 1600);
    assert!((overview.scale - 1600.0 / 1800.0).abs() < 1e-12);
    assert_eq!(crops::render_sheets(&page, &[crop])?.len(), 1);
    let regions = [sheet::WorksheetRegion {
        detector: None,
        confidence: None,
        id: "p1r1".into(),
        kind: "speech".into(),
        orientation: "vertical".into(),
        bounds: bbox,
        source: "Hi".into(),
        persian: "سلام".into(),
        notes: String::new(),
    }];
    let worksheet = sheet::page_worksheet(&sheet::Worksheet {
        title: "Test",
        page_id: "p1",
        page_number: 1,
        page_count: 1,
        size: [150, 1800],
        overview_scale: overview.scale,
        fingerprint: "test",
        reading_direction: "rtl",
        glossary: &[],
        regions: &regions,
    })?;
    assert!(worksheet.contains("@@ p1r1 speech vertical\n# box: 10 100 24 35"));
    assert!(worksheet.contains("# scheme: 2\n"));
    Ok(())
}

#[test]
fn crop_and_overview_cover_text_extending_past_reviewed_balloon() -> Result<()> {
    let mut page = RgbImage::from_pixel(400, 320, Rgb([255; 3]));
    for y in 120..160 {
        for x in (172..192).chain(320..328) {
            page.put_pixel(x, y, Rgb([0; 3]));
        }
    }
    let region = crops::CropRegion {
        id: "p1r1".into(),
        bounds: Rect([160, 104, 168, 80]),
        balloon: Some(Rect([64, 48, 241, 193])),
        kind: "speech".into(),
    };
    let crop = crops::crop_for(&page, &region)?;
    assert_eq!(crop.dimensions(), (280, 209));
    assert_eq!(crop.pixels().filter(|p| p.0 == [0; 3]).count(), 1120);
    let overview = crops::render_overview(&page, std::slice::from_ref(&region))?;
    assert_eq!(overview.scale, 1.0);
    assert_eq!(overview.image.get_pixel(327, 200), &Rgb([0, 122, 204]));
    assert_eq!(overview.image.get_pixel(304, 200), &Rgb([255; 3]));

    let contained = crops::CropRegion {
        bounds: Rect([160, 104, 40, 80]),
        ..region.clone()
    };
    let no_balloon = crops::CropRegion {
        bounds: Rect([64, 48, 241, 193]),
        balloon: None,
        ..region.clone()
    };
    assert_eq!(
        crops::crop_for(&page, &contained)?,
        crops::crop_for(&page, &no_balloon)?
    );

    let edge = crops::CropRegion {
        bounds: Rect([235, 104, 165, 165]),
        balloon: Some(Rect([240, 48, 150, 193])),
        ..region.clone()
    };
    assert_eq!(crops::crop_for(&page, &edge)?.dimensions(), (172, 235));

    for invalid in [
        crops::CropRegion {
            bounds: Rect([399, 104, 2, 80]),
            ..region.clone()
        },
        crops::CropRegion {
            balloon: Some(Rect([399, 48, 2, 193])),
            ..region.clone()
        },
    ] {
        assert!(crops::crop_for(&page, &invalid).is_err());
        assert!(crops::render_overview(&page, &[invalid]).is_err());
    }
    Ok(())
}

#[test]
fn lettering_analysis_keeps_origin_and_refuses_ambiguous_marks() -> Result<()> {
    let ink: GrayImage = ImageBuffer::from_fn(80, 52, |x, y| {
        Luma([if (6..72).contains(&x) && y.abs_diff(6 + x / 3) < 4 {
            255
        } else {
            0
        }])
    });
    let measured = lettering::measure(&ink, [50, 70])
        .ok_or_else(|| revayat_vision::VisionError::Invalid("no lettering measurement".into()))?;
    assert_eq!(measured.verdict, lettering::Verdict::Rotated);
    assert!(measured.center[0] > 50.0 && measured.center[1] > 70.0);
    let output = lettering::render(
        "سلام",
        measured,
        &Default::default(),
        Rect([0, 0, 82, 52]),
        40,
    )?;
    assert_eq!(output.dimensions(), (82, 52));
    assert!(output.pixels().any(|p| p[0] > 0));
    assert!(lettering::measure(&GrayImage::new(20, 20), [0, 0]).is_none());
    Ok(())
}

#[test]
fn worksheet_output_is_consumable_by_the_translation_reader()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut region = sheet::WorksheetRegion {
        detector: None,
        confidence: None,
        id: "p0001_r001".into(),
        bounds: Rect([3, 4, 20, 30]),
        kind: "speech".into(),
        orientation: "horizontal".into(),
        source: "First\r\n# margin\r@@ +extra".into(),
        persian: "  سلام  \n\nkeep: yes\nnotes: literal dialogue\n\\دوباره  ".into(),
        notes: "  Ask the editor\nfa: literal\n# scheme: 0\n  \\draft  ".into(),
    };
    fn render(regions: &[sheet::WorksheetRegion]) -> Result<String> {
        sheet::page_worksheet(&sheet::Worksheet {
            title: "content-fingerprint: Day 1",
            page_id: "p0001",
            page_number: 1,
            page_count: 1,
            size: [64, 64],
            overview_scale: 1.0,
            fingerprint: "original",
            reading_direction: "rtl",
            glossary: &[("fingerprint: term", "نام")],
            regions,
        })
    }
    let text = render(std::slice::from_ref(&region))?;
    let parsed = revayat_ir::worksheet::parse(&text)?;
    assert!(text.contains("# title: content-fingerprint: Day 1, page p0001 (1 of 1)"));
    assert!(parsed.content_fingerprint.is_none());
    assert_eq!(parsed.fingerprint.as_deref(), Some("original"));
    assert_eq!(parsed.scheme.as_deref(), Some("2"));
    assert_eq!(parsed.blocks.len(), 1);
    let block = &parsed.blocks[0];
    revayat_ir::replies::validate(block)?;
    assert_eq!(block.value("box"), None);
    assert_eq!(block.value("fa"), Some(region.persian.as_str()));
    assert_eq!(block.value("src"), Some("First\n# margin\n@@ +extra"));
    assert_eq!(block.notes, [region.notes.as_str()]);
    assert!(!block.affirmative("keep"));
    region.notes.clear();
    let without_note = render(std::slice::from_ref(&region))?;
    let parsed = revayat_ir::worksheet::parse(&without_note)?;
    assert!(parsed.blocks[0].notes.is_empty());
    assert_eq!(parsed.blocks[0].value("fa"), Some(region.persian.as_str()));
    assert!(render(&[region.clone(), region.clone()]).is_err());
    region.id = "+missed".into();
    let added = revayat_ir::worksheet::parse(&render(std::slice::from_ref(&region))?)?;
    assert_eq!(added.blocks[0].value("box"), Some("3 4 20 30"));
    for (id, kind, orientation) in [
        ("page:unsupported", "speech", "horizontal"),
        ("p0001_r001", "unsupported", "horizontal"),
        ("p0001_r001", "speech", "diagonal"),
    ] {
        region.id = id.into();
        region.kind = kind.into();
        region.orientation = orientation.into();
        assert!(render(std::slice::from_ref(&region)).is_err());
    }
    Ok(())
}

#[test]
fn quotes_contract() -> Result<()> {
    for (text, expected) in [
        ("»خوب«", 1),
        ("«»«خوب»»", 1),
        ("««خوب»» «باشه»", 0),
        ("«خوب", 1),
        ("خوب»", 1),
        ("«خوب»«باشه»", 0),
        ("این `»«` است.", 0),
    ] {
        let issues = revayat_vision::falint::lint_text(text)?;
        assert_eq!(
            issues
                .iter()
                .filter(|issue| issue.code == "guillemets")
                .count(),
            expected,
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn one_crop_contract() -> Result<()> {
    let page = RgbImage::from_pixel(200, 1200, Rgb([240; 3]));
    let regions: Vec<_> = (0..5)
        .map(|index| crops::CropRegion {
            id: format!("r{index}"),
            bounds: Rect([10, 10, 120, 900]),
            balloon: None,
            kind: "speech".into(),
        })
        .collect();
    let mut seen = 0;
    let sheets = crops::render_sheets_with_crops(
        &page,
        &regions,
        |index, crop| {
            assert_eq!(index, seen);
            assert_eq!(*crop, crops::crop_for(&page, &regions[index])?);
            seen += 1;
            Ok(())
        },
        std::convert::identity,
    )?;
    assert_eq!(seen, regions.len());
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets, crops::render_sheets(&page, &regions)?);
    let failed = crops::render_sheets_with_crops(
        &page,
        &regions,
        |_, _| Err("save blocked"),
        |_| "render failed",
    );
    assert_eq!(failed.unwrap_err(), "save blocked");
    Ok(())
}

#[test]
fn edge_labels_contract() -> Result<()> {
    let page = RgbImage::from_pixel(240, 160, Rgb([240; 3]));
    let corners = [[0, 0], [220, 0], [0, 140], [220, 140]];
    let regions: Vec<_> = corners
        .into_iter()
        .enumerate()
        .map(|(i, [x, y])| crops::CropRegion {
            id: format!("r{i}-with-an-extended-shared-name-for-testing"),
            bounds: Rect([x, y, 20, 20]),
            balloon: None,
            kind: "speech".into(),
        })
        .collect();
    let mut narrow = regions.clone();
    for (i, region) in narrow.iter_mut().enumerate() {
        region.id = format!("r{i}");
    }
    assert_ne!(crops::render_overview(&page, &narrow)?.image, page);
    let tiny = RgbImage::from_pixel(30, 24, Rgb([240; 3]));
    assert!(crops::render_overview(&tiny, &regions[..1]).is_err());
    narrow[0].id = "p0001-r001".into();
    let preview = crops::render_overview(&tiny, &narrow[..1])?;
    assert_eq!(preview.scale, 1.0);
    assert_eq!(preview.image.get_pixel(29, 23), tiny.get_pixel(29, 23));
    assert!(preview.image.width() <= crops::OVERVIEW_MAX_SIDE);
    assert!(preview.image.height() <= crops::OVERVIEW_MAX_SIDE);
    assert!(
        preview
            .image
            .enumerate_pixels()
            .any(|(x, _, p)| x >= tiny.width() && p.0 != [250, 250, 248])
    );
    let sheets = crops::render_sheets(&page, &regions)?;
    assert_eq!(sheets.len(), 1);
    let sheet = &sheets[0];
    let crop = crops::crop_for(&page, &regions[0])?;
    let x = sheet.width() - crop.width() - 14;
    assert_eq!(
        image::imageops::crop_imm(sheet, x, 14, crop.width(), crop.height()).to_image(),
        crop
    );
    assert!(sheet.pixels().any(|p| p.0 == [20; 3]));
    Ok(())
}
