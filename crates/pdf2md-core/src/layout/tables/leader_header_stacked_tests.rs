// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for header labels placed by x over the value columns of a
//! dot-leader table: a wide label overhanging the gutter, and a two-line
//! label stacked across the header row's baseline. Synthetic text only.

use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 8.0;
/// Glyph advance in em.
const GLYPH_EM: f64 = 0.5;
/// Left edge of the stub column.
const STUB_X: f64 = 20.0;
/// Left edge of the first value column.
const FIRST_COL_X: f64 = 100.0;
/// Width of one value column (its values' extent).
const COL_WIDTH: f64 = 50.0;
/// Gutter between two value columns: narrower than a label overhang allows
/// at the gutter's midpoint.
const COL_GAP: f64 = 3.0;
/// Baseline of the header row.
const HEADER_Y: f64 = 600.0;
/// Distance between two body baselines.
const LINE_PITCH: f64 = 12.0;
/// Offset of a stacked label's two lines above and below the header row's
/// baseline (half their own line pitch).
const STACK_OFFSET: f64 = 5.5;

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = GLYPH_EM * SIZE * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn col_x0(k: usize) -> f64 {
    FIRST_COL_X + k as f64 * (COL_WIDTH + COL_GAP)
}

fn cols(n: usize) -> Vec<ValueColumn> {
    (0..n).map(|k| ValueColumn { x0: col_x0(k), x1: col_x0(k) + COL_WIDTH }).collect()
}

/// `text` centred over value column `k`.
fn centred(text: &str, k: usize, y: f64) -> Span {
    let width = GLYPH_EM * SIZE * text.chars().count() as f64;
    span(text, col_x0(k) + 0.5 * (COL_WIDTH - width), y)
}

/// One data row under the header: a stub label and a value in each column.
fn body_line(n: usize) -> Vec<Span> {
    let mut line = vec![span("Coin", STUB_X, HEADER_Y - 2.0 * LINE_PITCH)];
    line.extend((0..n).map(|k| span("1,279", col_x0(k) + COL_WIDTH - 20.0, HEADER_Y - 2.0 * LINE_PITCH)));
    line
}

fn owned(row: &[&str]) -> Vec<String> {
    row.iter().map(|s| s.to_string()).collect()
}

fn header_of(lines: &[Vec<Span>], n: usize) -> Vec<Vec<String>> {
    leader_header_rows(lines, lines.len() - 1, &cols(n)).into_iter().map(|(_, row)| row).collect()
}

/// A per-column label wider than its column ("Philadelphia") that starts a
/// fraction of a point left of the gutter's midpoint, but overlaps no other
/// column's values, still labels the column under it: the row is read per
/// column, every label in its own column, not as group labels laid over
/// the columns by nearest centre.
#[test]
fn wide_label_overhanging_the_gutter_labels_its_own_column() {
    let n = 6;
    let wide = span("Philadelphia", col_x0(1) - 0.5 * COL_GAP - 0.4, HEADER_Y);
    let lines = vec![
        vec![
            span("Item", STUB_X, HEADER_Y),
            centred("Total", 0, HEADER_Y),
            wide,
            centred("Boston", 2, HEADER_Y),
            centred("Dallas", 4, HEADER_Y),
        ],
        body_line(n),
    ];
    assert!(lines[0][2].x + lines[0][2].advance < col_x0(2), "the wide label stays clear of the next column");
    assert_eq!(header_of(&lines, n), [owned(&["Item", "Total", "Philadelphia", "Boston", "", "Dallas", ""])]);
}

/// A label overhanging its slot by less than the overhang limit but across
/// a narrow gutter onto the previous column's values touches two columns:
/// it is not a per-column label, and the line is not read per column.
#[test]
fn label_reaching_the_previous_columns_values_is_not_a_column_label() {
    let n = 6;
    let reaching = span("Philadelphia", col_x0(1) - COL_GAP - 0.5, HEADER_Y);
    assert!(col_x0(1) - reaching.x <= 0.5 * SIZE, "within the overhang limit");
    let lines = vec![
        vec![
            span("Item", STUB_X, HEADER_Y),
            centred("Total", 0, HEADER_Y),
            reaching,
            centred("Boston", 2, HEADER_Y),
            centred("Dallas", 4, HEADER_Y),
        ],
        body_line(n),
    ];
    assert_ne!(header_of(&lines, n), [owned(&["Item", "Total", "Philadelphia", "Boston", "", "Dallas", ""])]);
}

