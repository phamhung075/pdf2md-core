// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header attachment for a table recovered without its header row.
//!
//! The ruler scan seeds a window on rows whose cells share column rulers. A
//! header row whose labels are left-aligned (or centred over a column group)
//! above right-aligned value columns shares none of those rulers, so the
//! window opens on the first *data* row: the header lines are rendered above
//! the table as loose bold text and the table gets a synthesized empty header.
//!
//! This pass puts such header lines back. It only touches a table whose first
//! row is data (a label beside a value column, see
//! [`CanvasTable::first_row_is_header`]), and only takes the lines directly
//! above it that read as a row of short labels lying over the table's own
//! columns, one label per column, within a row step of the table, and that
//! are *styled* as a header (bold over regular-weight rows, or set larger).
//! Without a style signal a short-label line above a table is as likely
//! metadata ("Statement period   January 2024") or a text-only first data row
//! the ruler scan missed, so it is left in the prose.

use super::header_rows::{fold_header_lines, line_font_size, line_weight, natural_line_pitch};
use super::rulers::{line_words, min_gutter_for, row_cells, TableHit};
use crate::layout::glyph_stream::Span;
use crate::models::CanvasTable;

/// A table needs at least this many columns for a header to be attached.
const MIN_ATTACH_COLS: usize = 2;
/// A regular-weight header line is styled as one when set at least this many
/// times the table's own font size.
const HEADER_SIZE_RATIO: f64 = 1.15;
/// At most this many header lines are attached above a table.
const MAX_ATTACHED_HEADER_LINES: usize = 2;
/// A header line sits at most this many row pitches above the line below it.
const HEADER_GAP_PITCH_MULT: f64 = 1.5;
/// A header line labels at least this fraction of the table's columns.
const MIN_HEADER_FILL_FRAC: f64 = 0.5;
/// A header label holds at most this many words.
const MAX_LABEL_WORDS: usize = 4;
/// A label carries at least one alphabetic word this long.
const MIN_LABEL_WORD_LETTERS: usize = 2;
/// Horizontal slack (in em) a header label may overhang the table's x-range.
const X_SLACK_EM: f64 = 1.0;

/// Is `line` styled as a header over a table whose first line is `first`:
/// bold above regular-weight rows, or set at least [`HEADER_SIZE_RATIO`]
/// times larger?
fn styled_as_header(line: &[Span], first: &[Span]) -> bool {
    let bold_over_regular = line_weight(line) == Some(true) && line_weight(first) == Some(false);
    bold_over_regular || line_font_size(line) >= HEADER_SIZE_RATIO * line_font_size(first)
}

/// A short text label (not a value, not prose).
fn is_label(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    !words.is_empty()
        && words.len() <= MAX_LABEL_WORDS
        && !text.contains(['€', '$', '£', '%'])
        && words.iter().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= MIN_LABEL_WORD_LETTERS)
}

/// Spread (max - min) of a column's cell edges.
fn spread(xs: &[f64]) -> f64 {
    let lo = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    hi - lo
}

/// Cuts between a table's columns, read from the table lines whose
/// gutter-separated cells number exactly `ncols`. A header label starts at its
/// column's left edge, so the cut before a column is placed where that column
/// can begin: right after the previous column's content when its values are
/// right-aligned (their starts vary, their ends agree), at its own content
/// start when they are left-aligned, and halfway across the gutter otherwise.
/// `None` when no line states every column or the columns do not run left to
/// right.
fn column_cuts(lines: &[Vec<Span>], hit: &TableHit, ncols: usize, min_gutter: f64) -> Option<Vec<f64>> {
    let mut starts: Vec<Vec<f64>> = vec![Vec::new(); ncols];
    let mut ends: Vec<Vec<f64>> = vec![Vec::new(); ncols];
    for line in &lines[hit.start..=hit.end] {
        let cells = row_cells(&line_words(line), min_gutter);
        if cells.len() != ncols {
            continue;
        }
        for (c, (x0, x1, _)) in cells.iter().enumerate() {
            starts[c].push(*x0);
            ends[c].push(*x1);
        }
    }
    if starts[0].is_empty() {
        return None;
    }
    let min_of = |v: &[f64]| v.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_of = |v: &[f64]| v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut cuts = Vec::with_capacity(ncols - 1);
    for c in 0..ncols - 1 {
        let (prev_end, next_start) = (max_of(&ends[c]), min_of(&starts[c + 1]));
        if prev_end >= next_start {
            return None;
        }
        let (start_spread, end_spread) = (spread(&starts[c + 1]), spread(&ends[c + 1]));
        cuts.push(if end_spread < start_spread {
            prev_end
        } else if start_spread < end_spread {
            next_start - min_gutter
        } else {
            0.5 * (prev_end + next_start)
        });
    }
    Some(cuts)
}

