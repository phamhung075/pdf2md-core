// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two-line header labels stacked across the header row's baseline.
//!
//! A header row of one-line labels ("Total  Boston  Dallas") can hold a few
//! labels set on two lines in their own columns ("Kansas" / "City"), centred
//! on the row: the first line a half line above the row's baseline, the
//! second a half line below. The header reader climbs them as three lines,
//! and the two stacked lines, with few labels each, read as group rows laid
//! over the columns by nearest centre. Each such label belongs to the row,
//! in the column under it.

use super::{column_slot, slot_bounds};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::header_grid::baseline;
use crate::layout::tables::header_rows::line_font_size;
use crate::layout::tables::leader_rows::ValueColumn;
use crate::layout::tables::rulers::{line_words, min_gutter_for, row_cells};

/// The lines above and below a header row straddle its baseline when their
/// gaps to it differ by at most this fraction of the two gaps together.
const STRADDLE_BALANCE_FRAC: f64 = 0.25;

/// A header row read from one line: `(line index, label column then one
/// cell per value column)`.
type HeaderRow = (usize, Vec<String>);

/// The value-column labels of `line`, by column: `None` unless every cell
/// labels its own column ([`column_slot`]), each column once.
fn labels_by_column(line: &[Span], cols: &[ValueColumn]) -> Option<Vec<(usize, String)>> {
    let bounds = slot_bounds(cols);
    let mut out: Vec<(usize, String)> = Vec::new();
    let size = line_font_size(line);
    for (x0, x1, text) in row_cells(&line_words(line), min_gutter_for(size)) {
        let slot = column_slot(x0, x1, cols, &bounds, size)?;
        if out.iter().any(|(c, _)| *c == slot) {
            return None;
        }
        out.push((slot, text));
    }
    out.sort_by_key(|(c, _)| *c);
    (!out.is_empty()).then_some(out)
}

/// `mid` with the stacked labels of the rows `above` and `below` it joined
/// in: the two lines straddle `mid`'s baseline (gaps balanced within
/// [`STRADDLE_BALANCE_FRAC`]) and label the same columns, each one `mid`
/// leaves empty; `mid` labels value columns
/// itself (a stub-column label centred in a header band between two rows of
/// column labels is a row of its own). `None` otherwise.
fn stacked_row(lines: &[Vec<Span>], above: &HeaderRow, mid: &HeaderRow, below: &HeaderRow, cols: &[ValueColumn]) -> Option<Vec<String>> {
    let (ya, ym, yb) = (baseline(&lines[above.0])?, baseline(&lines[mid.0])?, baseline(&lines[below.0])?);
    let (gap_above, gap_below) = (ya - ym, ym - yb);
    let balanced = (gap_above - gap_below).abs() <= STRADDLE_BALANCE_FRAC * (gap_above + gap_below);
    let labels_columns = mid.1[1..].iter().any(|c| !c.is_empty());
    if gap_above <= 0.0 || gap_below <= 0.0 || !balanced || !labels_columns {
        return None;
    }
    let (tops, bottoms) = (labels_by_column(&lines[above.0], cols)?, labels_by_column(&lines[below.0], cols)?);
    let same_columns = tops.len() == bottoms.len() && tops.iter().zip(&bottoms).all(|(t, b)| t.0 == b.0);
    if !same_columns || tops.iter().any(|(c, _)| !mid.1[c + 1].is_empty()) {
        return None;
    }
    let mut row = mid.1.clone();
    for ((c, top), (_, bottom)) in tops.into_iter().zip(bottoms) {
        row[c + 1] = format!("{top} {bottom}");
    }
    Some(row)
}

/// The header rows `found` (top to bottom) with every pair of lines stacked
/// across a header row's baseline joined into that row ([`stacked_row`]).
/// The header band still starts at the upper stacked line (the caller keeps
/// it), so the table covers both stacked lines.
pub(super) fn join_stacked_labels(lines: &[Vec<Span>], mut found: Vec<HeaderRow>, cols: &[ValueColumn]) -> Vec<HeaderRow> {
    let mut k = 1;
    while k + 1 < found.len() {
        match stacked_row(lines, &found[k - 1], &found[k], &found[k + 1], cols) {
            Some(row) => {
                // The row keeps the header row's own line: its label column is
                // read from that line again (a line-number column split off).
                found[k].1 = row;
                found.remove(k + 1);
                found.remove(k - 1);
            }
            None => k += 1,
        }
    }
    found
}
