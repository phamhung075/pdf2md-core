//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Separate tables stay separate: two ruled tables drawn side by side share
//! visual lines but must come out as two GFM tables (left first), never one
//! table with interleaved columns; and two tables stacked inside one outer
//! frame rectangle must each keep their own header row and column count. All
//! content is synthetic placeholder text.

use super::*;
use super::regression_tests_grid::*;

/// Inner padding between an enclosing frame rectangle and its tables.
const FRAME_PAD: f64 = 6.0;
/// Vertical gap between two tables stacked inside one frame.
const STACK_GAP: f64 = 14.0;
/// Label column width of the numeric tables.
const LABEL_COL_W: f64 = 130.0;
/// Value column width of the numeric tables.
const VALUE_COL_W: f64 = 82.0;

const HEADERS: [[&str; 5]; 3] = [
    ["Quarry", "Signal", "Margin", "Volume", "Domain"],
    ["Pebble", "Design", "Ledger", "Harbor", "Cotton"],
    ["Jacket", "Yellow", "Spiral", "Window", "Temple"],
];
const LABELS: [[&str; 5]; 3] = [
    ["Gentle Amber", "Falcon Bright", "Parcel Maple", "Domain Orbit", "Island Estate"],
    ["Copper Fossil", "Decade Budget", "Delta Basin", "Violet Custom", "Kernel Volume"],
    ["Module Update", "Parcel Helmet", "Sample Castle", "Editor Region", "Beacon Falcon"],
];
const VALUES: [&str; 12] = [
    "-950,000.90", "474,093.00", "467.61", "162,000.79", "212,746.37", "902,000.46",
    "588.66", "583.26", "-930,463.40", "234,507.48", "-1,106.89", "17,713.36",
];

/// A ruled numeric table: a left-aligned label column plus `value_cols`
/// right-aligned value columns, `rows` body rows, bold header. `set` picks
/// distinct text so two tables on one page never share a cell.
fn numeric(set: usize, value_cols: usize, rows: usize, font_size: f64, row_height: f64) -> GridSpec {
    let body = (0..rows)
        .map(|r| {
            let mut row = vec![LABELS[set][r]];
            row.extend((0..value_cols).map(|c| VALUES[(set * 5 + r * 3 + c) % VALUES.len()]));
            row
        })
        .collect();
    let mut col_widths = vec![LABEL_COL_W * font_size / 10.0];
    col_widths.extend(std::iter::repeat(VALUE_COL_W * font_size / 10.0).take(value_cols));
    let mut align = vec![Align::Left];
    align.extend(std::iter::repeat(Align::Right).take(value_cols));
    GridSpec {
        header: vec![HEADERS[set][..=value_cols].to_vec()],
        body,
        spans: Vec::new(),
        col_widths,
        align,
        ruled: true,
        font_size,
        row_height,
    }
}

fn convert(content: String) -> String {
    convert_pdf_bytes_to_markdown(&page_pdf(content), &ConversionOptions::default())
        .expect("synthetic table pdf must convert")
        .markdown
}

/// Prose, then `left` and `right` drawn side by side `gap` points apart, prose.
fn side_by_side_content(left: &GridSpec, right: &GridSpec, gap: f64) -> String {
    offset_side_by_side_content(left, right, gap, 0.0)
}

