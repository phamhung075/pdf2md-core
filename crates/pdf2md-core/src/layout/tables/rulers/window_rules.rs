// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Window-level veto predicates for the strict ruler grid scan.

use super::*;

/// Gap below which two adjacent populated cells read as one wrapped/flowing
/// cell rather than two tabular columns (in units of the row's font size).
const FLOWING_GAP_RATIO: f64 = 0.65;

/// Rows whose bucket layout holds at least two non-empty cells.
pub(super) fn count_multi_col_rows(info: &[RowInfo], win_rows: &[usize], rulers: &[f64]) -> usize {
    let columns = ColumnBounds::between(rulers);
    win_rows
        .iter()
        .filter(|&&i| {
            let filled = info[i].words.iter().filter(|w| !w.text.trim().is_empty());
            let mut cols = filled.map(|w| columns.of(w.x0));
            cols.next().is_some_and(|first| cols.any(|col| col != first))
        })
        .count()
}

/// Rows carrying at least one tight adjacent cell pair (a wrapped/flowing row).
pub(super) fn count_flowing_rows(info: &[RowInfo], win_rows: &[usize], rulers: &[f64]) -> usize {
    win_rows
        .iter()
        .filter(|&&ri| cell_gaps(info, ri, rulers).any(|(_, gap)| gap < FLOWING_GAP_RATIO * info[ri].size))
        .count()
}

/// The gaps between adjacent columns that both hold text in row `ri`, as
/// `(left column, gap)`.
fn cell_gaps(info: &[RowInfo], ri: usize, rulers: &[f64]) -> impl Iterator<Item = (usize, f64)> {
    let cells: Vec<Option<(f64, f64)>> = bucket_words(info, ri, rulers)
        .into_iter()
        .map(|cell| Some((cell.first()?.x0, cell.last()?.x1)))
        .collect();
    (1..cells.len()).filter_map(move |c| Some((c - 1, cells[c]?.0 - cells[c - 1]?.1)))
}

/// True when a majority of measured column boundaries are separated by a wide
/// gutter across the window (a genuine tabular grid even if some rows flow).
pub(super) fn has_wide_column_majority(
    info: &[RowInfo],
    win_rows: &[usize],
    rulers: &[f64],
) -> bool {
    if rulers.len() < 3 {
        return false;
    }
    // Rows that measure each boundary, and those whose gap there is wide.
    let mut boundaries = vec![(0usize, 0usize); rulers.len() - 1];
    for &ri in win_rows {
        for (c, gap) in cell_gaps(info, ri, rulers) {
            boundaries[c].0 += 1;
            boundaries[c].1 += usize::from(gap >= FLOWING_GAP_RATIO * info[ri].size);
        }
    }
    let measured = boundaries.iter().filter(|(total, _)| *total > 0);
    let wide_boundaries = measured.clone().filter(|(total, wide)| wide * 2 >= *total).count();
    let measured_boundaries = measured.count();
    measured_boundaries > 0 && wide_boundaries * 2 >= measured_boundaries
}

/// Two rows share a stub edge when their left edges lie within this many
/// ruler tolerances.
const STUB_EDGE_TOL_MULT: f64 = 1.5;

/// The table the strict scan emitted last in a band: the band position right
/// after it and its rows' left edges.
#[derive(Default)]
pub(super) struct TableAbove {
    pub end: usize,
    pub lefts: Vec<f64>,
}

/// Lowest band position the header climb from seed `lo` may reach. A seed set
/// apart from the table above (a band label between) whose stub edge that
/// table's rows share is the next block of one statistical table: the climb
/// stops at that table's end instead of re-annexing its body. A table above
/// that never reaches the seed's stub edge is a header (labels, column
/// numbers over the value columns only) the body below may still claim, and
/// a seed right below the table above continues it.
pub(super) fn header_climb_floor(info: &[RowInfo], band: &[usize], lo: usize, above: &TableAbove, tol: f64) -> usize {
    let near = |a: f64, b: f64| (a - b).abs() <= STUB_EDGE_TOL_MULT * tol;
    let shares_stub = info[band[lo]].starts.first().is_some_and(|&x| above.lefts.iter().any(|&l| near(l, x)));
    if lo > above.end && shares_stub { above.end } else { 0 }
}

/// Indents a hierarchical stub sets its labels at, each shared by at least
/// [`MIN_ROWS_PER_INDENT`] rows.
const MIN_STUB_LEVELS: usize = 2;
const MIN_ROWS_PER_INDENT: usize = 2;

/// The window's rulers with the stub column's left edge in front when no
/// ruler marks it. A stub whose labels are indented by hierarchy level
/// (region, subregion, economy) starts on no shared edge: every candidate
/// edge is crossed by a less indented label and vetoed, so the first ruler is
/// the first value column's, and the labels are bucketed with that column's
/// values. When the rows start at two shared indents or more, the leftmost
/// row start, a column gutter clear of the first ruler, is the stub's edge.
/// One indent shared by most rows with a less indented parent label left of
/// it is such a stub too. Labels that merely end together (right-aligned
/// chart labels) start at as many places as there are rows, and share no
/// indent.
pub(super) fn with_stub_edge(info: &[RowInfo], rows: &[usize], mut rulers: Vec<f64>, min_gutter: f64, tol: f64) -> Vec<f64> {
    let Some(&first) = rulers.first() else { return rulers };
    let starts: Vec<f64> = rows.iter().filter_map(|&ri| info[ri].starts.first().copied()).filter(|&x| x < first - min_gutter).collect();
    let shared = |x: f64| starts.iter().filter(|&&s| (s - x).abs() <= tol).count() >= MIN_ROWS_PER_INDENT;
    let mut indents: Vec<f64> = starts.iter().copied().filter(|&x| shared(x)).collect();
    indents.sort_by(f64::total_cmp);
    indents.dedup_by(|a, b| (*a - *b).abs() <= tol);
    let left = starts.iter().copied().fold(f64::INFINITY, f64::min);
    // One indent shared by most rows under a less indented parent label
    // (economies under the one subregion of the window) is two levels too.
    let majority = |x: f64| 2 * starts.iter().filter(|&&s| (s - x).abs() <= tol).count() > starts.len();
    let under_parent = matches!(indents.as_slice(), [x] if majority(*x) && left < x - tol);
    if indents.len() >= MIN_STUB_LEVELS || under_parent {
        rulers.insert(0, left);
    }
    rulers
}
