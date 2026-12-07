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
