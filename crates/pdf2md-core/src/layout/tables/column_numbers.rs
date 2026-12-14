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

use super::column_numbers_cells::{band_cells, body_cells, Columns, Placed};
use super::header_rows::{line_font_size, natural_line_pitch};
use super::rulers::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::{BoundingBox, CELL_LINE_BREAK_PENDING};

/// At most this many header-band lines sit above the number row.
const MAX_BAND_LINES: usize = 12;
/// A header-band line sits at most this many em above the line below it.
const MAX_BAND_GAP_EM: f64 = 3.0;
/// A body line sits at most this many em below the line above it.
const MAX_ROW_GAP_EM: f64 = 2.5;
/// The body has at least this many lines with values.
const MIN_VALUE_ROWS: usize = 2;
/// A label-only line closer than this fraction of the body's row pitch to a
/// value line is that row's wrapped stub label, not a section row.
const WRAP_PITCH_FRAC: f64 = 0.9;

fn baseline(line: &[Span]) -> Option<f64> {
    line.first().map(|s| s.y)
}

/// The header band above the number row at `numbers`, top to bottom.
fn header_band(lines: &[Vec<Span>], numbers: usize, cols: &Columns) -> Vec<(usize, Vec<Placed>)> {
    let mut band = Vec::new();
    let Some(mut below_y) = baseline(&lines[numbers]) else { return band };
    for j in (0..numbers).rev() {
        if band.len() >= MAX_BAND_LINES {
            break;
        }
        let Some(y) = baseline(&lines[j]) else { break };
        let gap = y - below_y;
        if !(0.0..=MAX_BAND_GAP_EM * cols.size).contains(&gap) || !cols.same_size(line_font_size(&lines[j])) {
            break;
        }
        let Some(cells) = band_cells(&lines[j], cols) else { break };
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
    let Some(mut above_y) = baseline(&lines[numbers]) else { return body };
    for (i, line) in lines.iter().enumerate().skip(numbers + 1) {
        let Some(y) = baseline(line) else { break };
        if above_y - y > MAX_ROW_GAP_EM * cols.size || !cols.same_size(line_font_size(line)) {
            break;
        }
        if Columns::from_number_row(line).is_some() {
            break;
        }
        let Some(cells) = body_cells(line, cols) else { break };
        if has_values(&cells) {
            last_value = body.len() + 1;
        }
        body.push((i, cells));
        above_y = y;
    }
    body.truncate(last_value);
    body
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

/// Header rows from the band: the group labels (each in the first column it
/// spans, the engine's colspan form) when there are any, then one row of the
/// column labels, each column's stacked pieces joined by an in-cell break.
fn header_rows(band: &[(usize, Vec<Placed>)], ncols: usize) -> Vec<Vec<String>> {
    let mut group = vec![String::new(); ncols];
    let mut leaf = vec![String::new(); ncols];
    for (_, cells) in band {
        let mut line_group = vec![String::new(); ncols];
        let mut line_leaf = vec![String::new(); ncols];
        for p in cells {
            let target = if p.group { &mut line_group } else { &mut line_leaf };
            push_piece(&mut target[p.col], &p.text, ' ');
        }
        for c in 0..ncols {
            if !line_group[c].is_empty() {
                push_piece(&mut group[c], &line_group[c], CELL_LINE_BREAK_PENDING);
            }
            if !line_leaf[c].is_empty() {
                push_piece(&mut leaf[c], &line_leaf[c], CELL_LINE_BREAK_PENDING);
            }
        }
    }
    [group, leaf].into_iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect()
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
fn rebuild(lines: &[Vec<Span>], numbers: usize, cols: &Columns) -> Option<TableHit> {
    let body = body_lines(lines, numbers, cols);
    if body.iter().filter(|(_, c)| has_values(c)).count() < MIN_VALUE_ROWS {
        return None;
    }
    let band = header_band(lines, numbers, cols);
    let start = band.first().map_or(numbers, |(j, _)| *j);
    let end = body.last()?.0;
    let mut rows = header_rows(&band, cols.ncols());
    rows.push(cols.number_row());
    rows.extend(body_rows(lines, &body, cols.size));
    Some(TableHit { start, end, rows, bbox: region_bbox(lines, start, end) })
}

/// Rebuild every column-numbered table on the page (see the module docs).
/// Pages without a number row are returned unchanged.
pub fn apply_column_number_model(lines: &[Vec<Span>], mut hits: Vec<TableHit>) -> Vec<TableHit> {
    let mut i = 0;
    while i < lines.len() {
        let Some(cols) = Columns::from_number_row(&lines[i]) else {
            i += 1;
            continue;
        };
        let Some(table) = rebuild(lines, i, &cols) else {
            i += 1;
            continue;
        };
        let overlaps = |h: &TableHit| h.start <= table.end && h.end >= table.start;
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
#[path = "column_numbers_tests.rs"]
mod tests;
