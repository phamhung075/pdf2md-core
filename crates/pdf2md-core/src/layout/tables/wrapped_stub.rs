// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Tables whose row labels wrap in a narrow stub column with the row's
//! figures on the label's *first* line.
//!
//! Projection tables in reports set a stub column too narrow for its labels:
//! "World GDP / (UK- / weighted) (c)" runs over three lines while the row's
//! figures sit beside the first one, and the next row starts a wider gap
//! below. With no rules to state the rows, the generic grid scan keeps every
//! label line as a row of its own and breaks the table wherever two label
//! lines follow each other; the header band above (short heads, some of them
//! on two lines, set apart from the body by a filled band rather than a rule)
//! shares no ruler with the figures and is left as loose lines.
//!
//! This pass rebuilds such a region: a run of lines that each carry a label
//! and value cells (figures, no-data marks) in one set of value columns, the
//! label-only lines between them joined to the row above when they sit a
//! wrapped line's pitch under it and clearly closer to it than to the next
//! row, and the header lines right above whose cells each fall in one column.
//! A label start left a fraction of an em under its row line by a raised
//! mark that lifted the rest of the label (`1` under `er décile`) is set back
//! in front of it (`1er décile`).
//! The header stops at a larger title, at a full-width rule (a unit note over
//! the top rule is not a head), at a caption starting at the labels' edge, at
//! a group label over several columns, a head whose raised note mark no
//! pass sets, a head line that reads as a row, or past the line cap (then no
//! header is used: it is only part of one); repeated heads are no header.
//!
//! The pass leaves a region to the other passes when it cannot read all of
//! it: a label-only line set closer to the row below (a bottom-aligned
//! layout), a labelled row with a text cell under the values, cells wrapped
//! under a row's figures, a labelled row right above with no header between
//! (an outdented total), or a table fragment reaching outside.
//! A region the passes above already hold whole, with nothing to join, is
//! kept as they read it.

use super::column_numbers::region_bbox;
use super::footnote_marks::unset_marks_x;
use super::header_rows::line_font_size;
use super::rulers::TableHit;
use super::wrapped_stub_cells::{join_label, line_cells, value_line, Cell, Grid};
use crate::layout::glyph_stream::Span;

/// A body line carries at least this many figure cells beside its label.
const MIN_VALUE_COLS: usize = 3;
/// A body line sits at most this many em under the line above it.
const MAX_ROW_GAP_EM: f64 = 3.5;
/// A label starts at most this many em left of the first row's label.
const STUB_ALIGN_EM: f64 = 0.5;
/// A wrapped label's lines are at most this many em apart.
const WRAP_GAP_EM: f64 = 1.8;
/// A wrapped label line sits closer to the row above than this fraction of
/// its gap to the next row.
const WRAP_PITCH_FRAC: f64 = 0.8;
/// A header line sits at most this many em above the line below it.
const MAX_HEADER_GAP_EM: f64 = 4.0;
/// At most this many header lines.
const MAX_HEADER_LINES: usize = 4;
/// A header line is set at most this much larger than the body (a larger
/// line above is the table's title).
const MAX_HEAD_SIZE_RATIO: f64 = 1.15;
/// A rule drawn across at least this fraction of the table's width ...
const TOP_RULE_COVER: f64 = 0.8;
/// ... more than this many em under a line's baseline ...
const RULE_CLEAR_EM: f64 = 0.25;
/// ... and above the cap height of the line below separates the two.
const CAP_HEIGHT_EM: f64 = 0.5;
/// Rule pieces this close in `y` are one rule.
const RULE_Y_TOL_PT: f64 = 0.5;
/// One header line has heads over at least this fraction of the columns.
const HEADER_COVER: f64 = 0.6;
/// A label-only line at most this many em under a row's line is the start
/// of that row's label, split off by a raised mark (`1` under `er décile`).
const SPLIT_LINE_EM: f64 = 0.5;
/// A row line opening with a span set smaller than this fraction of the
/// body size opens with a raised mark (`er`), set against the figure before it.
const MARK_SIZE_RATIO: f64 = 0.8;
/// The body has at least this many rows of figures (one, under a header line
/// that heads every column).
const MIN_VALUE_ROWS: usize = 2;

