// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two columns of stacked boxes, staggered so they form one group: each box's
//! title (the loose lines above it in its own column) comes right before that
//! box, and a note under a column's last box comes right after it, left column
//! first. All content is synthetic placeholder text.

use super::render_with_tables;
use crate::layout::glyph_stream::Span;
use crate::layout::tables::TableHit;
use crate::models::BoundingBox;

/// Left and right column x-ranges of the boxes.
const LEFT: (f64, f64) = (40.0, 300.0);
const RIGHT: (f64, f64) = (410.0, 700.0);
/// Text x of each column.
const LEFT_X: f64 = 50.0;
const RIGHT_X: f64 = 420.0;
const SIZE: f64 = 9.0;
const PITCH: f64 = 12.0;
const TOP_Y: f64 = 760.0;
const PAGE_HEIGHT: f64 = 792.0;
const LINES: usize = 16;

fn span(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance: 5.0 * text.len() as f64,
        word_advance: 5.0 * text.len() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn hit(start: usize, end: usize, (x0, x1): (f64, f64), label: &str) -> TableHit {
    let rows = (start..=end).map(|i| vec![format!("{label}{i}"), format!("{i}.5")]).collect();
    TableHit { start, end, rows, bbox: BoundingBox::new(x0, 100.0, x1, 700.0) }
}

/// Line `i` of the page: the left column's text then the right column's.
fn page_lines(left: &[(usize, &str)], right: &[(usize, &str)], cells: &[(usize, usize, f64, &str)]) -> Vec<Vec<Span>> {
    (0..LINES)
        .map(|i| {
            let y = TOP_Y - PITCH * i as f64;
            let mut line = Vec::new();
            for (x, own) in [(LEFT_X, left), (RIGHT_X, right)] {
                if let Some((_, text)) = own.iter().find(|(k, _)| *k == i) {
                    line.push(span(text, x, y));
                }
            }
            for &(lo, hi, x, label) in cells {
                if (lo..=hi).contains(&i) {
                    line.push(span(&format!("{label}{i}"), x, y));
                }
            }
            line.sort_by(|a, b| a.x.total_cmp(&b.x));
            line
        })
        .collect()
}

fn at(md: &str, needle: &str) -> usize {
    md.find(needle).unwrap_or_else(|| panic!("{needle:?} missing:\n{md}"))
}

#[test]
fn stacked_box_titles_stay_with_their_boxes() {
    // Left: box A lines 1-6, title B line 8, box B lines 9-13, note line 14.
    // Right: box C lines 1-4, title D line 5, box D lines 6-15.
    let left = [(8, "Pebble harbor title"), (14, "Note under the cotton box")];
    let right = [(5, "Signal ledger title")];
    let cells = [(1, 6, LEFT_X, "amber"), (9, 13, LEFT_X, "maple"), (1, 4, RIGHT_X, "falcon"), (6, 15, RIGHT_X, "orbit")];
    let lines = page_lines(&left, &right, &cells);
    let tables = vec![hit(1, 6, LEFT, "amber"), hit(1, 4, RIGHT, "falcon"), hit(6, 15, RIGHT, "orbit"), hit(9, 13, LEFT, "maple")];
    let md = render_with_tables(&lines, &tables, PAGE_HEIGHT, None);
    let order = [
        at(&md, "| amber1"),
        at(&md, "Pebble harbor title"),
        at(&md, "| maple9"),
        at(&md, "Note under the cotton box"),
        at(&md, "| falcon1"),
        at(&md, "Signal ledger title"),
        at(&md, "| orbit6"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "titles not beside their boxes:\n{md}");
}

/// A word beside a box, inside the box's own column (a unit or a side note
/// past its right rule), is kept and follows that box.
#[test]
fn word_beside_a_stacked_box_follows_it() {
    let left = [(8, "Pebble harbor title")];
    let right = [(5, "Signal ledger title")];
    let cells = [(1, 6, LEFT_X, "amber"), (9, 13, LEFT_X, "maple"), (1, 4, RIGHT_X, "falcon"), (6, 15, RIGHT_X, "orbit")];
    let mut lines = page_lines(&left, &right, &cells);
    // Past box A's right edge, short of the gutter between the columns.
    lines[3].insert(1, span("percent", LEFT.1 + 10.0, TOP_Y - 3.0 * PITCH));
    let tables = vec![hit(1, 6, LEFT, "amber"), hit(1, 4, RIGHT, "falcon"), hit(6, 15, RIGHT, "orbit"), hit(9, 13, LEFT, "maple")];
    let md = render_with_tables(&lines, &tables, PAGE_HEIGHT, None);
    let order = [at(&md, "| amber1"), at(&md, "percent"), at(&md, "Pebble harbor title"), at(&md, "| maple9")];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "beside word misplaced:\n{md}");
}
