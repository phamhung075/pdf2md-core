// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Fully ruled grids: a frame whose every row is closed by a drawn horizontal
//! rule states its rows as exactly as its columns. Such a grid is read cell by
//! cell: the lines between two row rules are one row (a value cell holding a
//! range over a bracketed median stays one cell, the row label beside it
//! stays in that row), and the first ruled row is the header band.
//!
//! A row rule is drawn in pieces broken at every column joint, may start at an
//! indented inner box inside the stub column, and may be doubled between row
//! groups; none of that changes which lines it separates.

use super::model::finish_frame_table;
use super::rows::{build_row, populated};
use super::{line_size, Frame};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{line_words, TableHit};

/// Two horizontal rule pieces at the same height within this many points are
/// one rule.
const ROW_RULE_Y_TOL_PT: f64 = 0.6;
/// Collinear pieces separated by at most this gap (a column joint where the
/// producer broke the stroke) are one rule.
const ROW_RULE_JOIN_GAP_PT: f64 = 2.0;
/// Slack (pt) when deciding that a rule reaches a column boundary.
const ROW_RULE_X_TOL_PT: f64 = 2.0;
/// A grid is fully ruled when its rules close at least this many rows that
/// populate two columns or more.
const MIN_RULED_TABULAR_ROWS: usize = 3;

/// Merge the horizontal rule pieces (`(y, x0, x1)`) drawn at one height with a
/// joint gap of at most [`ROW_RULE_JOIN_GAP_PT`] into whole rules.
fn merge_pieces(horizontal_rules: &[(f64, f64, f64)]) -> Vec<(f64, f64, f64)> {
    let mut sorted: Vec<(f64, f64, f64)> = horizontal_rules
        .iter()
        .filter(|&&(y, x0, x1)| y.is_finite() && x0.is_finite() && x1.is_finite())
        .map(|&(y, x0, x1)| (y, x0.min(x1), x0.max(x1)))
        .collect();
    sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, f64, f64)> = Vec::new();
    for (y, x0, x1) in sorted {
        match out
            .iter_mut()
            .find(|r| (r.0 - y).abs() <= ROW_RULE_Y_TOL_PT && x0 <= r.2 + ROW_RULE_JOIN_GAP_PT)
        {
            Some(r) => r.2 = r.2.max(x1),
            None => out.push((y, x0, x1)),
        }
    }
    out
}

/// Heights of the drawn rules that close a row of `frame`: a rule (merged from
/// its pieces) running from inside the first column to the frame's right
/// rule, across every interior column rule. It may start indented in the stub
/// column (an inner box), but a rule under the value columns only — a group
/// header's underline — separates no row.
pub(super) fn grid_row_rules(frame: &Frame, horizontal_rules: &[(f64, f64, f64)]) -> Vec<f64> {
    let b = &frame.boundaries;
    let n = frame.ncols();
    merge_pieces(horizontal_rules)
        .into_iter()
        .filter(|&(_, x0, x1)| x0 < b[1] - ROW_RULE_X_TOL_PT && x1 >= b[n] - ROW_RULE_X_TOL_PT)
        .map(|(y, _, _)| y)
        .collect()
}

/// Baselines `(upper, lower)` are separated by one of `row_rules`.
fn rule_between(row_rules: &[f64], upper: f64, lower: f64) -> bool {
    row_rules.iter().any(|&y| y < upper && y > lower)
}

/// The frame's in-band lines with in-frame words, top to bottom, grouped into
/// ruled rows: `(line index, cells)` per line.
fn ruled_rows(
    lines: &[Vec<Span>],
    frame: &Frame,
    row_rules: &[f64],
) -> Vec<Vec<(usize, Vec<String>)>> {
    let mut rows: Vec<Vec<(usize, Vec<String>)>> = Vec::new();
    let mut prev_y: Option<f64> = None;
    for (i, line) in lines.iter().enumerate() {
        let Some(first) = line.first() else { continue };
        if !(frame.lo..=frame.hi).contains(&first.y) {
            continue;
        }
        let cells = build_row(&line_words(line), line_size(line), &frame.boundaries);
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let opens = prev_y.is_none_or(|p| rule_between(row_rules, p, first.y));
        match rows.last_mut() {
            Some(row) if !opens => row.push((i, cells)),
            _ => rows.push(vec![(i, cells)]),
        }
        prev_y = Some(first.y);
    }
    rows
}

/// Join one ruled row's lines per column, top to bottom, with the deferred
/// in-cell break.
fn join_ruled_row(row: &[(usize, Vec<String>)]) -> Vec<String> {
    let ncols = row.first().map_or(0, |(_, c)| c.len());
    let mut out = vec![String::new(); ncols];
    for (_, cells) in row {
        for (c, cell) in cells.iter().enumerate().filter(|(_, c)| !c.trim().is_empty()) {
            if !out[c].is_empty() {
                out[c].push(crate::models::CELL_LINE_BREAK_PENDING);
            }
            out[c].push_str(cell);
        }
    }
    out
}

/// A line that is a whole table row on its own: a row label beside a value.
fn is_labelled_row_line(cells: &[String]) -> bool {
    cells.first().is_some_and(|c| !c.trim().is_empty()) && populated(cells) >= 2
}

/// Is `frame` a fully ruled grid: do its row rules close at least
/// [`MIN_RULED_TABULAR_ROWS`] rows that populate two columns or more, each
/// one row of the table? A ruled band holding two lines that each carry a row
/// label beside values is a section of several rows under one rule, not a
/// cell wrapped over several lines, so the frame is not read as ruled rows.
pub(super) fn is_ruled_grid(lines: &[Vec<Span>], frame: &Frame, row_rules: &[f64]) -> bool {
    if row_rules.is_empty() {
        return false;
    }
    let rows = ruled_rows(lines, frame, row_rules);
    let one_row_each = rows
        .iter()
        .all(|row| row.iter().filter(|(_, cells)| is_labelled_row_line(cells)).count() <= 1);
    let tabular = rows.iter().filter(|row| populated(&join_ruled_row(row)) >= 2).count();
    one_row_each && tabular >= MIN_RULED_TABULAR_ROWS
}

/// Build the table of a fully ruled grid: one row per ruled row, its lines
/// joined per column. The first ruled row is the header band, as in every
/// frame table.
pub(super) fn build_ruled_grid_table(lines: &[Vec<Span>], frame: &Frame, row_rules: &[f64]) -> Option<TableHit> {
    let rows = ruled_rows(lines, frame, row_rules);
    let start = rows.first()?.first()?.0;
    let end = rows.last()?.last()?.0;
    let consumed: Vec<usize> = rows.iter().flatten().map(|(i, _)| *i).collect();
    let table: Vec<Vec<String>> = rows.iter().map(|row| join_ruled_row(row)).collect();
    finish_frame_table(lines, frame, table, start, end, &consumed)
}