/// A label centred on the gutter between two columns, over the values of
/// both, is not a per-column label: the line still reads as group labels.
#[test]
fn label_over_two_columns_is_not_a_column_label() {
    let n = 4;
    let gutter_mid = |k: usize| col_x0(k) + COL_WIDTH + 0.5 * COL_GAP;
    let over = |text: &str, k: usize| {
        let width = GLYPH_EM * SIZE * text.chars().count() as f64;
        span(text, gutter_mid(k) - 0.5 * width, HEADER_Y)
    };
    let lines = vec![vec![over("Year 2025", 0), over("Year 2026", 2)], body_line(n)];
    assert_eq!(header_of(&lines, n), [owned(&["", "Year 2025", "", "Year 2026", ""])]);
}

/// Labels of the header row's single-line columns between "Total" and the
/// stacked labels.
const FILLERS: [&str; 4] = ["Boston", "Atlanta", "Chicago", "Denver"];

/// The header row with two-line labels ("Kansas" / "City") set in their
/// own columns, the first line a half line above the row's baseline and the
/// second a half line below, over `n` value columns: "Total", fillers,
/// "Kansas City", "Dallas", "San Francisco".
fn stacked_header(n: usize) -> Vec<Vec<Span>> {
    let mut row = vec![span("Item", STUB_X, HEADER_Y), centred("Total", 0, HEADER_Y)];
    row.extend((1..n - 3).map(|k| centred(FILLERS[k - 1], k, HEADER_Y)));
    row.push(centred("Dallas", n - 2, HEADER_Y));
    vec![
        vec![centred("Kansas", n - 3, HEADER_Y + STACK_OFFSET), centred("San", n - 1, HEADER_Y + STACK_OFFSET)],
        row,
        vec![centred("City", n - 3, HEADER_Y - STACK_OFFSET), centred("Francisco", n - 1, HEADER_Y - STACK_OFFSET)],
        body_line(n),
    ]
}

/// Each stacked label joins the header row in the column under it, one
/// header row in all. Over many columns the stacked lines' few labels read
/// as group labels, over few columns per column; either way.
#[test]
fn stacked_labels_straddling_the_header_row_join_it_in_their_columns() {
    let wide = header_of(&stacked_header(8), 8);
    let expected = ["Item", "Total", "Boston", "Atlanta", "Chicago", "Denver", "Kansas City", "Dallas", "San Francisco"];
    assert_eq!(wide, [owned(&expected)]);
    let narrow = header_of(&stacked_header(4), 4);
    assert_eq!(narrow, [owned(&["Item", "Total", "Kansas City", "Dallas", "San Francisco"])]);
}

/// The joined row keeps the header row's own line (its label column is read
/// from it again when a line-number column is split off), and the header
/// band starts at the upper stacked line, so the table covers both stacked
/// lines.
#[test]
fn joined_row_keeps_its_line_and_the_band_starts_at_the_upper_stacked_line() {
    let lines = stacked_header(8);
    let (rows, top) = ruled_leader_header_band(&lines, 3, &cols(8), &[]);
    assert_eq!(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1]);
    assert_eq!(top, Some(0));
}

/// A line a whole line pitch above the header row and one a half line below
/// it do not straddle the row's baseline: they are not one stacked label,
/// and stay rows of their own.
#[test]
fn lines_unevenly_above_and_below_the_header_row_are_not_stacked() {
    let mut lines = stacked_header(5);
    for s in &mut lines[0] {
        s.y = HEADER_Y + LINE_PITCH;
    }
    let rows = header_of(&lines, 5);
    assert_eq!(rows.len(), 3, "{rows:?}");
}

/// A label over one column above the header row and labels over two columns
/// below it are a spanner over sub-labels, not one stacked label: rows of
/// their own.
#[test]
fn lines_over_different_columns_are_not_stacked() {
    let mut lines = stacked_header(5);
    lines[0].pop();
    let rows = header_of(&lines, 5);
    assert_eq!(rows.len(), 3, "{rows:?}");
}