/// [`side_by_side_content`] with the right table's top `drop` points lower.
fn offset_side_by_side_content(left: &GridSpec, right: &GridSpec, gap: f64, drop: f64) -> String {
    let mut out = String::new();
    let y = draw_prose(&mut out, TOP, &PROSE_BEFORE);
    let top = y - BLOCK_GAP;
    let a = draw_grid(&mut out, left, LEFT, top);
    let b = draw_grid(&mut out, right, LEFT + left.width() + gap, top - drop);
    draw_prose(&mut out, a.min(b) - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    out
}

/// Prose, then `tables` stacked inside one enclosing `re` frame, prose.
fn framed_content(tables: &[&GridSpec]) -> String {
    let mut out = String::new();
    let y = draw_prose(&mut out, TOP, &PROSE_BEFORE);
    let frame_top = y - BLOCK_GAP;
    let mut top = frame_top - FRAME_PAD;
    for t in tables {
        top = draw_grid(&mut out, t, LEFT, top) - STACK_GAP;
    }
    let bottom = top + STACK_GAP - FRAME_PAD;
    let width = tables.iter().map(|t| t.width()).fold(0.0, f64::max);
    out.push_str(&format!(
        "{:.2} {bottom:.2} {:.2} {:.2} re S\n",
        LEFT - FRAME_PAD,
        width + 2.0 * FRAME_PAD,
        frame_top - bottom
    ));
    draw_prose(&mut out, bottom - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    out
}

/// `md` holds exactly `want.len()` GFM tables, in order, each equal to its
/// drawn grid (header row first), and no table cell leaks into the prose.
fn assert_separate_tables(want: &[&GridSpec], md: &str) {
    let got = gfm_tables(md);
    let drawn: Vec<Vec<Vec<String>>> = want.iter().map(|g| g.drawn_rows()).collect();
    assert_eq!(got, drawn, "tables differ from the drawn grids:\n{md}");
    let prose: Vec<&str> = md.lines().filter(|l| !l.trim_start().starts_with('|')).collect();
    for cell in drawn.iter().flatten().flatten().filter(|c| !c.is_empty()) {
        assert!(
            !prose.iter().any(|l| l.contains(cell.as_str())),
            "table cell {cell:?} leaked into the prose:\n{md}"
        );
    }
}

#[test]
fn side_by_side_ruled_tables_stay_two_tables() {
    let (a, b) = (numeric(0, 1, 5, 10.0, 17.0), numeric(1, 1, 5, 10.0, 17.0));
    assert_separate_tables(&[&a, &b], &convert(side_by_side_content(&a, &b, 30.0)));
}

#[test]
fn side_by_side_tables_varied_columns_font_and_gap() {
    // Different value-column counts, row counts, font sizes and gutters.
    for (cols_a, cols_b, rows_a, rows_b, size, pitch, gap) in [
        (2, 1, 4, 5, 9.0, 15.0, 24.0),
        (1, 2, 5, 3, 10.0, 18.0, 40.0),
        (1, 1, 3, 4, 8.0, 14.0, 20.0),
    ] {
        let (a, b) = (numeric(0, cols_a, rows_a, size, pitch), numeric(1, cols_b, rows_b, size, pitch));
        assert_separate_tables(&[&a, &b], &convert(side_by_side_content(&a, &b, gap)));
    }
}

#[test]
fn stacked_tables_inside_one_frame_keep_own_headers_and_columns() {
    for (wide_cols, wide_rows, narrow_rows) in [(4, 4, 3), (3, 3, 4)] {
        let wide = numeric(0, wide_cols, wide_rows, 10.0, 17.0);
        let narrow = numeric(2, 1, narrow_rows, 10.0, 17.0);
        assert_separate_tables(&[&wide, &narrow], &convert(framed_content(&[&wide, &narrow])));
    }
}

#[test]
fn side_by_side_tables_with_different_font_sizes_stay_two_tables() {
    // Same row grid, different type size per table.
    for (size_a, size_b, cols_a, cols_b) in [(8.0, 10.0, 1, 1), (10.0, 8.5, 2, 1)] {
        let (a, b) = (numeric(0, cols_a, 4, size_a, 17.0), numeric(1, cols_b, 4, size_b, 17.0));
        assert_separate_tables(&[&a, &b], &convert(side_by_side_content(&a, &b, 30.0)));
    }
}

/// When the right box starts lower than the left one, the two boxes' rows no
/// longer share baselines: the offset reads as a page tilt (the ruled grid now
/// pins the axes), and each box's header search meets the other box's row on
/// its way up (skipped, it holds nothing inside the box).
#[test]
fn side_by_side_tables_with_offset_tops_stay_two_tables() {
    for drop in [8.0, 30.0] {
        let (a, b) = (numeric(0, 1, 5, 10.0, 17.0), numeric(1, 1, 5, 10.0, 17.0));
        assert_separate_tables(&[&a, &b], &convert(offset_side_by_side_content(&a, &b, 30.0, drop)));
    }
}

/// The right box starts whole rows lower, so every right row shares a
/// baseline with a left row further down and the generic scan fuses the two
/// boxes line by line. The boxes are far enough apart in height that their
/// rules no longer chain into one frame: each box is its own frame beside the
/// other, including a two-column box (three rules, closed by its row rules).
#[test]
fn side_by_side_tables_offset_by_whole_rows_stay_two_tables() {
    for (value_cols, drop) in [(1, 34.0), (2, 34.0), (1, 51.0), (2, 51.0)] {
        let (a, b) = (numeric(0, value_cols, 5, 10.0, 17.0), numeric(1, value_cols, 5, 10.0, 17.0));
        assert_separate_tables(&[&a, &b], &convert(offset_side_by_side_content(&a, &b, 30.0, drop)));
    }
}
