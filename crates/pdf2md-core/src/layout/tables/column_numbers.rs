// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Tables whose value columns are numbered: a row of bare `(1) (2) ... (n)`
//! markers, one centred on each value column, right above the body.
//!
//! Statistical data books set such a table's header as a band of short labels
//! on staggered baselines (a stub label vertically centred over the band, a
//! group label over two or three columns, a two-line label beside a one-line
//! year), in regular weight at the body size, between thin per-column rules.
//! No header line shares a ruler with the right-aligned values and none is
//! styled apart from the body, so the generic passes leave the whole band and
//! the number row above the table as loose lines, pushing the table away from
//! its caption, and a stub label wrapped onto two lines splits the body into
//! fragments.
//!
//! The number row states the value columns exactly: one column per marker,
//! centred on it, and a stub column left of them. This pass rebuilds the
//! region from it: the header band directly above (lines at the body size that
//! read as labels inside those columns), the number row, and the body lines
//! below down to the last line with values (prose, a size change, a row gap
//! or the next number row ends it), re-cut on the marker columns. The rebuilt
//! table replaces every table fragment inside the region; a fragment reaching
//! outside it leaves the region alone.

use super::column_numbers_cells::{band_cells_ruled, body_cells, is_data_row, section_cells, Columns, Placed};
#[cfg(test)]
use super::column_numbers_cells::band_cells;
use levels::header_rows;
use rules::BandRules;
use super::header_rows::{line_font_size, natural_line_pitch};
use super::rulers::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;
#[cfg(test)]
use crate::models::CELL_LINE_BREAK_PENDING;

/// At most this many header-band lines sit above the number row.
const MAX_BAND_LINES: usize = 12;
/// ... and at most this many when the band's vertical rules cross them (a
/// ruled band stacks its labels on many staggered baselines).
const MAX_RULED_BAND_LINES: usize = 40;
/// A header-band line sits at most this many em above the line below it.
const MAX_BAND_GAP_EM: f64 = 3.0;
/// ... and a line crossed by the band's vertical rules (a tier of its own,
/// under a rule drawn below the spanners above it) this many.
const MAX_RULED_GAP_EM: f64 = 4.0;
/// A body line sits at most this many em below the line above it ...
const MAX_ROW_GAP_EM: f64 = 2.5;
/// ... and this many when it opens the body under the number row (a rule
/// drawn under the number row closes the band with extra space) or is a
/// block title (set apart from the blocks around it).
const MAX_BLOCK_GAP_EM: f64 = 3.5;
/// The body has at least this many lines with values.
const MIN_VALUE_ROWS: usize = 2;
/// A label-only line closer than this fraction of the body's row pitch to a
/// value line is that row's wrapped stub label, not a section row.
const WRAP_PITCH_FRAC: f64 = 0.9;

fn baseline(line: &[Span]) -> Option<f64> {
    line.first().map(|s| s.y)
}

/// The header band above the number row at `numbers`, top to bottom.
fn header_band(lines: &[Vec<Span>], numbers: usize, cols: &Columns, rules: BandRules) -> Vec<(usize, Vec<Placed>)> {
    let mut band = Vec::new();
    let Some(mut below_y) = baseline(&lines[numbers]) else { return band };
    let mut ruled_below = false;
    for j in (0..numbers).rev() {
        let Some(y) = baseline(&lines[j]) else { break };
        let xs = if ruled_below { rules.crossing_top_tier(y, cols.size, cols.stub_edge()) } else { rules.crossing(y, cols.size) };
        ruled_below |= !xs.is_empty();
        if band.len() >= if xs.is_empty() { MAX_BAND_LINES } else { MAX_RULED_BAND_LINES } {
            break;
        }
        let gap = y - below_y;
        if gap < 0.0 || !cols.same_size(line_font_size(&lines[j])) {
            break;
        }
        let Some(cells) = band_cells_ruled(&lines[j], cols, &xs) else { break };
        let max_gap = if xs.is_empty() { MAX_BAND_GAP_EM } else { MAX_RULED_GAP_EM };
        if gap > max_gap * cols.size {
            break;
        }
        band.push((j, cells));
        below_y = y;
    }
    band.reverse();
    band
}

/// The body lines under the number row, each with its cells, down to the last
/// line that carries a value.
fn body_lines(lines: &[Vec<Span>], numbers: usize, cols: &Columns) -> Vec<(usize, Vec<String>)> {
    let mut body = Vec::new();
    let mut last_value = 0;
    let mut extent: Option<(f64, f64)> = None;
    let Some(mut above_y) = baseline(&lines[numbers]) else { return body };
    for (i, line) in lines.iter().enumerate().skip(numbers + 1) {
        let Some(y) = baseline(line) else { break };
        let section = section_cells(line, cols, extent);
        let max_gap = if i == numbers + 1 || section.is_some() { MAX_BLOCK_GAP_EM } else { MAX_ROW_GAP_EM };
        if above_y - y > max_gap * cols.size || !cols.same_size(line_font_size(line)) {
            break;
        }
        if Columns::from_number_row(line).is_some() {
            break;
        }
        let Some(cells) = section.or_else(|| body_cells(line, cols)) else { break };
        if has_values(&cells) {
            last_value = body.len() + 1;
            extent = Some(widen(extent, line));
        }
        body.push((i, cells));
        above_y = y;
    }
    body.truncate(last_value);
    body
}

/// `extent` (`left`, `right`) widened to the text of `line`.
fn widen(extent: Option<(f64, f64)>, line: &[Span]) -> (f64, f64) {
    let (l, r) = extent.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
    let l = line.iter().map(|s| s.x).fold(l, f64::min);
    (l, line.iter().map(|s| s.x + s.advance).fold(r, f64::max))
}