fn baseline(line: &[Span]) -> Option<f64> {
    line.first().map(|s| s.y)
}

/// A body line: a row's first line (label and figures by column), a
/// label-only line, or the start of the row label above split off by a
/// raised mark (already joined into that row).
enum Body {
    Row(String, Vec<(usize, String)>),
    Label(String),
    Split,
}

/// Joins `lead`, the label start a raised mark split off under the row line
/// `row` (`1`, `2017 (au 1`), in front of that row's label: set against a
/// raised mark opening the row line (`1er`), else a word apart. `None` when
/// `lead` is not such a start: further under the row, or not left of it.
fn split_label(lead: &Cell, lead_y: f64, row: &[Span], stub: &Cell, label: &str, size: f64) -> Option<String> {
    let row_y = baseline(row)?;
    if row_y - lead_y > SPLIT_LINE_EM * size || lead.x0 >= stub.x0 {
        return None;
    }
    let mark = row.first().is_some_and(|s| s.size < MARK_SIZE_RATIO * size);
    Some(format!("{}{}{label}", lead.text, if mark { "" } else { " " }))
}

/// The body lines from the row at `first` down, and the value columns.
fn body_lines(lines: &[Vec<Span>], cells: &[Vec<Cell>], first: usize, size: f64) -> Option<(Vec<(usize, Body)>, Grid)> {
    let (stub, values) = value_line(&cells[first], MIN_VALUE_COLS)?;
    let mut grid = Grid::new(stub, values);
    let row = |stub: &Cell, values: &[Cell], at: &[usize]| {
        Body::Row(stub.text.clone(), at.iter().zip(values).map(|(&k, v)| (k, v.text.clone())).collect())
    };
    let first_at: Vec<usize> = (0..values.len()).collect();
    let mut body = vec![(first, row(stub, values, &first_at))];
    let mut above = baseline(&lines[first])?;
    for (j, line_cells) in cells.iter().enumerate().skip(first + 1) {
        let Some(y) = baseline(&lines[j]) else { break };
        if !(0.0..=MAX_ROW_GAP_EM * size).contains(&(above - y)) {
            break;
        }
        let aligned = |c: &Cell| grid.in_stub(c, STUB_ALIGN_EM * size);
        // A labelled line with cells under the value columns that is not a
        // row of figures here ("...", a cell across two columns) continues
        // the table in a form this pass does not read: leave the region.
        let more_rows = grid.labelled_row(line_cells, STUB_ALIGN_EM * size);
        if let Some((stub, values)) = value_line(line_cells, 1) {
            let Some(at) = grid.place(values).filter(|_| aligned(stub)) else {
                return if more_rows { None } else { break };
            };
            grid.grow(values, &at);
            body.push((j, row(stub, values, &at)));
        } else if let [label] = line_cells.as_slice() {
            let split = match body.last_mut() {
                Some((r, Body::Row(stub, _))) => split_label(label, y, &lines[*r], &cells[*r][0], stub, size).map(|joined| *stub = joined),
                _ => None,
            };
            if split.is_some() {
                // The labels' edge is the split-off start's.
                grid.stub_x = grid.stub_x.min(label.x0);
                body.push((j, Body::Split));
            } else if aligned(label) {
                body.push((j, Body::Label(label.text.clone())));
            } else {
                break;
            }
        } else if more_rows || wrapped_cells(&grid, line_cells, above - y, size) {
            return None;
        } else {
            break;
        }
        above = y;
    }
    Some((body, grid))
}

/// Cells of the row above wrapped onto a line of their own (`of contacts`
/// under each figure): no label, cells under [`MIN_VALUE_COLS`] value
/// columns or more, a wrapped line's pitch under the row. The table goes on
/// in a form this pass does not read.
fn wrapped_cells(grid: &Grid, cells: &[Cell], gap: f64, size: f64) -> bool {
    let mut cols: Vec<usize> = cells.iter().filter_map(|c| grid.column_of(c)).collect();
    cols.dedup();
    gap <= WRAP_GAP_EM * size && cols.len() >= MIN_VALUE_COLS
}

