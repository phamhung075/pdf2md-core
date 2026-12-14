// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A side-by-side band that is a table's staggered header, not two regions:
//! its labels sit on their own baselines above a body of value rows.

use super::*;
use crate::layout::tables::column_numbers::is_column_number_row;

/// A band closed by a line within this many body ems of its last baseline,
/// with a table row among the next `HEAD_LOOKAHEAD` lines, is that table's
/// header. A table row has `MIN_CELL_GAPS` gaps of `CELL_GAP_EM` body ems.
const BAND_CLEARANCE_EM: f64 = 2.5;
const HEAD_LOOKAHEAD: usize = 2;
const MIN_CELL_GAPS: usize = 2;
const CELL_GAP_EM: f64 = 1.0;
/// A column-number row this many lines under a band (the header's lower
/// tiers between) still closes the header the band is part of.
const NUMBER_ROW_LOOKAHEAD: usize = 4;
/// Consecutive label-only rows a table body may hold between value rows.
const MAX_BODY_LABEL_ROWS: usize = 2;
/// A table body row is at least this share value tokens.
const VALUE_ROW_SHARE: f64 = 0.5;

/// Whether the band `start..end` is a table's staggered header: a row of
/// column numbers inside it or up to `NUMBER_ROW_LOOKAHEAD` lines under it,
/// or else the line
/// closing it starts within `BAND_CLEARANCE_EM` body ems of the band's last
/// baseline, a table row is among the `HEAD_LOOKAHEAD` lines from there, and
/// the table rows below (across up to `MAX_BODY_LABEL_ROWS` label-only rows
/// at a time) run deeper than the band (a header is shorter than the body it
/// heads; a long grid of dates and names is no header).
pub(super) fn heads_table(lines: &[Vec<Span>], start: usize, end: usize, frame: &Frame) -> bool {
    // Labels over a row of column numbers (in the band or a few lines under
    // it) head that table, whatever space the rule under the row leaves.
    let reach = (end + NUMBER_ROW_LOOKAHEAD).min(lines.len());
    if lines[start..reach].iter().any(|l| is_column_number_row(l)) {
        return true;
    }
    let first_y = |l: &Vec<Span>| l.first().map(|s| s.y);
    let (Some(top), Some(last), Some(next)) =
        (first_y(&lines[start]), first_y(&lines[end - 1]), lines.get(end).and_then(first_y))
    else {
        return false;
    };
    if last - next > BAND_CLEARANCE_EM * frame.body {
        return false;
    }
    let Some(first_row) = lines[end..].iter().take(HEAD_LOOKAHEAD).position(|l| is_grid_row(l, frame.body)) else {
        return false;
    };
    // The body runs on across label-only rows (a `Total` line over its
    // values, a section label): a few of them in a row do not end it.
    let mut body_bottom = next;
    let mut labels = 0;
    for l in &lines[end + first_row..] {
        if is_grid_row(l, frame.body) {
            body_bottom = first_y(l).map_or(body_bottom, |y| body_bottom.min(y));
            labels = 0;
        } else {
            labels += 1;
            if labels > MAX_BODY_LABEL_ROWS {
                break;
            }
        }
    }
    next - body_bottom > top - last
}

/// Whether a line is a table body row: several runs apart by cell-wide gaps,
/// mostly values (a directory line of names is no table row).
fn is_grid_row(line: &[Span], body: f64) -> bool {
    let tokens: Vec<&str> = line.iter().flat_map(|s| s.text.split_whitespace()).collect();
    let values = tokens.iter().filter(|t| is_value_token(t)).count();
    if (values as f64) < VALUE_ROW_SHARE * tokens.len() as f64 {
        return false;
    }
    let mut inks = line_inks(line);
    inks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    inks.windows(2).filter(|p| p[1].0 - p[0].1 >= CELL_GAP_EM * body).count() >= MIN_CELL_GAPS
}

#[cfg(test)]
#[path = "side_by_side_number_row_tests.rs"]
mod number_row_tests;
