use image::{Rgb, RgbImage};
use revayat_ir::{ComicDocument, stages};
use revayat_vision::{Rect, masks};
use serde_json::json;

fn lettered_balloon(with_notch: bool) -> RgbImage {
    RgbImage::from_fn(120, 100, |x, y| {
        let notch = with_notch && x >= 81 && (52..58).contains(&y);
        let chamber = (40..85).contains(&x) && (34..73).contains(&y) && !notch;
        let tail = x == 56 && y < 39;
        let ink = (51..55).contains(&x) && (46..51).contains(&y);
        Rgb([if (chamber || tail) && !ink { 245 } else { 20 }; 3])
    })
}

#[test]
fn mask_and_clean_replay_the_same_clipped_balloon_contour() -> Result<(), Box<dyn std::error::Error>>
{
    let original = lettered_balloon(false);
    let panel = Rect([6, 6, 108, 88]);
    let anchor = Rect([48, 41, 19, 15]);
    let (balloon, mask_paper) = masks::resolve_balloon_with_interior(
        &masks::page_luminance(&original),
        anchor,
        None,
        Some(panel),
        false,
    )?
    .expect("find the chamber without following its narrow tail beyond the search window");
    let mask_geometry = masks::balloon_geometry_from_interior(balloon, &mask_paper)?;
    let saved = serde_json::from_value(mask_geometry.clone())?;
    let rebuilt = masks::resolve_balloon(&original, anchor, Some(saved), Some(panel), false)?
        .expect("reopen the serialized search with the same source and panel");
    let (clean_paper, open) = masks::balloon_paper(&original, rebuilt)?;
    assert!(!open);
    assert_eq!(mask_paper.bounds, clean_paper.bounds);
    assert_eq!(mask_paper.pixels, clean_paper.pixels);
    let clean_geometry = masks::balloon_geometry(&original, rebuilt)?;
    assert_eq!(mask_geometry, clean_geometry);

    let mut doc: ComicDocument = serde_json::from_value(json!({
        "pages": [{"id": "p0001", "width": 120, "height": 100, "regions": [
            {"id": "p0001_r001", "bbox": anchor, "kind": "speech", "balloon": mask_geometry}
        ]}]
    }))?;
    stages::stamp_stage(&mut doc, "masks", Default::default(), None, None)?;
    let replace_geometry = |doc: &mut ComicDocument, geometry| {
        doc.pages[0].regions[0]
            .extra
            .insert("balloon".into(), geometry);
    };
    replace_geometry(&mut doc, clean_geometry);
    assert!(stages::stale_pages(&doc, "masks")?.is_empty());

    let modified = lettered_balloon(true);
    let changed = masks::resolve_balloon(&modified, anchor, Some(saved), Some(panel), false)?
        .expect("recover the chamber after the wall moves");
    assert_eq!(changed.bounds, rebuilt.bounds);
    replace_geometry(&mut doc, masks::balloon_geometry(&modified, changed)?);
    assert_eq!(stages::stale_pages(&doc, "masks")?, ["p0001"]);
    Ok(())
}