/// Median gap above the rows after the first: the gap a new row opens.
fn row_gap(lines: &[Vec<Span>], body: &[(usize, Body)]) -> Option<f64> {
    let y = |k: usize| baseline(&lines[body[k].0]).unwrap_or(0.0);
    let mut gaps: Vec<f64> = (1..body.len()).filter(|&k| matches!(body[k].1, Body::Row(..))).map(|k| y(k - 1) - y(k)).collect();
    gaps.sort_by(f64::total_cmp);
    gaps.get(gaps.len() / 2).copied()
}

/// Body rows of `body`, each label-only run joined to the row above when it
/// is that row's wrapped label: a wrapped line's pitch under it, and clearly
/// closer to it than the next row is (the last run: than a new row opens).
/// `None` when a run between rows is not a wrapped label (it leads the row
/// below, or is a section row): other passes read such a layout. Trailing label lines that are
/// not a wrapped label are dropped from the body (empty rows of months still
/// to come). Returns the rows, the last body line, and how many lines joined.
fn body_rows(lines: &[Vec<Span>], body: &[(usize, Body)], ncols: usize, size: f64) -> Option<(Vec<Vec<String>>, usize, usize)> {
    let y = |k: usize| baseline(&lines[body[k].0]).unwrap_or(0.0);
    let new_row_gap = row_gap(lines, body);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut end, mut joined, mut k) = (body[0].0, 0, 0);
    while k < body.len() {
        if let Body::Row(stub, values) = &body[k].1 {
            let mut row = vec![String::new(); ncols + 1];
            row[0] = stub.clone();
            for (c, v) in values {
                row[c + 1] = v.clone();
            }
            rows.push(row);
            end = body[k].0;
            k += 1;
            continue;
        }
        if let Body::Split = body[k].1 {
            (end, joined, k) = (body[k].0, joined + 1, k + 1);
            continue;
        }
        let run_end = (k..body.len()).take_while(|&r| matches!(body[r].1, Body::Label(_))).last().unwrap_or(k);
        let tight = (k..=run_end).all(|r| y(r - 1) - y(r) <= WRAP_GAP_EM * size);
        let above = y(k - 1) - y(k);
        let below = (run_end + 1 < body.len()).then(|| y(run_end) - y(run_end + 1));
        if tight && below.or(new_row_gap).is_some_and(|b| above < WRAP_PITCH_FRAC * b) {
            let last = rows.last_mut()?;
            for r in k..=run_end {
                if let Body::Label(text) = &body[r].1 {
                    join_label(&mut last[0], text);
                }
            }
            joined += run_end + 1 - k;
            end = body[run_end].0;
        } else if below.is_none() {
            break;
        } else {
            return None;
        }
        k = run_end + 1;
    }
    Some((rows, end, joined))
}

/// Some rule of `rules` (`(y, x0, x1)`, drawn in pieces: a piece per cell)
/// covers at least [`TOP_RULE_COVER`] of `x0..x1`.
fn rule_across(rules: &[(f64, f64, f64)], x0: f64, x1: f64) -> bool {
    rules.iter().any(|r| {
        let mut pieces: Vec<(f64, f64)> =
            rules.iter().filter(|o| (o.0 - r.0).abs() <= RULE_Y_TOL_PT).map(|o| (o.1.max(x0), o.2.min(x1))).filter(|p| p.1 > p.0).collect();
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut covered, mut reach) = (0.0, x0);
        for (a, b) in pieces {
            covered += (b - a.max(reach)).max(0.0);
            reach = reach.max(b);
        }
        covered >= TOP_RULE_COVER * (x1 - x0)
    })
}

