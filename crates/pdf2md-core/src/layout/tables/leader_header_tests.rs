// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the header rows read above a dot-leader table. Synthetic
//! text only.

use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 8.0;
/// Glyph advance in em.
const GLYPH_EM: f64 = 0.5;
/// Distance between two baselines.
const LINE_PITCH: f64 = 12.0;
/// Baseline of the data row (the lowest line).
const DATA_Y: f64 = 600.0;
/// Left and right edge of the two value columns.
const COLS: [(f64, f64); 2] = [(200.0, 240.0), (260.0, 300.0)];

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

fn cols() -> Vec<ValueColumn> {
    COLS.iter().map(|&(x0, x1)| ValueColumn { x0, x1 }).collect()
}

/// A line holding one label per value column, each set inside its column.
fn per_column(texts: [&str; 2], y: f64) -> Vec<Span> {
    COLS.iter().zip(texts).map(|(&(x0, _), t)| span(t, x0 + 4.0, y)).collect()
}

/// `top` over a "(1) (2)" column-number row over one data row; the header
/// rows read above the data row, as their per-column labels.
fn header_over_numbers(top: [&str; 2]) -> Vec<Vec<String>> {
    let lines = vec![
        per_column(top, DATA_Y + 2.0 * LINE_PITCH),
        per_column(["(1)", "(2)"], DATA_Y + LINE_PITCH),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    leader_header_rows(&lines, 2, &cols()).into_iter().map(|(_, row)| row[1..].to_vec()).collect()
}

/// A per-column row of years or words above the column-number row is part of
/// the header.
#[test]
fn year_or_word_row_above_column_numbers_is_a_header_row() {
    for top in [["2024", "2025"], ["Total", "Other"]] {
        let rows = header_over_numbers(top);
        assert_eq!(rows, [top.map(String::from).to_vec(), vec!["(1)".to_string(), "(2)".to_string()]], "{top:?}");
    }
}

/// A row of figures above the column-number row (the last row of a table
/// above) stops the header.
#[test]
fn figure_row_above_column_numbers_is_not_a_header_row() {
    let rows = header_over_numbers(["12.5", "13.0"]);
    assert_eq!(rows, [vec!["(1)".to_string(), "(2)".to_string()]]);
}

/// A stub-column label line ("Kind of Business", set vertically centred in
/// the header band, nothing over the value columns) between header lines
/// stays in the header, with every header line above it: a four-line header
/// over a ruled statistical table.
#[test]
fn stub_label_line_inside_a_header_band_is_a_header_row() {
    let centred = |t: &str, y: f64| vec![span(t, 0.5 * (COLS[0].0 + COLS[1].1) - 0.5 * GLYPH_EM * SIZE * t.len() as f64, y)];
    let y = |k: f64| DATA_Y + k * LINE_PITCH;
    let lines = vec![
        centred("Adjusted", y(5.0)),
        per_column(["2026", "2025"], y(4.0)),
        vec![span("Kind of Business", 40.0, y(3.0))],
        per_column(["Oct.", "Sep."], y(2.0)),
        per_column(["(a)", "(p)"], y(1.0)),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    let rows: Vec<(usize, Vec<String>)> = leader_header_rows(&lines, 5, &cols());
    let texts: Vec<Vec<&str>> = rows.iter().map(|(_, r)| r.iter().map(String::as_str).collect()).collect();
    assert_eq!(
        texts,
        [
            vec!["", "Adjusted", ""],
            vec!["", "2026", "2025"],
            vec!["Kind of Business", "", ""],
            vec!["", "Oct.", "Sep."],
            vec!["", "(a)", "(p)"],
        ]
    );
}

/// Guard: a label-only line with no header line above it (a caption or a
/// note over the table) is not a header row.
#[test]
fn stub_label_line_without_a_header_above_is_not_a_header_row() {
    let lines = vec![
        vec![span("Kind of Business", 40.0, DATA_Y + 2.0 * LINE_PITCH)],
        per_column(["Oct.", "Sep."], DATA_Y + LINE_PITCH),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    let rows = leader_header_rows(&lines, 2, &cols());
    assert_eq!(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1]);
}

/// The data row and the column-number row under `above` (top to bottom):
/// the line indices read as header rows.
fn header_indices(above: Vec<Vec<Span>>) -> Vec<usize> {
    let mut lines = above;
    let n = lines.len() as f64;
    for (k, l) in lines.iter_mut().enumerate() {
        for s in l.iter_mut() {
            s.y = DATA_Y + (n + 1.0 - k as f64) * LINE_PITCH;
        }
    }
    lines.push(per_column(["(a)", "(p)"], DATA_Y + LINE_PITCH));
    lines.push(vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)]);
    let first = lines.len() - 1;
    leader_header_rows(&lines, first, &cols()).into_iter().map(|(i, _)| i).collect()
}

/// Guard: without a stub-column label line in the band, at most three header
/// lines sit over the value columns; a fourth line above them is text over
/// the table, not header.
#[test]
fn a_fourth_header_line_without_a_stub_line_is_not_header() {
    let rows = header_indices(vec![per_column(["Total", "Other"], 0.0), per_column(["2026", "2025"], 0.0), per_column(["Oct.", "Sep."], 0.0)]);
    assert_eq!(rows, [1, 2, 3]);
}

/// Guard: two stub-column label lines in a row are not one header band; the
/// header ends below them.
#[test]
fn two_stub_label_lines_end_the_header() {
    let stub = |t: &str| vec![span(t, 40.0, 0.0)];
    let rows = header_indices(vec![per_column(["2026", "2025"], 0.0), stub("Kind of"), stub("Business"), per_column(["Oct.", "Sep."], 0.0)]);
    assert_eq!(rows, [3, 4]);
}

/// Guard: a label-only line directly above the body (a section label or the
/// first row's own label) is not a stub line, even under a header line.
#[test]
fn a_label_line_directly_above_the_body_is_not_a_stub_line() {
    let lines = vec![
        per_column(["Oct.", "Sep."], DATA_Y + 2.0 * LINE_PITCH),
        vec![span("Retail sales:", 40.0, DATA_Y + LINE_PITCH)],
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    assert!(leader_header_rows(&lines, 2, &cols()).is_empty());
}

/// Guard: a label-column line between header lines that carries a leader,
/// holds more words than a header cell, or runs into the value area is not a
/// stub line; the header ends below it.
#[test]
fn a_leader_long_or_wide_label_line_is_not_a_stub_line() {
    for (text, x) in [("Sales..........", 40.0), ("a b c d e f", 40.0), ("Kind of Business", 150.0)] {
        let rows = header_indices(vec![per_column(["2026", "2025"], 0.0), vec![span(text, x, 0.0)], per_column(["Oct.", "Sep."], 0.0)]);
        assert_eq!(rows, [2, 3], "{text:?} at {x}");
    }
}
