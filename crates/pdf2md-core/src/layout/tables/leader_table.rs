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
//!
//! The same model reads a *dense* statistical table that draws no leaders at
//! all (national-accounts releases): many right-aligned numeric columns set
//! closer together than a column gutter, so the generic scan fuses
//! neighbouring values into one cell and splits the table into fragments. A
//! run with too few leader rows is anchored on its rows carrying many values
//! instead; a line-number column and wrapped labels are read by
//! [`super::numbered_rows`].

use super::header_rows::line_font_size;
use super::leader_code_column::is_code;
use super::leader_dates::parse_rows;
use super::leader_header::{header_line, ruled_leader_header_band};
use super::leader_rows::{
    parse_leader_row,
    absorb_values, assign_values, is_mark_line, supported_columns, value_columns, values_left_of, LeaderRow, ValueColumn,
};
use super::leader_split_rows::rejoin_split_rows;
use super::numbered_rows::apply_line_numbers;
use super::rulers::{min_gutter_for, TableHit};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

#[path = "leader_marks.rs"]
mod leader_marks;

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
/// Without leaders, a row anchors a dense table when it carries at least this
/// many values (a prose line ending in a figure or two never does).
const MIN_DENSE_VALUES: usize = 6;
/// A dense table without leaders needs at least this many anchoring rows.
const MIN_DENSE_ROWS: usize = 3;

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

/// Whether `row` is a line of measured values without a label: the values of
/// a row whose label wraps over the lines around them (set vertically centred
/// in its cell). A line of bare years is a header line, never such a row.
fn is_value_line(row: &LeaderRow) -> bool {
    row.label.is_empty()
        && row.values.len() >= MIN_DENSE_VALUES
        && row.values.iter().any(|v| v.text.chars().any(|c| MEASURE_MARKS.contains(c)))
}

fn row_kind(row: &LeaderRow) -> Option<RowKind> {
    if is_value_line(row) {
        return Some(RowKind::Plain);
    }
    if row.label.is_empty() {
        return None;
    }
    // A row whose later value cells hold dotted placeholders reads like a
    // leaderless one: its few real values join the columns, never define them.
    if row.leader && row.fills == 0 {
        return (row.values.len() >= MIN_LEADER_VALUES).then_some(RowKind::Leader);
    }
    if !row.values.is_empty() {
        return Some(RowKind::Plain);
    }
    (row.words <= MAX_SECTION_WORDS).then_some(RowKind::Section)
}

