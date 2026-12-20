use super::*;

pub(super) fn split_shared_interiors(regions: &[TextRegion]) -> Result<Vec<Option<RegionMask>>> {
    let mut interiors = regions
        .iter()
        .map(|r| r.interior.clone())
        .collect::<Vec<_>>();
    let mut assigned = BTreeSet::new();
    let mut order = (0..regions.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| &regions[index].id);
    for (position, &i) in order.iter().enumerate() {
        let region = &regions[i];
        let Some(interior) = &region.interior else {
            continue;
        };
        if !assigned.insert(i) {
            continue;
        }
        let members = order[position..]
            .iter()
            .map(|&index| (index, &regions[index]))
            .filter(|(index, other)| {
                if *index != i && assigned.contains(index) {
                    return false;
                }
                other
                    .interior
                    .as_ref()
                    .is_some_and(|m| m.bounds == interior.bounds && m.pixels == interior.pixels)
            })
            .collect::<Vec<_>>();
        if members.len() < 2 {
            continue;
        }
        let anchors = members.iter().map(|(_, r)| r.bounds).collect::<Vec<_>>();
        let seam = anchors
            .iter()
            .map(|anchor| anchor.width().min(anchor.height()))
            .min()
            .unwrap_or(0)
            / 20;
        let partitions = partition_shared_interiors(
            &interior.pixels,
            [interior.bounds.x(), interior.bounds.y()],
            &anchors,
            seam.clamp(1, 8),
        )?;
        for ((index, member), pixels) in members.into_iter().zip(partitions) {
            assigned.insert(index);
            let original = member.interior.as_ref().unwrap_or(interior);
            let pixels = GrayImage::from_fn(pixels.width(), pixels.height(), |x, y| {
                let (gx, gy) = (interior.bounds.x() + x, interior.bounds.y() + y);
                if pixels.get_pixel(x, y)[0] != 0 && original.bounds.contains(gx, gy) {
                    *original
                        .pixels
                        .get_pixel(gx - original.bounds.x(), gy - original.bounds.y())
                } else {
                    Luma([0])
                }
            });
            interiors[index] = Some(trim_interior(RegionMask {
                bounds: interior.bounds,
                pixels,
            }));
        }
    }
    split_partial(regions, &mut interiors);
    for (i, interior) in interiors.iter_mut().enumerate() {
        let Some(mask) = interior.as_mut() else {
            continue;
        };
        let own = regions[i].bounds;
        let foreign = regions
            .iter()
            .enumerate()
            .filter_map(|(j, other)| {
                if i == j || own.intersection(other.bounds).is_some() {
                    return None;
                }
                let paper = regions[i].interior.as_ref()?;
                (paper.bounds.intersection(other.bounds) == Some(other.bounds)
                    && (other.bounds.y()..other.bounds.bottom()).all(|y| {
                        (other.bounds.x()..other.bounds.right()).all(|x| active(paper, x, y))
                    }))
                .then(|| mask.bounds.intersection(other.bounds))
                .flatten()
                .map(|overlap| (other.bounds, overlap))
            })
            .collect::<Vec<_>>();
        for (sibling, overlap) in foreign {
            // If the paper reached a disjoint box, keep this lobe on its own side of the gap.
            let cutoff = if own.bottom() <= sibling.y() {
                Rect([
                    mask.bounds.x(),
                    mask.bounds.y().min(sibling.y()),
                    mask.bounds.width(),
                    sibling.y().saturating_sub(mask.bounds.y()),
                ])
            } else if sibling.bottom() <= own.y() {
                Rect([
                    mask.bounds.x(),
                    sibling.bottom(),
                    mask.bounds.width(),
                    mask.bounds.bottom().saturating_sub(sibling.bottom()),
                ])
            } else if own.right() <= sibling.x() {
                Rect([
                    mask.bounds.x(),
                    mask.bounds.y(),
                    sibling.x().saturating_sub(mask.bounds.x()),
                    mask.bounds.height(),
                ])
            } else if sibling.right() <= own.x() {
                Rect([
                    sibling.right(),
                    mask.bounds.y(),
                    mask.bounds.right().saturating_sub(sibling.right()),
                    mask.bounds.height(),
                ])
            } else {
                continue;
            };
            let mut overlap_paper = 0u64;
            for y in overlap.y()..overlap.bottom() {
                for x in overlap.x()..overlap.right() {
                    if mask
                        .pixels
                        .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
                        != 0
                    {
                        overlap_paper += 1;
                    }
                }
            }
            if overlap_paper < 4 {
                continue;
            }
            for (x, y, p) in mask.pixels.enumerate_pixels_mut() {
                if !cutoff.contains(mask.bounds.x() + x, mask.bounds.y() + y) {
                    p[0] = 0;
                }
            }
        }
        *mask = trim_interior(mask.clone());
    }
    Ok(interiors)
}