/// Lines above and below the header row over columns the row labels itself
/// are not the rest of its labels: rows of their own.
#[test]
fn lines_over_labelled_columns_are_not_stacked() {
    let n = 5;
    let mut lines = stacked_header(n);
    lines[1].push(centred("Reno", n - 3, HEADER_Y));
    let rows = header_of(&lines, n);
    assert_eq!(rows.len(), 3, "{rows:?}");
}

/// A label on the midpoint of a gutter wider than itself, over no column's
/// values, is not a per-column label either: the line reads as group labels.
#[test]
fn label_in_a_wide_gutter_is_not_a_column_label() {
    let cols: Vec<ValueColumn> = [(100.0, 130.0), (160.0, 190.0), (220.0, 250.0), (280.0, 310.0)]
        .iter()
        .map(|&(x0, x1)| ValueColumn { x0, x1 })
        .collect();
    let width = GLYPH_EM * SIZE * 4.0;
    let line = vec![span("2025", 145.0 - 0.5 * width, HEADER_Y), span("2026", 265.0 - 0.5 * width, HEADER_Y)];
    let body = vec![span("Coin", STUB_X, HEADER_Y - LINE_PITCH), span("12.5", 110.0, HEADER_Y - LINE_PITCH)];
    let rows: Vec<Vec<String>> = leader_header_rows(&[line, body], 1, &cols).into_iter().map(|(_, r)| r).collect();
    assert_eq!(rows, [owned(&["", "2025", "", "2026", ""])]);
}

/// Lines above and below the header row that also carry label-column text
/// are header rows of their own, not a stacked label (the label-column text
/// is a column the line below does not label).
#[test]
fn lines_with_label_column_text_are_not_stacked() {
    let mut lines = stacked_header(5);
    lines[0].insert(0, span("Assets", STUB_X, HEADER_Y + STACK_OFFSET));
    let rows = header_of(&lines, 5);
    assert_eq!(rows.len(), 3, "{rows:?}");
}

/// A label far wider than its column, right-aligned over it and running
/// past the gutter's midpoint by a good part of its length (over no other
/// column's values), is not read as that column's label: the line is not
/// read per column.
#[test]
fn label_running_far_past_its_column_is_not_a_column_label() {
    let cols: Vec<ValueColumn> = [(100.0, 120.0), (160.0, 180.0), (220.0, 240.0), (280.0, 300.0)]
        .iter()
        .map(|&(x0, x1)| ValueColumn { x0, x1 })
        .collect();
    let right_aligned = |text: &str, x1: f64| span(text, x1 - GLYPH_EM * SIZE * text.chars().count() as f64, HEADER_Y);
    let line = vec![right_aligned("Alpha", 120.0), right_aligned("Telecommuni", 180.0), right_aligned("Gamma", 240.0)];
    assert!(line[1].x < 140.0 && line[1].x > 120.0, "the long label passes the gutter midpoint, clear of the first column");
    let body = vec![span("Coin", STUB_X, HEADER_Y - LINE_PITCH), span("12.5", 104.0, HEADER_Y - LINE_PITCH)];
    let rows: Vec<Vec<String>> = leader_header_rows(&[line, body], 1, &cols).into_iter().map(|(_, r)| r).collect();
    assert_ne!(rows, [owned(&["", "Alpha", "Telecommuni", "Gamma", ""])]);
}

/// A dense table under a header row with stacked labels starts at the upper
/// stacked line: both stacked lines are inside the table, none left above it
/// as loose text, and its header is the one joined row.
#[test]
fn dense_table_under_stacked_labels_starts_at_the_upper_line() {
    let n = 8;
    let mut lines = stacked_header(n);
    lines.pop();
    for r in 0..3 {
        let y = HEADER_Y - (2.0 + r as f64) * LINE_PITCH;
        let mut row = vec![span("Coin", STUB_X, y)];
        row.extend((0..n).map(|k| span("12,345,678", col_x0(k) + COL_WIDTH - 40.0, y)));
        lines.push(row);
    }
    let hits = crate::layout::tables::apply_leader_table_model(&lines, Vec::new());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].start, 0);
    let expected = ["Item", "Total", "Boston", "Atlanta", "Chicago", "Denver", "Kansas City", "Dallas", "San Francisco"];
    assert_eq!(hits[0].rows[0], owned(&expected));
}

