// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column bounds between two right-aligned value columns.
//!
//! A word is filed into the column whose bounds hold its start, each bound
//! halfway between two rulers. Two adjacent right-aligned value columns whose
//! values vary in width have no shared start, so each is marked only by its
//! right edge: the halfway bound between those two edges lies inside the
//! second column, and its widest values ("1 068 246" under narrower ones)
//! start left of it and are filed into the column before. Nothing in the
//! first column reaches past its own right edge, so the bound between the two
//! columns is that edge, as long as every word starting between the two
//! edges ends on the second (no column without a ruler of its own between).
//! Where the halfway bound already keeps those words together it stays.

use crate::layout::tables::rulers::{RowInfo, WordTok};

/// Two words of a row at least this many ems apart are separate values, not
/// one value's words (the word space `assign_columns_within` tests).
const WORD_SPACE_EM: f64 = 0.65;

/// Is `w` a footnote letter left on its own (one lowercase letter, as on a
/// wrapped label's first line whose values sit on the next)? It marks a
/// value, it does not start a column.
pub(super) fn is_lone_mark(w: &WordTok) -> bool {
    let mut chars = w.text.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_lowercase())
}

/// Is ruler `r` a right edge only: some row's word ends on it, none starts on
/// it (a lone footnote letter starting there does not count)?
fn is_right_edge_only(info: &[RowInfo], rows: &[usize], r: f64, tol: f64) -> bool {
    let near = |x: f64| (x - r).abs() <= tol;
    let rows = || rows.iter().map(|&ri| &info[ri]);
    rows().any(|row| row.ends.iter().any(|&e| near(e)))
        && !rows().any(|row| row.words.iter().any(|w| near(w.x0) && !is_lone_mark(w)))
}

/// Does the halfway bound between right edges `e1` and `e2` split the column
/// right-aligned on `e2`: every word of `rows` starting between the edges
/// (a lone footnote letter aside) ends on `e2` (no column without a ruler of
/// its own between them), and
/// those words start on both sides of the halfway bound?
fn halves_edge_column(info: &[RowInfo], rows: &[usize], e1: f64, e2: f64, tol: f64) -> bool {
    let mid = 0.5 * (e1 + e2);
    let words: Vec<_> = rows.iter().flat_map(|&ri| info[ri].words.iter()).filter(|w| w.x0 > e1 && w.x0 < e2 && !is_lone_mark(w)).collect();
    words.iter().all(|w| (w.x1 - e2).abs() <= tol) && words.iter().any(|w| w.x0 < mid) && words.iter().any(|w| w.x0 >= mid)
}

/// Does the edge bound of pair `i` (its halfway point `mid`) move a word into
/// a cell that already holds another, separate word of the same row?
fn fuses_a_row(info: &[RowInfo], rows: &[usize], bounds: &[f64], i: usize, mid: f64) -> bool {
    let (lo, hi) = (bounds[i], bounds.get(i + 1).copied().unwrap_or(f64::INFINITY));
    rows.iter().map(|&ri| &info[ri]).any(|row| {
        let cell: Vec<&WordTok> = row.words.iter().filter(|w| w.x0 >= lo && w.x0 < hi).collect();
        let moved = cell.iter().any(|w| w.x0 < mid);
        let apart = cell.windows(2).any(|p| p[1].x0 - p[0].x1 >= WORD_SPACE_EM * row.size.max(0.1));
        moved && apart
    })
}

/// The bounds between the columns `rulers` open over the window `rows`: the
/// halfway point between two rulers, except where it would split the column
/// right-aligned on the second of two right edges, where the first edge
/// itself is the bound, unless that edge would file a value into a cell
/// already holding another value of its row (right to left, so a bound kept
/// halfway is seen by the pair before it).
pub(super) fn window_bounds(info: &[RowInfo], rows: &[usize], rulers: &[f64], tol: f64) -> Vec<f64> {
    let edge: Vec<bool> = rulers.iter().map(|&r| is_right_edge_only(info, rows, r, tol)).collect();
    let mids: Vec<f64> = rulers.windows(2).map(|p| 0.5 * (p[0] + p[1])).collect();
    let mut bounds = mids.clone();
    for i in (0..mids.len()).rev() {
        let (e1, e2) = (rulers[i], rulers[i + 1]);
        if edge[i] && edge[i + 1] && halves_edge_column(info, rows, e1, e2, tol) {
            bounds[i] = e1 + tol;
            if fuses_a_row(info, rows, &bounds, i, mids[i]) {
                bounds[i] = mids[i];
            }
        }
    }
    bounds
}

#[cfg(test)]
#[path = "value_bounds_tests.rs"]
mod tests;