pub(super) fn trim_interior(mask: RegionMask) -> RegionMask {
    let Some(local) = crate::mask_bounds(&mask.pixels) else {
        return mask;
    };
    let pixels = image::imageops::crop_imm(
        &mask.pixels,
        local.x(),
        local.y(),
        local.width(),
        local.height(),
    )
    .to_image();
    let bounds = Rect([
        mask.bounds.x() + local.x(),
        mask.bounds.y() + local.y(),
        local.width(),
        local.height(),
    ]);
    RegionMask { bounds, pixels }
}

fn active(mask: &RegionMask, x: u32, y: u32) -> bool {
    mask.bounds.contains(x, y)
        && mask
            .pixels
            .get_pixel(x - mask.bounds.x(), y - mask.bounds.y())[0]
            != 0
}

fn split_partial(regions: &[TextRegion], interiors: &mut [Option<RegionMask>]) {
    let score = |region: &TextRegion, x: u32, y: u32| {
        let [cx, cy] = region.bounds.center();
        let (x, y) = (i128::from(x), i128::from(y));
        let dx = x - i128::from(cx);
        let dy = y - i128::from(cy);
        dx * dx + dy * dy
    };
    for i in 0..regions.len() {
        let Some(a) = &regions[i].interior else {
            continue;
        };
        for (j, b_region) in regions.iter().enumerate().skip(i + 1) {
            let Some(b) = &b_region.interior else {
                continue;
            };
            let Some(overlap) = a.bounds.intersection(b.bounds) else {
                continue;
            };
            if a.bounds == b.bounds && a.pixels == b.pixels {
                continue;
            }
            let (left, right) = interiors.split_at_mut(j);
            let (Some(first), Some(second)) = (&mut left[i], &mut right[0]) else {
                continue;
            };
            let a_region = &regions[i];
            let min_side = [a_region.bounds, b_region.bounds]
                .iter()
                .map(|r| r.width().min(r.height()))
                .min()
                .unwrap_or(1);
            let seam = (min_side / 20).clamp(1, 8);
            let a_wins = |x, y| {
                (score(a_region, x, y), &a_region.id) < (score(b_region, x, y), &b_region.id)
            };
            for y in overlap.y()..overlap.bottom() {
                for x in overlap.x()..overlap.right() {
                    if !active(a, x, y) || !active(b, x, y) {
                        continue;
                    }
                    let winner = a_wins(x, y);
                    let seam = [
                        (x.saturating_sub(seam), y),
                        (x.saturating_add(seam), y),
                        (x, y.saturating_sub(seam)),
                        (x, y.saturating_add(seam)),
                    ]
                    .into_iter()
                    .any(|(x, y)| a_wins(x, y) != winner);
                    if (!winner || seam) && first.bounds.contains(x, y) {
                        first
                            .pixels
                            .get_pixel_mut(x - first.bounds.x(), y - first.bounds.y())[0] = 0;
                    }
                    if (winner || seam) && second.bounds.contains(x, y) {
                        second
                            .pixels
                            .get_pixel_mut(x - second.bounds.x(), y - second.bounds.y())[0] = 0;
                    }
                }
            }
        }
    }
}

#[test]
fn shared_interiors_contract() -> Result<()> {
    for (left_end, right_start) in [(30, 30), (37, 23), (60, 0)] {
        let mut left = TextRegion::new("left", Rect([8, 12, 12, 12]), "ب");
        let mut right = TextRegion::new("right", Rect([40, 12, 12, 12]), "ب");
        let mask = |allowed: &dyn Fn(u32) -> bool| RegionMask {
            bounds: Rect([0, 0, 60, 36]),
            pixels: GrayImage::from_fn(60, 36, |x, _| Luma([u8::from(allowed(x)) * 255])),
        };
        left.interior = Some(mask(&|x| x < left_end));
        right.interior = Some(mask(&|x| x >= right_start));
        let first = split_shared_interiors(&[left.clone(), right.clone()])?;
        let reversed = split_shared_interiors(&[right, left])?;
        let l = first[0].as_ref().unwrap();
        let r = first[1].as_ref().unwrap();
        assert!(active(l, 12, 18));
        assert!(active(r, 48, 18));
        for y in 0..36 {
            for x in 0..60 {
                let (a, b) = (active(l, x, y), active(r, x, y));
                assert!(!(a && b));
                assert_eq!(a, active(reversed[1].as_ref().unwrap(), x, y));
                assert_eq!(b, active(reversed[0].as_ref().unwrap(), x, y));
                if x < left_end && x < right_start {
                    assert!(a);
                }
                if x >= left_end && x >= right_start {
                    assert!(b);
                }
            }
        }
    }
    Ok(())
}