fn has_values(row: &[String]) -> bool {
    row.iter().skip(1).any(|c| !c.is_empty())
}

fn push_piece(cell: &mut String, piece: &str, sep: char) {
    if !cell.is_empty() {
        cell.push(sep);
    }
    cell.push_str(piece);
}

/// Body rows: a label-only line set closer than a row step to a value line
/// is that row's wrapped stub label and joins it; any other label-only line
/// is a section row of its own.
fn body_rows(lines: &[Vec<Span>], body: &[(usize, Vec<String>)], size: f64) -> Vec<Vec<String>> {
    let ys: Vec<(f64, f64)> = body.iter().filter_map(|(i, _)| baseline(&lines[*i]).map(|y| (y, size))).collect();
    let pitch = natural_line_pitch(&ys).unwrap_or(f64::INFINITY);
    let close = |a: usize, b: usize| match (baseline(&lines[a]), baseline(&lines[b])) {
        (Some(ya), Some(yb)) => ya - yb < WRAP_PITCH_FRAC * pitch,
        _ => false,
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut pending = String::new();
    for (k, (i, cells)) in body.iter().enumerate() {
        let mut row = cells.clone();
        if !has_values(&row) {
            let next = body.get(k + 1).filter(|(n, c)| has_values(c) && close(*i, *n));
            if next.is_some() {
                push_piece(&mut pending, &row[0], ' ');
                continue;
            }
            let prev_wraps = k > 0 && pending.is_empty() && has_values(&body[k - 1].1) && close(body[k - 1].0, *i);
            if let (true, Some(last)) = (prev_wraps, rows.last_mut()) {
                push_piece(&mut last[0], &row[0], ' ');
                continue;
            }
        }
        if !pending.is_empty() {
            push_piece(&mut pending, &row[0], ' ');
            row[0] = std::mem::take(&mut pending);
        }
        rows.push(row);
    }
    rows
}

pub(super) fn region_bbox(lines: &[Vec<Span>], start: usize, end: usize) -> BoundingBox {
    let spans = lines[start..=end].iter().flatten();
    let x0 = spans.clone().map(|s| s.x).fold(f64::INFINITY, f64::min);
    let x1 = spans.clone().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max);
    let y0 = spans.clone().map(|s| s.y).fold(f64::INFINITY, f64::min);
    let y1 = spans.map(|s| s.y).fold(f64::NEG_INFINITY, f64::max);
    BoundingBox::new(x0, y0, x1, y1)
}

/// The table numbered by the row at `numbers`, or `None` when the row has too
/// little body under it.
fn rebuild(lines: &[Vec<Span>], numbers: usize, cols: &Columns, rules: BandRules) -> Option<TableHit> {
    let body = body_lines(lines, numbers, cols);
    if body.iter().filter(|(_, c)| has_values(c)).count() < MIN_VALUE_ROWS {
        return None;
    }
    let band = header_band(lines, numbers, cols, rules);
    // Bare numbers number a header's columns: with no band over them they
    // are a data row.
    if cols.bare && band.is_empty() {
        return None;
    }
    let start = band.first().map_or(numbers, |(j, _)| *j);
    let end = body.last()?.0;
    let mut rows = header_rows(&band, cols.ncols());
    rows.push(cols.number_row());
    rows.extend(body_rows(lines, &body, cols.size));
    Some(TableHit { start, end, rows, bbox: region_bbox(lines, start, end) })
}

/// Whether `line` is a row of column numbers (`(1) (2) ...` or `1 2 3 ...`).
pub(crate) fn is_column_number_row(line: &[Span]) -> bool {
    Columns::from_number_row(line).is_some()
}

/// Rebuild every column-numbered table on the page (see the module docs).
/// Pages without a number row are returned unchanged.
pub fn apply_column_number_model(lines: &[Vec<Span>], hits: Vec<TableHit>) -> Vec<TableHit> {
    apply_column_number_model_with_rules(lines, hits, &[])
}

/// [`apply_column_number_model`] with the page's vertical rule segments
/// `(x, y0, y1)`: the rules drawn inside a header band state the column
/// edges and which columns each label heads.
pub fn apply_column_number_model_with_rules(lines: &[Vec<Span>], mut hits: Vec<TableHit>, vertical: &[(f64, f64, f64)]) -> Vec<TableHit> {
    let rules = BandRules::new(vertical);
    let mut i = 0;
    while i < lines.len() {
        let Some(mut cols) = Columns::from_number_row(&lines[i]) else {
            i += 1;
            continue;
        };
        if let Some(y) = baseline(&lines[i]) {
            cols.set_edges(&rules.crossing(y, cols.size));
        }
        let Some(table) = rebuild(lines, i, &cols, rules) else {
            i += 1;
            continue;
        };
        let overlaps = |h: &TableHit| h.start <= table.end && h.end >= table.start;
        // A fragment running on below the body only through lines that are
        // no rows of figures at the table's size (its notes, the next
        // table's caption and labels) is a piece of this table.
        let foreign = |l: &Vec<Span>| cols.same_size(line_font_size(l)) && is_data_row(l, &cols);
        let notes_below = |h: &TableHit| !lines[table.end + 1..=h.end].iter().any(foreign);
        if hits.iter().filter(|h| overlaps(h)).any(|h| h.start < table.start || (h.end > table.end && !notes_below(h))) {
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

#[path = "column_numbers_levels.rs"]
mod levels;
#[path = "column_numbers_rules.rs"]
pub(super) mod rules;

#[cfg(test)]
#[path = "column_numbers_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "column_numbers_bare_tests.rs"]
mod bare_tests;