/// The header lines right above the row at `first`, top to bottom, each with
/// its heads placed by column (`0` the stub column, `k + 1` value column `k`).
/// A line with a cell that heads no one column (a group label spanning
/// several, a caption at the labels' edge) ends the band; so does a line set
/// larger than the body, a line above a rule drawn across the table (its top
/// rule: the unit note "en %" set over it is not a head), and a head whose
/// raised note mark no pass sets. Also returns whether the band is the whole
/// header: not when it ends at more heads over the value columns (a group
/// label, a marked head, a head line that reads as a row, a head line past
/// the line cap).
fn header_band(lines: &[Vec<Span>], cells: &[Vec<Cell>], first: usize, grid: &Grid, rules: &[(f64, f64, f64)], size: f64) -> (Vec<(usize, Vec<(usize, String)>)>, bool) {
    let mut band = Vec::new();
    let mut complete = true;
    let Some(mut below) = baseline(&lines[first]) else { return (band, complete) };
    // A line the band stops at with a head right of the labels' edge over
    // the value columns (a group label, a head that fits no column) is more
    // header: the band read so far is only part of it.
    let more_header = |cs: &[Cell]| cs.iter().any(|c| c.x0 > grid.stub_x + STUB_ALIGN_EM * size && c.x1 > grid.stub_end());
    let right = grid.cols.last().map_or(grid.stub_x, |c| c.1);
    for j in (0..first).rev() {
        let Some(y) = baseline(&lines[j]) else { break };
        if !(0.0..=MAX_HEADER_GAP_EM * size).contains(&(y - below)) {
            break;
        }
        let between: Vec<(f64, f64, f64)> =
            rules.iter().filter(|r| r.0 < y - RULE_CLEAR_EM * size && r.0 > below + CAP_HEIGHT_EM * size).copied().collect();
        if !band.is_empty() && rule_across(&between, grid.stub_x, right) {
            break;
        }
        if cells[j].is_empty() || line_font_size(&lines[j]) > MAX_HEAD_SIZE_RATIO * size {
            break;
        }
        // A labelled row of figures above is another table's: the band ends,
        // whole.
        if value_line(&cells[j], 1).is_some_and(|(stub, _)| grid.in_stub(stub, STUB_ALIGN_EM * size)) {
            break;
        }
        // Past the line cap, a head line that reads as a row (a raised mark
        // of a head below joined it: `Primary ... 1`), and a head whose
        // raised note mark no later pass sets (`19/09¹`, it would read as
        // another number) also end the band; so does a line with a cell that
        // heads no one column.
        let readable = band.len() < MAX_HEADER_LINES
            && value_line(&cells[j], 1).is_none()
            && !unset_marks_x(&lines[j]).any(|x| x > grid.stub_end());
        let placed: Option<Vec<(usize, String)>> = cells[j]
            .iter()
            .map(|c| if c.x1 <= grid.stub_end() { Some(0) } else { grid.head_column(c, STUB_ALIGN_EM * size).map(|k| k + 1) }.map(|k| (k, c.text.clone())))
            .collect();
        let placed = placed.filter(|p| readable && p.iter().any(|(k, _)| *k > 0));
        let Some(placed) = placed else {
            complete = !more_header(&cells[j]);
            break;
        };
        band.push((j, placed));
        below = y;
    }
    band.reverse();
    (band, complete)
}

/// Value columns headed by the band's fullest line.
fn header_cover(band: &[(usize, Vec<(usize, String)>)]) -> usize {
    band.iter()
        .map(|(_, heads)| {
            let mut cols: Vec<usize> = heads.iter().map(|(k, _)| *k).filter(|&k| k > 0).collect();
            cols.dedup();
            cols.len()
        })
        .max()
        .unwrap_or(0)
}

/// The header row: each column's heads joined top to bottom.
fn header_row(band: &[(usize, Vec<(usize, String)>)], ncols: usize) -> Vec<String> {
    let mut row = vec![String::new(); ncols + 1];
    for (_, heads) in band {
        for (k, text) in heads {
            if !row[*k].is_empty() {
                row[*k].push(' ');
            }
            row[*k].push_str(text);
        }
    }
    row
}