/// Value columns `width` wide set `gap` apart, from [`FIRST_COL_X`].
fn spaced_cols(n: usize, width: f64, gap: f64) -> Vec<ValueColumn> {
    (0..n).map(|k| FIRST_COL_X + k as f64 * (width + gap)).map(|x0| ValueColumn { x0, x1: x0 + width }).collect()
}

/// `text` set right-aligned to `x1` on the header row.
fn right_aligned(text: &str, x1: f64) -> Span {
    span(text, x1 - GLYPH_EM * SIZE * text.chars().count() as f64, HEADER_Y)
}

/// The header rows read over `cols` from header line `line` above one body
/// row with a value in the first column.
fn rows_over(line: Vec<Span>, cols: &[ValueColumn]) -> Vec<Vec<String>> {
    let body = vec![span("Coin", STUB_X, HEADER_Y - LINE_PITCH), span("12.5", cols[0].x0, HEADER_Y - LINE_PITCH)];
    leader_header_rows(&[line, body], 1, cols).into_iter().map(|(_, r)| r).collect()
}

/// Column width and gutter of the stock-index geometry: a gutter as wide
/// as a column, so a right-aligned label runs well past its column into it.
const INDEX_COL_WIDTH: f64 = 20.0;
const INDEX_COL_GAP: f64 = 20.0;

/// A right-aligned label ("Telecoms") overhanging its column by 1.5 em
/// into a gutter, past the gutter's midpoint but over no other column's
/// values, does not label its column: the overhang limit is well under the
/// gutter, so the line is not read per column (stock-index tables, where a
/// per-column reading of such a line breaks the table's body).
#[test]
fn label_overhanging_its_column_by_one_and_a_half_em_is_not_a_column_label() {
    let cols = spaced_cols(6, INDEX_COL_WIDTH, INDEX_COL_GAP);
    let line = vec![right_aligned("Abc", cols[1].x1 - 4.0), right_aligned("Telecoms", cols[2].x1), right_aligned("Gamma", cols[3].x1)];
    let overhang = cols[2].x0 - line[1].x;
    assert!((overhang - 1.5 * SIZE).abs() < 1e-9 && line[1].x < cols[2].x0 - 0.5 * INDEX_COL_GAP && line[1].x > cols[1].x1);
    assert_eq!(rows_over(line, &cols), [owned(&["", "Abc", "", "Telecoms", "Gamma", "", ""])]);
}

/// Gutter of the boundary cases: narrower than the overhang limit, so a
/// label past the limit still reaches no other column.
const NARROW_GAP: f64 = 6.0;

/// The header line over six narrow-gutter columns with a label centred in
/// column 1, one right-aligned in column 3, and one in column 2
/// overhanging it on the left by `em`; column 0 is unlabelled.
fn overhang_line(cols: &[ValueColumn], em: f64) -> Vec<Span> {
    let label = "Telecoms";
    let width = GLYPH_EM * SIZE * label.chars().count() as f64;
    let over = span(label, cols[2].x0 - em * SIZE, HEADER_Y);
    let fill = width - em * SIZE;
    assert!(fill <= cols[2].x1 - cols[2].x0 && over.x > cols[1].x1 && over.x < cols[2].x0 - 0.5 * NARROW_GAP);
    vec![right_aligned("Abc", cols[1].x1 - 0.5 * (cols[1].x1 - cols[1].x0)), over, right_aligned("Gamma", cols[3].x1)]
}

/// Just under the overhang limit (0.45 em, past the gutter's midpoint) a
/// label still labels its own column: the line reads per column.
#[test]
fn label_overhanging_just_under_the_limit_labels_its_column() {
    let cols = spaced_cols(6, COL_WIDTH, NARROW_GAP);
    assert_eq!(rows_over(overhang_line(&cols, 0.45), &cols), [owned(&["", "", "Abc", "Telecoms", "Gamma", "", ""])]);
}

/// Just over the overhang limit (0.6 em, still clear of the previous
/// column) a label does not label its column: the line is not read per
/// column.
#[test]
fn label_overhanging_just_over_the_limit_is_not_a_column_label() {
    let cols = spaced_cols(6, COL_WIDTH, NARROW_GAP);
    assert_eq!(rows_over(overhang_line(&cols, 0.6), &cols), [owned(&["", "Abc", "", "Telecoms", "Gamma", "", ""])]);
}
