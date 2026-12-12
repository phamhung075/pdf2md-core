//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Not-applicable marks in statistical tables: a value cell holding only a
//! short dotted mark (`...`, `..`, `…`, `. . .`) — "not applicable", as a
//! central bank's maturity-distribution table sets it — keeps the mark; an
//! empty cell means "no entry", so the two must not merge. A dot leader after
//! a label, ending before the value columns or crossing an empty one, stays a
//! leader and never becomes a cell. All content is synthetic placeholder text.

use super::*;
use super::regression_tests_grid::gfm_tables;
use super::regression_tests_leader_grid::{stat_pages_pdf, text_width};

/// Left page margin.
const LEFT: f64 = 36.0;
/// Baseline of the title line.
const TITLE_Y: f64 = 740.0;
/// Width of the label column, in em.
const LABEL_COL_EM: f64 = 20.0;
/// Width of one value column, in em.
const VALUE_COL_EM: f64 = 6.0;
/// Right padding inside a value column, in em.
const VALUE_PAD_EM: f64 = 0.5;
/// Row pitch, in em.
const ROW_PITCH_EM: f64 = 1.4;
/// Helvetica full stop advance per 1000 em.
const POINT_W: f64 = 278.0;
/// Helvetica ellipsis advance per 1000 em.
const ELLIPSIS_W: f64 = 1000.0;
/// WinAnsi code of the ellipsis glyph, as a PDF string escape.
const ELLIPSIS_ESCAPE: &str = "\\205";
/// Gap between a label and the leader dots after it, in em.
const LEADER_START_EM: f64 = 0.5;
/// Gap between a leader's last dot and the value column, in em.
const LEADER_END_EM: f64 = 0.6;
/// Gap between two groups of a leader drawn in three-dot pieces, in em: wider
/// than a word space, narrower than a column gutter.
const PIECE_GAP_EM: f64 = 0.5;
/// Value columns of the table.
const COLS: usize = 7;

/// How a row's label runs out before its values.
#[derive(Clone, Copy, PartialEq)]
enum Lead {
    /// No leader (a ruled table's stub).
    None,
    /// A full dot leader ending just before the value columns.
    Full,
    /// Three dots set apart from a short label, ending before the value
    /// columns (a short leader).
    Short,
    /// A leader in three-dot pieces running across the empty first value
    /// column up to the second one.
    Pieces,
    /// Three dots at the left edge of the first value column, set off from
    /// the label, in a row whose first cell holds a value.
    Stray,
}

/// One body row: label, leader style, cells (`""` = nothing drawn).
struct Row {
    label: &'static str,
    lead: Lead,
    cells: Vec<String>,
}

fn row(label: &'static str, lead: Lead, cells: &[&str]) -> Row {
    assert_eq!(cells.len(), COLS);
    Row { label, lead, cells: cells.iter().map(|c| c.to_string()).collect() }
}

fn text_op(size: f64, x: f64, y: f64, raw: &str) -> String {
    format!("BT /F1 {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({raw}) Tj ET\n")
}

/// Right edge of the text in value column `c`.
fn col_right(size: f64, c: usize) -> f64 {
    LEFT + size * (LABEL_COL_EM + VALUE_COL_EM * (c + 1) as f64 - VALUE_PAD_EM)
}

/// The cell text as drawn: raw string content and advance width.
fn drawn(cell: &str, size: f64) -> (String, f64) {
    if cell == "\u{2026}" {
        (ELLIPSIS_ESCAPE.to_string(), ELLIPSIS_W * size / 1000.0)
    } else {
        (cell.to_string(), text_width(cell, size))
    }
}

/// Leftmost start of any value drawn in column `c`.
fn col_left(rows: &[Row], size: f64, c: usize) -> f64 {
    rows.iter().map(|r| col_right(size, c) - drawn(&r.cells[c], size).1).fold(f64::INFINITY, f64::min)
}

/// `n` dots ending at `end`.
fn dots(size: f64, end: f64, y: f64, n: usize) -> String {
    let dot = POINT_W * size / 1000.0;
    text_op(size, end - n as f64 * dot, y, &".".repeat(n))
}

fn page(rows: &[Row], size: f64) -> String {
    let pitch = ROW_PITCH_EM * size;
    let mut out = text_op(size * 1.2, LEFT, TITLE_Y, "Table 2. Synthetic maturity distribution of sample holdings");
    let mut y = TITLE_Y - 2.0 * pitch;
    let value_left = col_left(rows, size, 0);
    let dot = POINT_W * size / 1000.0;
    for r in rows {
        out.push_str(&text_op(size, LEFT, y, r.label));
        let label_end = LEFT + text_width(r.label, size);
        match r.lead {
            Lead::None => {}
            Lead::Full => {
                let start = label_end + LEADER_START_EM * size;
                let end = value_left - LEADER_END_EM * size;
                out.push_str(&dots(size, end, y, ((end - start) / dot).floor() as usize));
            }
            Lead::Short => out.push_str(&dots(size, value_left - LEADER_END_EM * size, y, 3)),
            Lead::Stray => out.push_str(&dots(size, value_left + 3.0 * dot, y, 3)),
            Lead::Pieces => {
                let piece = 3.0 * dot + PIECE_GAP_EM * size;
                let end = col_left(rows, size, 1) - LEADER_END_EM * size;
                let mut x = label_end + LEADER_START_EM * size;
                while x + piece <= end {
                    out.push_str(&dots(size, x + 3.0 * dot, y, 3));
                    x += piece;
                }
            }
        }
        for (c, cell) in r.cells.iter().enumerate() {
            if cell.is_empty() {
                continue;
            }
            let (raw, w) = drawn(cell, size);
            out.push_str(&text_op(size, col_right(size, c) - w, y, &raw));
        }
        y -= pitch;
    }
    y -= pitch;
    out.push_str(&text_op(size, LEFT, y, "Note: Components may not sum to totals because of rounding."));
    out
}

