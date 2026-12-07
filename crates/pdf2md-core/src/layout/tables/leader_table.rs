// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Dot-leader statistical tables (government / financial outlook reports).
//!
//! The generic ruler scan cannot read these: the leader ends a word space
//! before the first value, so label, dots and first value form one cell and
//! every later value shifts a column; right-aligned values whose starts
//! happen to coincide add a second, empty ruler inside a column; and the
//! short-code header rows ("Q1", "2025") match no ruler and are left above the
//! table as loose lines.
//!
//! This pass rebuilds such a region as one table from its own model (see
//! [`super::leader_rows`] and [`super::leader_header`]): rows separated by dot
//! leaders define the value columns, rows without a leader join when their
//! values fall in those columns, bold section labels between rows are kept as
//! label-only rows, and the header lines above become the table's first rows.
//! It replaces any generic hit overlapping that region; every other table on
//! the page is untouched.
//!
//! A table of contents is never rebuilt: its leader is followed by a single
//! page number, while a statistical row carries at least two values.

use super::header_rows::line_font_size;
use super::leader_header::{header_line, leader_header_rows};
use super::leader_rows::{assign_values, parse_leader_row, value_columns, LeaderRow, ValueColumn};
use super::rulers::{min_gutter_for, TableHit};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

/// A leader row carries at least this many values (a TOC entry carries one).
const MIN_LEADER_VALUES: usize = 2;
/// A region needs at least this many leader rows.
const MIN_LEADER_ROWS: usize = 2;
/// Consecutive rows sit at most this many em apart (a blank line between row
/// groups included).
const MAX_ROW_GAP_EM: f64 = 3.5;
/// A table without header rows needs at least this many value columns, or
/// measured values, to be read as data: a table of contents may carry two
/// plain page numbers (a page range) after each leader.
const MIN_HEADERLESS_COLUMNS: usize = 3;
/// Characters that mark a value as a measurement, never a page number:
/// decimal point, thousands separator, percent, currency.
const MEASURE_MARKS: &str = ".,%$\u{20ac}\u{a3}";
/// A label-only section row holds at most this many words.
const MAX_SECTION_WORDS: usize = 12;

/// How a line takes part in a statistical-table region.
#[derive(Clone, Copy, PartialEq)]
enum RowKind {
    /// Label, dot leader, values.
    Leader,
    /// Label and values without a leader.
    Plain,
    /// A short label-only line (a section label between row groups).
    Section,
}

fn row_kind(row: &LeaderRow) -> Option<RowKind> {
    if row.label.is_empty() {
        return None;
    }
    if row.leader {
        return (row.values.len() >= MIN_LEADER_VALUES).then_some(RowKind::Leader);
    }
    if !row.values.is_empty() {
        return Some(RowKind::Plain);
    }
    (row.words <= MAX_SECTION_WORDS).then_some(RowKind::Section)
}

/// Runs of consecutive candidate lines, each a list of line indices.
fn candidate_runs(lines: &[Vec<Span>], kinds: &[Option<RowKind>]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for i in 0..lines.len() {
        if kinds[i].is_none() || lines[i].is_empty() {
            continue;
        }
        let joins = runs.last().and_then(|r| r.last()).is_some_and(|&p| {
            let gap = lines[p][0].y - lines[i][0].y;
            let size = line_font_size(&lines[p]).max(line_font_size(&lines[i]));
            p + 1 == i && gap > 0.0 && gap <= MAX_ROW_GAP_EM * size
        });
        if joins {
            runs.last_mut().expect("checked above").push(i);
        } else {
            runs.push(vec![i]);
        }
    }
    runs
}

/// Whether a row of `kind` on `line` fits the region's columns: its values
/// each in a column of their own, its label wholly left of the value area. A
/// leaderless row with a single value must clear the value area by a column
/// gutter (a prose line ending in a number); one carrying a value in several
/// columns is a data row however close its long label runs to the values.
/// A label-only section line that starts in the label column may run on over
/// the value columns, unless it reads as a header line over them.
fn fits(row: &LeaderRow, kind: RowKind, line: &[Span], cols: &[ValueColumn], gutter: f64) -> Option<Vec<usize>> {
    let value_left = cols.first()?.x0;
    if kind == RowKind::Section && row.label_x0 < value_left - gutter && row.label_x1 >= value_left - gutter {
        return header_line(line, cols).is_none().then(Vec::new);
    }
    let full_row = kind == RowKind::Leader || row.values.len() >= MIN_LEADER_VALUES;
    let clearance = if full_row { 0.0 } else { gutter };
    if row.label_x1 >= value_left - clearance {
        return None;
    }
    assign_values(row, cols)
}