/// The line as one header row over the columns `cuts` separates: every
/// gutter-separated cell is a label inside the table's x-range and starts in
/// its own column. `None` when the line does not read as such a row.
fn header_row(line: &[Span], hit: &TableHit, cuts: &[f64], min_gutter: f64) -> Option<Vec<String>> {
    let ncols = cuts.len() + 1;
    let cells = row_cells(&line_words(line), min_gutter);
    let need = (MIN_HEADER_FILL_FRAC * ncols as f64).ceil() as usize;
    if cells.len() < need.max(2) || cells.len() > ncols {
        return None;
    }
    let slack = X_SLACK_EM * line_font_size(line);
    let mut row = vec![String::new(); ncols];
    for (x0, x1, text) in &cells {
        if !is_label(text) || *x0 < hit.bbox.x0 - slack || *x1 > hit.bbox.x1 + slack {
            return None;
        }
        let col = cuts.iter().take_while(|&&cut| *x0 >= cut).count();
        if !row[col].is_empty() {
            return None;
        }
        row[col] = text.clone();
    }
    Some(row)
}

/// Header lines directly above `hit`, top to bottom, as `(line, cells)`, with
/// the table's natural row pitch.
type HeaderLines = (Vec<(usize, Vec<String>)>, f64);

fn header_lines_above(lines: &[Vec<Span>], hit: &TableHit, claimed: &[bool]) -> Option<HeaderLines> {
    let ncols = hit.rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if ncols < MIN_ATTACH_COLS || hit.start == 0 || hit.end >= lines.len() || hit.rows.len() < 2 {
        return None;
    }
    if CanvasTable::first_row_is_header(&hit.rows) {
        return None;
    }
    let size = line_font_size(&lines[hit.start]);
    let min_gutter = min_gutter_for(size);
    let pitch_lines: Vec<(f64, f64)> = (hit.start..=hit.end)
        .filter(|&i| !lines[i].is_empty())
        .map(|i| (lines[i][0].y, line_font_size(&lines[i])))
        .collect();
    let pitch = natural_line_pitch(&pitch_lines)?;
    let cuts = column_cuts(lines, hit, ncols, min_gutter)?;
    let mut found: Vec<(usize, Vec<String>)> = Vec::new();
    let mut below = hit.start;
    while found.len() < MAX_ATTACHED_HEADER_LINES && below > 0 {
        let j = below - 1;
        let (Some(top), Some(next)) = (lines[j].first(), lines[below].first()) else { break };
        let gap = top.y - next.y;
        if claimed[j] || !(gap > 0.0 && gap <= HEADER_GAP_PITCH_MULT * pitch) {
            break;
        }
        if !styled_as_header(&lines[j], &lines[hit.start]) {
            break;
        }
        let Some(row) = header_row(&lines[j], hit, &cuts, min_gutter) else { break };
        found.push((j, row));
        below = j;
    }
    found.reverse();
    (!found.is_empty()).then_some((found, pitch))
}

/// Attach to every table whose first row is data the header lines directly
/// above it (see the module docs). Every other table is returned unchanged.
pub fn attach_header_rows(lines: &[Vec<Span>], hits: Vec<TableHit>) -> Vec<TableHit> {
    let mut claimed = vec![false; lines.len()];
    for h in &hits {
        for c in claimed.iter_mut().take(h.end.min(lines.len().saturating_sub(1)) + 1).skip(h.start) {
            *c = true;
        }
    }
    hits.into_iter()
        .map(|mut hit| {
            let Some((header, pitch)) = header_lines_above(lines, &hit, &claimed) else { return hit };
            let first = header[0].0;
            let mut rows = fold_header_lines(lines, &header, pitch);
            rows.append(&mut hit.rows);
            hit.rows = rows;
            hit.start = first;
            for (i, _) in &header {
                for sp in &lines[*i] {
                    hit.bbox.x0 = hit.bbox.x0.min(sp.x);
                    hit.bbox.x1 = hit.bbox.x1.max(sp.x + sp.advance);
                    hit.bbox.y0 = hit.bbox.y0.min(sp.y);
                    hit.bbox.y1 = hit.bbox.y1.max(sp.y);
                }
            }
            hit
        })
        .collect()
}

#[cfg(test)]
#[path = "header_attach_tests.rs"]
mod tests;