fn convert(rows: &[Row], size: f64) -> String {
    convert_pdf_bytes_to_markdown(&stat_pages_pdf(&[page(rows, size)]), &ConversionOptions::default())
        .expect("synthetic maturity table must convert")
        .markdown
}

/// Every body row comes out as one table row: its label, then its cells as
/// drawn, each in its own column.
fn assert_rows(rows: &[Row], md: &str) {
    let tables = gfm_tables(md);
    assert_eq!(tables.len(), 1, "expected one table:\n{md}");
    for r in rows {
        let got = tables[0].iter().find(|t| t.first().is_some_and(|c| c == r.label));
        let got = got.unwrap_or_else(|| panic!("row {:?} missing:\n{md}", r.label));
        let mut want = vec![r.label.to_string()];
        want.extend(r.cells.iter().cloned());
        assert_eq!(*got, want, "row {:?}:\n{md}", r.label);
    }
}

/// The maturity-distribution shape: dense rows of seven values without
/// leaders, the not-applicable mark after values and at a row's end.
fn maturity_rows(mark: &str, lead: Lead) -> Vec<Row> {
    let m = mark;
    vec![
        row("Loans", lead, &["3,773", "5,098", "0", "0", "0", m, "8,871"]),
        row("Holdings", lead, &["117,857", "456,408", "501,527", "1,426,891", "465,865", "1,633,737", "4,602,286"]),
        row("Weekly changes", lead, &["5,010", "3,267", "3,539", "65", "12", "56", "5,416"]),
        row("Agency debt holdings", lead, &["0", "0", "0", "2,134", "213", "0", "2,347"]),
        row("Repurchase agreements", lead, &["12", "0", m, m, m, m, "12"]),
        row("Liquidity swaps", lead, &["121", "0", "0", "0", "0", "0", "121"]),
        row("Reverse repurchase agreements", lead, &["329,877", "0", m, m, m, m, "329,877"]),
        row("Term deposits", lead, &["0", "0", "0", m, m, m, "0"]),
    ]
}

/// A dense table without leaders keeps every not-applicable mark in its cell,
/// whichever way the mark is set.
#[test]
fn not_applicable_marks_keep_their_cells_in_a_dense_table() {
    for mark in ["...", "..", "\u{2026}", ". . ."] {
        for size in [6.5, 8.0] {
            let rows = maturity_rows(mark, Lead::None);
            assert_rows(&rows, &convert(&rows, size));
        }
    }
}

/// In a dot-leader table the mark keeps its cell too, the first value cell
/// included; the leader itself never becomes a cell.
#[test]
fn not_applicable_marks_keep_their_cells_after_a_dot_leader() {
    for size in [6.5, 8.0] {
        let mut rows = maturity_rows("...", Lead::Full);
        rows.push(row("Other deposits", Lead::Full, &["...", "4", "5", "6", "7", "8", "9"]));
        assert_rows(&rows, &convert(&rows, size));
    }
}

/// Three dots set apart from a short label but ending before the value
/// columns are a short leader: the row's empty first cell stays empty.
#[test]
fn a_short_leader_before_the_values_is_not_a_mark() {
    for size in [6.5, 8.0] {
        let mut rows = maturity_rows("...", Lead::None);
        rows.push(row("Fuel", Lead::Short, &["", "4", "5", "6", "7", "8", "9"]));
        assert_rows(&rows, &convert(&rows, size));
    }
}

/// A leader drawn in three-dot pieces that runs across an empty first value
/// column: its pieces lie over that column, but they follow each other a
/// dot pitch apart, never set off like a cell, so the cell stays empty.
#[test]
fn leader_pieces_across_an_empty_column_are_not_marks() {
    for size in [6.5, 8.0] {
        let mut rows = maturity_rows("...", Lead::None);
        rows.push(row("Fuel", Lead::Pieces, &["", "4", "5", "6", "7", "8", "9"]));
        assert_rows(&rows, &convert(&rows, size));
    }
}

/// Dots over a value column whose cell holds a value never replace it.
#[test]
fn a_mark_never_replaces_a_value() {
    for size in [6.5, 8.0] {
        let mut rows = maturity_rows("...", Lead::None);
        rows.push(row("Fuel", Lead::Stray, &["3", "4", "5", "6", "7", "8", "9"]));
        assert_rows(&rows, &convert(&rows, size));
    }
}