/// Runs of consecutive candidate lines, each a list of line indices. A raised
/// footnote mark left on a line of its own between two rows, or a label line
/// joined into the row below it (left empty), does not break a run.
fn candidate_runs(lines: &[Vec<Span>], kinds: &[Option<RowKind>]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for i in 0..lines.len() {
        if kinds[i].is_none() || lines[i].is_empty() {
            continue;
        }
        let joins = runs.last().and_then(|r| r.last()).is_some_and(|&p| {
            let gap = lines[p][0].y - lines[i][0].y;
            let size = line_font_size(&lines[p]).max(line_font_size(&lines[i]));
            let between_marks = (p + 1..i).all(|m| lines[m].is_empty() || is_mark_line(&lines[m], size));
            between_marks && p < i && gap > 0.0 && gap <= MAX_ROW_GAP_EM * size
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
/// the value columns, unless it reads as a header line over them. In a dense
/// table a label-only line set wholly over the value columns is a panel
/// heading ("Contributions to percent change") between row groups, unless it
/// reads as a header line.
fn fits(row: &LeaderRow, kind: RowKind, line: &[Span], cols: &[ValueColumn], gutter: f64, dense: bool, codes: usize) -> Option<Vec<usize>> {
    let value_left = values_left(row, cols, codes)?;
    if kind == RowKind::Section && row.label_x0 < value_left - gutter && row.label_x1 >= value_left - gutter {
        return header_line(line, cols).is_none().then(Vec::new);
    }
    let over_values = row.label_x0 >= value_left - gutter && row.label_x1 <= cols.last()?.x1;
    if dense && kind == RowKind::Section && over_values {
        return header_line(line, cols).is_none().then(Vec::new);
    }
    let full_row = kind == RowKind::Leader || row.values.len() >= MIN_LEADER_VALUES;
    let clearance = if full_row { 0.0 } else { gutter };
    if row.label_x1 >= value_left - clearance {
        return None;
    }
    assign_values(row, cols)
}

/// Whether a row of `kind` anchors a dense table without leaders.
fn is_dense(row: Option<&LeaderRow>, kind: Option<RowKind>) -> bool {
    kind == Some(RowKind::Plain) && row.is_some_and(|r| r.values.len() >= MIN_DENSE_VALUES)
}

/// The rows of `run` that define its value columns, and how many a table
/// needs: its leader rows when it has enough, else its dense rows. Empty when
/// it has too few of either.
fn run_anchors(rows: &[Option<LeaderRow>], kinds: &[Option<RowKind>], run: &[usize]) -> Anchors {
    let leaders: Vec<usize> = run.iter().copied().filter(|&i| kinds[i] == Some(RowKind::Leader)).collect();
    if leaders.len() >= MIN_LEADER_ROWS {
        return Anchors { lines: leaders, min_rows: MIN_LEADER_ROWS, dense: false };
    }
    let dense: Vec<usize> = run.iter().copied().filter(|&i| is_dense(rows[i].as_ref(), kinds[i])).collect();
    if dense.len() >= MIN_DENSE_ROWS {
        return Anchors { lines: dense, min_rows: MIN_DENSE_ROWS, dense: true };
    }
    Anchors { lines: Vec::new(), min_rows: usize::MAX, dense: false }
}

/// The value columns read from `anchors`. `None` when there are too few
/// columns, or an anchor row puts two values in one column. Dense anchors
/// drop leading columns few of them fill, reading those values as label text.
fn run_columns(rows: &[Option<LeaderRow>], anchors: &Anchors) -> Option<Vec<ValueColumn>> {
    let anchor_rows: Vec<&LeaderRow> = anchors.lines.iter().filter_map(|&i| rows[i].as_ref()).collect();
    if anchor_rows.is_empty() {
        return None;
    }
    let cols = if anchors.dense { supported_columns(&anchor_rows) } else { value_columns(anchor_rows.iter().copied()) };
    let value_left = cols.first()?.x0;
    let consistent = anchor_rows
        .iter()
        .all(|r| assign_values(&absorb_values(r, values_left_of(r, value_left)), &cols).is_some());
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
    dense: bool,
    codes: usize,
) -> Vec<Vec<(usize, Vec<String>)>> {
    let mut segments: Vec<Vec<(usize, Vec<String>)>> = vec![Vec::new()];
    for &i in run {
        let placed = match (rows[i].as_ref(), kinds[i]) {
            (Some(row), Some(kind)) => fits(row, kind, &lines[i], cols, gutter, dense, codes).map(|p| (row, p)),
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
        leader_marks::place_marks(&mut cells, &lines[i], cols);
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

/// The anchor rows of a run, how many of them a table needs, and whether
/// they are dense leaderless rows.
struct Anchors {
    lines: Vec<usize>,
    min_rows: usize,
    dense: bool,
}

/// One table from a body segment, its header lines prepended. `None` when
/// the segment holds too few anchor rows.
fn segment_table(
    lines: &[Vec<Span>],
    rows: &[Option<LeaderRow>],
    kinds: &[Option<RowKind>],
    mut body: Vec<(usize, Vec<String>)>,
    cols: &[ValueColumn],
    anchors: &Anchors,
    floor: Option<usize>,
    rules: &[(f64, f64, f64)],
) -> Option<TableHit> {
    let is_section = |i: usize| kinds[i] == Some(RowKind::Section);
    while body.last().is_some_and(|(i, _)| is_section(*i)) {
        body.pop();
    }
    if body.iter().filter(|(i, _)| anchors.lines.contains(i)).count() < anchors.min_rows {
        return None;
    }
    let (mut header, top) = ruled_leader_header_band(lines, body[0].0, cols, rules);
    // The header never climbs into the segment rebuilt just above (`floor`):
    // a band label's header lookup would otherwise claim that table's last row.
    let below_floor = |i: usize| floor.map_or(true, |f| i > f);
    header.retain(|(i, _)| below_floor(*i));
    let top = top.filter(|&t| below_floor(t));
    if header.is_empty() && !reads_as_data(&body, cols) {
        return None;
    }
    if header.is_empty() {
        // Without a header above, a leading label-only line is a caption or
        // paragraph tail, not a section of this table.
        let lead = body.iter().take_while(|(i, _)| is_section(*i)).count();
        body.drain(..lead);
    }
    let start = header.first().map_or(body[0].0, |(i, _)| top.map_or(*i, |t| t.min(*i)));
    let end = body.last()?.0;
    let (header, body) = apply_line_numbers(lines, rows, header, body, cols.first()?.x0);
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
    LeaderRow { leader: false, ..absorb_values(row, row.values.len()) }
}

/// Re-read, against the run's columns, the leaderless lines with a "value"
/// starting left of the value area ("Real output (billion $2017)"), or whose
/// label already runs into it, as label-only section lines: a number inside
/// a label is not a data cell. A line whose label ends in such a number (a
/// footnote mark) before values that do lie in the value area keeps those
/// values, the number joining its label.
fn reclassify_label_lines(
    rows: &[Option<LeaderRow>],
    kinds: &[Option<RowKind>],
    run: &[usize],
    cols: &[ValueColumn],
    codes: usize,
) -> (Vec<Option<LeaderRow>>, Vec<Option<RowKind>>) {
    let (mut rows, mut kinds) = (rows.to_vec(), kinds.to_vec());
    for &i in run {
        let Some(row) = rows[i].as_ref() else { continue };
        let value_left = values_left(row, cols, codes).unwrap_or(f64::NEG_INFINITY);
        let k = values_left_of(row, value_left);
        let rest_in_area = row.values.get(k).is_some_and(|v| v.x0 >= value_left);
        if kinds[i] == Some(RowKind::Plain) && k > 0 && rest_in_area && row.label_x1 < value_left {
            rows[i] = Some(absorb_values(row, k));
            continue;
        }
        let in_label_area = row.label_x1 >= value_left || row.values.iter().any(|v| v.x0 < value_left);
        if kinds[i] == Some(RowKind::Plain) && in_label_area && row.words <= MAX_SECTION_WORDS {
            rows[i] = Some(as_label_line(row));
            kinds[i] = Some(RowKind::Section);
        }
    }
    (rows, kinds)
}

/// The tables rebuilt from one candidate run, and whether they are dense
/// tables without leaders. `rules` are the page's horizontal rules (group
/// labels in the header are placed by those drawn under them).
fn run_tables(
    lines: &[Vec<Span>],
    rows: &[Option<LeaderRow>],
    kinds: &[Option<RowKind>],
    run: &[usize],
    rules: &[(f64, f64, f64)],
    texts: bool,
) -> (Vec<TableHit>, bool) {
    let anchors = run_anchors(rows, kinds, run);
    let Some(cols) = run_columns(rows, &anchors) else { return (Vec::new(), false) };
    let codes = if texts { leading_codes(rows, run, &cols) } else { 0 };
    let (rows, kinds) = reclassify_label_lines(rows, kinds, run, &cols, codes);
    let gutter = min_gutter_for(line_font_size(&lines[run[0]]));
    let mut tables: Vec<TableHit> = Vec::new();
    for seg in body_segments(lines, &rows, &kinds, run, &cols, gutter, anchors.dense, codes) {
        let floor = tables.last().map(|t| t.end);
        tables.extend(segment_table(lines, &rows, &kinds, seg, &cols, &anchors, floor, rules));
    }
    (tables, anchors.dense)
}

/// Whether dense `tables` hold every data row of the generic hits they
/// overlap. A dense rebuild that would leave some of those rows outside any
/// table reads the region worse than the generic grid and is not used.
fn covers_hits(tables: &[TableHit], hits: &[TableHit], kinds: &[Option<RowKind>]) -> bool {
    let overlaps = |h: &TableHit| tables.iter().any(|t| t.start <= h.end && h.start <= t.end);
    let data = |i: usize| matches!(kinds[i], Some(RowKind::Plain) | Some(RowKind::Leader));
    hits.iter()
        .filter(|h| overlaps(h))
        .flat_map(|h| h.start..=h.end)
        .filter(|&i| data(i))
        .all(|i| tables.iter().any(|t| (t.start..=t.end).contains(&i)))
}

/// Whether dense `tables` would swallow two hits that sit side by side
/// (overlapping lines, disjoint x-ranges). A dense rebuild reads whole visual
/// lines; two tables drawn beside each other share those lines, and fusing
/// them glues each left row to the right row on its baseline.
fn joins_side_by_side(tables: &[TableHit], hits: &[TableHit]) -> bool {
    let lines_meet = |a: &TableHit, b: &TableHit| a.start <= b.end && b.start <= a.end;
    let beside = |a: &TableHit, b: &TableHit| lines_meet(a, b) && (a.bbox.x1 <= b.bbox.x0 || b.bbox.x1 <= a.bbox.x0);
    tables.iter().any(|t| {
        let under: Vec<&TableHit> = hits.iter().filter(|h| lines_meet(t, h)).collect();
        under.iter().enumerate().any(|(i, a)| under[i + 1..].iter().any(|b| beside(a, b)))
    })
}

/// Rebuild every dot-leader statistical table on the page and drop the
/// generic hits overlapping it. Pages without one are returned unchanged.
pub fn apply_leader_table_model(lines: &[Vec<Span>], hits: Vec<TableHit>) -> Vec<TableHit> {
    apply_leader_table_model_with_rules(lines, hits, &[])
}

/// [`apply_leader_table_model`], with the page's horizontal `rules` `(y, x0,
/// x1)`: a header group label set over a rule spans the columns under it.
pub fn apply_leader_table_model_with_rules(lines: &[Vec<Span>], hits: Vec<TableHit>, rules: &[(f64, f64, f64)]) -> Vec<TableHit> {
    let lines = &rejoin_split_rows(lines);
    let (rows, text_columns) = parse_rows(lines);
    if !text_columns {
        return rebuild(lines, &rows, hits, rules);
    }
    // Text columns read more rows, not always a better table: a table already
    // complete without them stays.
    let plain: Vec<Option<LeaderRow>> = lines.iter().map(|l| parse_leader_row(l)).collect();
    let before = rebuild(lines, &plain, hits.clone(), rules);
    let mut out = rebuilt_tables(lines, &rows, &hits, rules, true);
    out.retain(|t| !before.iter().any(|b| is_complete(b, t, &rows)));
    let kept: Vec<TableHit> = before.into_iter().filter(|b| out.iter().all(|t| b.end < t.start || b.start > t.end)).collect();
    out.extend(kept);
    out.sort_by_key(|h| h.start);
    out
}

/// Whether table `hit` holds every data row of `other` in at least as many
/// columns.
fn is_complete(hit: &TableHit, other: &TableHit, rows: &[Option<LeaderRow>]) -> bool {
    let columns = |t: &TableHit| t.rows.iter().map(Vec::len).max().unwrap_or(0);
    columns(hit) >= columns(other)
        && (other.start..=other.end)
            .filter(|&i| rows[i].as_ref().is_some_and(|r| !r.values.is_empty()))
            .all(|i| (hit.start..=hit.end).contains(&i))
}

/// `hits` with the dot-leader and dense tables read from `rows` in place of
/// the generic ones they overlap.
fn rebuild(lines: &[Vec<Span>], rows: &[Option<LeaderRow>], hits: Vec<TableHit>, rules: &[(f64, f64, f64)]) -> Vec<TableHit> {
    let tables = rebuilt_tables(lines, rows, &hits, rules, false);
    if tables.is_empty() {
        return hits;
    }
    let mut out: Vec<TableHit> = hits.into_iter().filter(|h| tables.iter().all(|t| disjoint(h, t))).collect();
    out.extend(tables);
    out.sort_by_key(|h| h.start);
    out
}

fn disjoint(a: &TableHit, b: &TableHit) -> bool {
    a.end < b.start || a.start > b.end
}

/// The dot-leader and dense tables read from `rows`; `texts`: the rows were
/// read with the page's text columns.
fn rebuilt_tables(
    lines: &[Vec<Span>],
    rows: &[Option<LeaderRow>],
    hits: &[TableHit],
    rules: &[(f64, f64, f64)],
    texts: bool,
) -> Vec<TableHit> {
    let kinds: Vec<Option<RowKind>> = rows.iter().map(|r| r.as_ref().and_then(row_kind)).collect();
    let dense_rows = rows.iter().zip(&kinds).filter(|(r, k)| is_dense(r.as_ref(), **k)).count();
    if !kinds.contains(&Some(RowKind::Leader)) && dense_rows < MIN_DENSE_ROWS {
        return Vec::new();
    }
    // Header lines are looked up above each body; one reaching into the table
    // rebuilt just above it would claim that table's rows twice.
    let mut tables: Vec<TableHit> = Vec::new();
    for run in candidate_runs(lines, &kinds) {
        let (rebuilt, dense) = run_tables(lines, rows, &kinds, &run, rules, texts);
        if dense && (!covers_hits(&rebuilt, hits, &kinds) || joins_side_by_side(&rebuilt, hits)) {
            continue;
        }
        for t in rebuilt {
            if tables.iter().all(|k| disjoint(k, &t)) {
                tables.push(t);
            }
        }
    }
    tables
}

/// Number of leading columns of `cols` that hold codes in `rows`.
fn leading_codes(rows: &[Option<LeaderRow>], run: &[usize], cols: &[ValueColumn]) -> usize {
    let values = || run.iter().filter_map(|&i| rows[i].as_ref()).flat_map(|r| r.values.iter());
    cols.iter().take_while(|c| values().any(|v| is_code(&v.text) && v.x0 < c.x1 && v.x1 > c.x0)).count()
}

/// Left edge of the values of `row`: that of the first column, or of the first
/// one after the `codes` leading code columns when the row leaves those empty
/// (a long label may run on over them).
fn values_left(row: &LeaderRow, cols: &[ValueColumn], codes: usize) -> Option<f64> {
    let past_codes = |c: &&ValueColumn| codes > 0 && row.values.first().is_some_and(|v| v.x0 > cols[codes - 1].x1 && v.x1 > c.x0);
    cols.get(codes).filter(past_codes).or(cols.first()).map(|c| c.x0)
}

#[cfg(test)]
#[path = "leader_table_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "leader_codes_tests.rs"]
mod codes_tests;