/// The value columns' heads name them apart: a line repeating one word over
/// every column ("surveyed") is the text of cells above, not a header.
fn distinct_heads(header: &[String]) -> bool {
    let heads: Vec<&String> = header[1..].iter().filter(|h| !h.is_empty()).collect();
    heads.iter().enumerate().all(|(i, h)| !heads[..i].contains(h))
}

/// The wrapped-stub table whose first row is the line at `first`.
fn rebuild(lines: &[Vec<Span>], cells: &[Vec<Cell>], first: usize, hits: &[TableHit], rules: &[(f64, f64, f64)]) -> Option<TableHit> {
    let size = line_font_size(&lines[first]);
    let (body, grid) = body_lines(lines, cells, first, size)?;
    let ncols = grid.cols.len();
    let (mut rows, end, joined) = body_rows(lines, &body, ncols, size)?;
    let value_rows = rows.iter().filter(|r| r[1..].iter().any(|c| !c.is_empty())).count();
    let (band, complete) = header_band(lines, cells, first, &grid, rules, size);
    let band = if complete { band } else { Vec::new() };
    let cover = header_cover(&band);
    let headed = cover as f64 >= HEADER_COVER * ncols as f64 && distinct_heads(&header_row(&band, ncols));
    if value_rows < MIN_VALUE_ROWS && !(headed && cover == ncols) {
        return None;
    }
    let (start, band) = match band.first() {
        Some(&(j, _)) if headed => (j, band),
        _ => (first, Vec::new()),
    };
    // With no header, a labelled row right above (an outdented total row
    // too) means the table starts higher up, in rows this pass does not
    // read: no part is carved out.
    let above = first.checked_sub(1).filter(|&a| baseline(&lines[a]).zip(baseline(&lines[first])).is_some_and(|(ya, y)| ya - y <= MAX_ROW_GAP_EM * size));
    if band.is_empty() && above.is_some_and(|a| grid.labelled_row(&cells[a], f64::INFINITY)) {
        return None;
    }
    // Lines no table holds yet: the body's, and the header's unless a table
    // in this grid (as many columns) already holds a header line: it read
    // the header its own way.
    let held = |l: usize| hits.iter().any(|h| h.start <= l && l <= h.end);
    let same_grid = |l: usize| hits.iter().any(|h| h.start <= l && l <= h.end && h.rows.first().is_some_and(|r| r.len() == ncols + 1));
    let from = if band.last().is_some_and(|&(j, _)| same_grid(j)) { first } else { start };
    let loose = (from..=end).any(|l| !held(l));
    if joined == 0 && !loose {
        return None;
    }
    if !band.is_empty() {
        rows.insert(0, header_row(&band, ncols));
    }
    Some(TableHit { start, end, rows, bbox: region_bbox(lines, start, end) })
}

/// Rebuild every wrapped-stub table on the page (see the module docs).
/// `rules` are the page's horizontal rules `(y, x0, x1)`.
pub fn apply_wrapped_stub_model(lines: &[Vec<Span>], mut hits: Vec<TableHit>, rules: &[(f64, f64, f64)]) -> Vec<TableHit> {
    let cells: Vec<Vec<Cell>> = lines.iter().map(|l| line_cells(l)).collect();
    let mut i = 0;
    while i < lines.len() {
        let Some(table) = rebuild(lines, &cells, i, &hits, rules) else {
            i += 1;
            continue;
        };
        let overlaps = |h: &TableHit| h.start <= table.end && h.end >= table.start;
        // A fragment reaching outside leaves the region to the other passes.
        if hits.iter().filter(|h| overlaps(h)).any(|h| h.start < table.start || h.end > table.end) {
            i += 1;
            continue;
        }
        hits.retain(|h| !overlaps(h));
        i = table.end + 1;
        hits.push(table);
    }
    hits.sort_by_key(|h| h.start);
    hits
}

#[cfg(test)]
#[path = "wrapped_stub_tests.rs"]
mod tests;
