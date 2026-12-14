// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Restored outer edges of a detected frame (see `open_edges::restored_edges`)
//! apply only on a side the frame leaves open. All content synthetic.

use super::find_frames;
use crate::layout::glyph_stream::Span;

const SIZE: f64 = 8.0;
/// Interior column rules (pitch 40) over the band 300..500.
const COLUMN_RULES: [f64; 5] = [180.0, 220.0, 260.0, 300.0, 340.0];
const LO: f64 = 300.0;
const HI: f64 = 500.0;
/// The table's left border: a page-high rule the frame adopts.
const LEFT_BORDER: f64 = 100.0;
/// An in-band rule crossing every column rule, running past the left border
/// over a column of side labels, and one column past the last rule.
const CROSSING: (f64, f64, f64) = (480.0, 40.0, 380.0);

fn sp(text: &str, x: f64, y: f64) -> Span {
    let w = 0.5 * SIZE * text.chars().count() as f64;
    Span { text: text.into(), x, y, size: SIZE, advance: w, word_advance: w, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

/// Four rows: a side label left of the border, a row label inside it and a
/// value in every column, the last one past the last column rule included.
fn lines() -> Vec<Vec<Span>> {
    (0..4)
        .map(|k| {
            let y = 470.0 - 10.0 * k as f64;
            let mut l = vec![sp("Side", 50.0, y), sp(&format!("Month{k}"), 106.0, y)];
            l.extend([186.0, 226.0, 266.0, 306.0, 346.0].iter().map(|&x| sp("1,234", x, y)));
            l
        })
        .collect()
}

/// The frame adopts the left border, so its left side is closed: the crossing
/// rule's overhang past the border restores no left edge (the side labels stay
/// out of the table); the open right side still gets its last column.
#[test]
fn a_side_closed_by_an_adopted_border_gets_no_restored_edge() {
    let mut verticals: Vec<(f64, f64, f64)> = COLUMN_RULES.iter().map(|&x| (x, LO, HI)).collect();
    verticals.push((LEFT_BORDER, 0.0, 800.0));
    let frames = find_frames(&lines(), &verticals, &[CROSSING]);
    let frame = frames.iter().find(|f| f.boundaries.first() == Some(&LEFT_BORDER)).expect("frame with the adopted border");
    assert!(frame.restored.0.is_empty(), "{:?}", frame.restored);
    assert_eq!(frame.restored.1, vec![CROSSING.2], "{:?}", frame.restored);
}