/// The run's value columns, read from its leader rows. `None` when the run
/// has too few leader rows or columns, or a leader row puts two values in one
/// column.
fn run_columns(rows: &[Option<LeaderRow>], kinds: &[Option<RowKind>], run: &[usize]) -> Option<Vec<ValueColumn>> {
    let leader_rows: Vec<&LeaderRow> = run
        .iter()
        .filter(|&&i| kinds[i] == Some(RowKind::Leader))
        .filter_map(|&i| rows[i].as_ref())
        .collect();
    if leader_rows.len() < MIN_LEADER_ROWS {
        return None;
    }
    let cols = value_columns(leader_rows.iter().copied());
    let consistent = leader_rows.iter().all(|r| assign_values(r, &cols).is_some());
    (cols.len() >= MIN_LEADER_VALUES && consistent).then_some(cols)
}

/// Body segments of `run`: maximal stretches of lines that fit the columns,
/// each line with its cells (label column first).
fn body_segments(
    lines: &[Vec<Span>],
    rows: &[Option<LeaderRow>],
    kinds: &[Option<RowKind>],
    run: &[usize],
    cols: &[ValueColumn],
    gutter: f64,
) -> Vec<Vec<(usize, Vec<String>)>> {
    let mut segments: Vec<Vec<(usize, Vec<String>)>> = vec![Vec::new()];
    for &i in run {
        let placed = match (rows[i].as_ref(), kinds[i]) {
            (Some(row), Some(kind)) => fits(row, kind, &lines[i], cols, gutter).map(|p| (row, p)),
            _ => None,
        };
        let Some((row, placed)) = placed else {
            segments.push(Vec::new());
            continue;
        };
        let mut cells = vec![String::new(); cols.len() + 1];
        cells[0] = row.label.clone();
        for (v, c) in row.values.iter().zip(placed) {
            cells[c + 1] = v.text.clone();
        }
        segments.last_mut().expect("never empty").push((i, cells));
    }
    segments
}

/// Whether a headerless body reads as a data table: enough value columns, or
/// at least one value carrying a measurement mark.
fn reads_as_data(body: &[(usize, Vec<String>)], cols: &[ValueColumn]) -> bool {
    cols.len() >= MIN_HEADERLESS_COLUMNS
        || body
            .iter()
            .flat_map(|(_, cells)| cells.iter().skip(1))
            .any(|v| v.chars().any(|c| MEASURE_MARKS.contains(c)) && v.chars().any(|c| c.is_ascii_digit()))
}

