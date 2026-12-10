// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two columns of stacked ruled boxes, staggered so each box meets one or two
//! boxes of the other column: every box is emitted, left column first.

use super::group_tables;
use crate::layout::tables::TableHit;
use crate::models::BoundingBox;

/// Left and right column x-ranges.
const LEFT: (f64, f64) = (46.0, 396.0);
const RIGHT: (f64, f64) = (414.0, 704.0);

fn hit(start: usize, end: usize, (x0, x1): (f64, f64), label: &str) -> TableHit {
    let rows = (start..=end).map(|i| vec![format!("{label} {i}"), format!("{i}.5")]).collect();
    TableHit { start, end, rows, bbox: BoundingBox::new(x0, 100.0, x1, 500.0) }
}

#[test]
fn staggered_boxes_in_two_columns_are_all_kept() {
    let hits = vec![
        hit(3, 17, LEFT, "employment"),
        hit(3, 11, RIGHT, "position"),
        hit(16, 24, RIGHT, "lending"),
        hit(23, 31, LEFT, "graduates"),
    ];
    let groups = group_tables(&hits);
    let mut kept: Vec<(usize, usize)> = groups.iter().flat_map(|g| g.hits.iter().map(|h| (h.start, h.end))).collect();
    kept.sort();
    assert_eq!(kept, vec![(3, 11), (3, 17), (16, 24), (23, 31)]);
}
