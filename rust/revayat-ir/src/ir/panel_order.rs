use super::{BBox, bbox_corners};

fn above(a: BBox, b: BBox) -> bool {
    let [left_a, _, right_a, bottom_a] = bbox_corners(a);
    let [left_b, top_b, right_b, _] = bbox_corners(b);
    bottom_a <= top_b && left_a.max(left_b) < right_a.min(right_b)
}

/// A tall neighboring panel can bridge distinct rows into one horizontal band.
/// Preserve the preferred source-direction order wherever possible, but never
/// visit a panel before one directly above it in the same horizontal span.
pub(super) fn respect_vertical_stacks(boxes: &[BBox], preferred: Vec<usize>) -> Vec<usize> {
    let mut incoming = preferred
        .iter()
        .map(|&index| {
            preferred
                .iter()
                .filter(|&&other| above(boxes[other], boxes[index]))
                .count()
        })
        .collect::<Vec<_>>();
    let mut result = Vec::with_capacity(preferred.len());
    // All edges point strictly downward. Choose the earliest preferred
    // available panel, giving a stable topological ordering.
    while let Some(rank) = incoming.iter().position(|&count| count == 0) {
        let index = preferred[rank];
        result.push(index);
        incoming[rank] = usize::MAX;
        for (other, count) in preferred.iter().zip(&mut incoming) {
            if above(boxes[index], boxes[*other]) {
                *count -= 1;
            }
        }
    }
    debug_assert_eq!(result.len(), preferred.len());
    result
}