/// One table from a body segment, its header lines prepended. `None` when
/// the segment holds too few leader rows.
fn segment_table(
    lines: &[Vec<Span>],
    kinds: &[Option<RowKind>],
    mut body: Vec<(usize, Vec<String>)>,
    cols: &[ValueColumn],
) -> Option<TableHit> {
    let is_section = |i: usize| kinds[i] == Some(RowKind::Section);
    while body.last().is_some_and(|(i, _)| is_section(*i)) {
        body.pop();
    }
    if body.iter().filter(|(i, _)| kinds[*i] == Some(RowKind::Leader)).count() < MIN_LEADER_ROWS {
        return None;
    }
    let header = leader_header_rows(lines, body[0].0, cols);
    if header.is_empty() && !reads_as_data(&body, cols) {
        return None;
    }
    if header.is_empty() {
        // Without a header above, a leading label-only line is a caption or
        // paragraph tail, not a section of this table.
        let lead = body.iter().take_while(|(i, _)| is_section(*i)).count();
        body.drain(..lead);
    }
    let start = header.first().map_or(body[0].0, |(i, _)| *i);
    let end = body.last()?.0;
    let mut bbox = BoundingBox::new(f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for sp in lines[start..=end].iter().flatten() {
        bbox.x0 = bbox.x0.min(sp.x);
        bbox.x1 = bbox.x1.max(sp.x + sp.advance);
        bbox.y0 = bbox.y0.min(sp.y);
        bbox.y1 = bbox.y1.max(sp.y);
    }
    let rows = header.into_iter().chain(body).map(|(_, r)| r).collect();
    Some(TableHit { start, end, rows, bbox })
}

/// `row` read as a label-only line: its number-like tokens are label text.
fn as_label_line(row: &LeaderRow) -> LeaderRow {
    let mut label = row.label.clone();
    for v in &row.values {
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(v.text.trim());
    }
    let label_x0 = row.values.iter().map(|v| v.x0).fold(row.label_x0, f64::min);
    let label_x1 = row.values.iter().map(|v| v.x1).fold(row.label_x1, f64::max);
    LeaderRow { label, label_x0, label_x1, leader: false, values: Vec::new(), words: row.words }
}

/// Re-read, against the run's columns, the leaderless lines with a "value"
/// starting left of the value area ("Real output (billion $2017)"), or whose
/// label already runs into it, as label-only section lines: a number inside
/// a label is not a data cell.
fn reclassify_label_lines(
    rows: &[Option<LeaderRow>],
    kinds: &[Option<RowKind>],
    run: &[usize],
    cols: &[ValueColumn],
) -> (Vec<Option<LeaderRow>>, Vec<Option<RowKind>>) {
    let (mut rows, mut kinds) = (rows.to_vec(), kinds.to_vec());
    let value_left = cols.first().map_or(f64::NEG_INFINITY, |c| c.x0);
    for &i in run {
        let Some(row) = rows[i].as_ref() else { continue };
        let in_label_area = row.label_x1 >= value_left || row.values.iter().any(|v| v.x0 < value_left);
        if kinds[i] == Some(RowKind::Plain) && in_label_area && row.words <= MAX_SECTION_WORDS {
            rows[i] = Some(as_label_line(row));
            kinds[i] = Some(RowKind::Section);
        }
    }
    (rows, kinds)
}

/// The tables rebuilt from one candidate run.
fn run_tables(lines: &[Vec<Span>], rows: &[Option<LeaderRow>], kinds: &[Option<RowKind>], run: &[usize]) -> Vec<TableHit> {
    let Some(cols) = run_columns(rows, kinds, run) else { return Vec::new() };
    let (rows, kinds) = reclassify_label_lines(rows, kinds, run, &cols);
    let gutter = min_gutter_for(line_font_size(&lines[run[0]]));
    body_segments(lines, &rows, &kinds, run, &cols, gutter)
        .into_iter()
        .filter_map(|seg| segment_table(lines, &kinds, seg, &cols))
        .collect()
}

/// Rebuild every dot-leader statistical table on the page and drop the
/// generic hits overlapping it. Pages without one are returned unchanged.
pub fn apply_leader_table_model(lines: &[Vec<Span>], hits: Vec<TableHit>) -> Vec<TableHit> {
    let rows: Vec<Option<LeaderRow>> = lines.iter().map(|l| parse_leader_row(l)).collect();
    let kinds: Vec<Option<RowKind>> = rows.iter().map(|r| r.as_ref().and_then(row_kind)).collect();
    if !kinds.contains(&Some(RowKind::Leader)) {
        return hits;
    }
    let disjoint = |a: &TableHit, b: &TableHit| a.end < b.start || a.start > b.end;
    // Header lines are looked up above each body; one reaching into the table
    // rebuilt just above it would claim that table's rows twice.
    let mut tables: Vec<TableHit> = Vec::new();
    for t in candidate_runs(lines, &kinds).iter().flat_map(|run| run_tables(lines, &rows, &kinds, run)) {
        if tables.iter().all(|k| disjoint(k, &t)) {
            tables.push(t);
        }
    }
    if tables.is_empty() {
        return hits;
    }
    let mut out: Vec<TableHit> = hits.into_iter().filter(|h| tables.iter().all(|t| disjoint(h, t))).collect();
    out.extend(tables);
    out.sort_by_key(|h| h.start);
    out
}
