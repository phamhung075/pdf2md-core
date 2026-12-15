// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Stage 3 & Stage 3b ruler scanning, grid alignment, and column corridor analysis.

use super::*;

/// Whether word `i` may testify that its own centre is a column position: it
/// must be either the row's leading word or its own cell, separated from both
/// neighbours by a column gutter. An interior word of a multi-word cell can
/// never be a centred column on its own.
pub(super) fn word_may_define_center(row: &RowInfo, i: usize, min_gutter: f64) -> bool {
    let words = &row.words;
    let sep_left = i == 0 || words[i].x0 - words[i - 1].x1 >= min_gutter;
    let sep_right = i + 1 >= words.len() || words[i + 1].x0 - words[i].x1 >= min_gutter;
    sep_left && sep_right
}

/// Centres of words that are their own cell, clustered across rows, for
/// columns that are neither left- nor right-aligned.
///
/// The start and end passes each need a shared edge; a column whose values are
/// *centred* in their cell (a common layout for numeric totals: "34155",
/// "1146" and "3,40 %" share neither a left nor a right edge, only a centre)
/// produces no ruler from either, so the whole grid is silently dropped to
/// plain text. A centre candidate is kept only when it spans >= 2 rows AND its
/// words are not already anchored by a start or end ruler — a left/right
/// aligned column whose values happen to be equal-width would otherwise gain a
/// redundant ruler that splits the column.
pub(super) fn center_rulers(
    info: &[RowInfo],
    window_rows: &[usize],
    tol: f64,
    min_gutter: f64,
    start_rulers: &[f64],
    end_rulers: &[f64],
) -> Vec<f64> {
    let mut points: Vec<(f64, usize, f64, f64)> = Vec::new();
    for &ri in window_rows {
        let row = &info[ri];
        for i in 0..row.words.len() {
            if word_may_define_center(row, i, min_gutter) {
                let w = &row.words[i];
                points.push((0.5 * (w.x0 + w.x1), ri, w.x0, w.x1));
            }
        }
    }
    if points.len() < 2 {
        return Vec::new();
    }
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut out = Vec::new();
    let mut first = 0usize;
    for cluster in clusters(points.iter().map(|p| (p.0, p.1)), tol) {
        let members = &points[first..first + cluster.len];
        first += cluster.len;
        let anchored = |&&(_, _, x0, x1): &&(f64, usize, f64, f64)| {
            sorted_has_near(start_rulers, x0, tol * 1.5) || sorted_has_near(end_rulers, x1, tol * 1.5)
        };
        if cluster.shared && members.iter().filter(anchored).count() * 2 <= members.len() {
            out.push(cluster.mean);
        }
    }
    out
}

/// Table column rulers in rows lo..=hi (inclusive): x positions that appear
/// in at least 2 rows within tolerance, spaced by at least min_gutter.
///
/// Three independent clustering passes feed the candidate list: word *starts*
/// (left-aligned columns — descriptions, names, dates), word *ends*
/// (right-aligned columns — quantities, unit prices, Montant HT/TVA/TTC), and
/// word *centres* (centred value columns — see `center_rulers`).
/// A purely start-based scan misses financial tables entirely: "145,50 €",
/// "9,20 €", and "1 200,00 €" have wildly different `x0` (their digit counts
/// differ) but a common `x1` (they're right-aligned to the column edge), so
/// only the end-based pass produces a ruler for that column at all.
///
/// A candidate ruler is dropped if any word in the window *straddles* it
/// (starts strictly to its left and ends strictly to its right). Such an x is
/// not a column boundary — it is an interior word-start of a multi-word cell
/// (e.g. a long line-item description like "Base - 03kVA - du 17/05/25 au
/// 31/07/25"), which would otherwise fragment that single cell into bogus
/// columns and, worse, make the whole window fail the downstream straddle
/// check. A genuine column edge can never be cut through by text, so this
/// pruning can only remove spurious rulers; it never removes a ruler from a
/// table that the caller would already accept (such tables already pass the
/// same straddle test for every interior ruler).
///
/// A row that has no column-like spacing of its own — every one of its words
/// sits within one ordinary word-space of the next, i.e. it reads as a single
/// flowing sentence rather than separate cells — is exempt from vetoing any
/// ruler this way (see `RowFacts::straddle`). Such a row is typically a wrapped
/// continuation of a multi-line description (e.g. "Période de 01/12/2018 au
/// 31/12/2018" following an item row with real numeric columns): it has no
/// aligned cells of its own, so it says nothing about where the table's real
/// column boundaries are, and letting it veto every candidate — as a naive
/// straddle check would — silently drops the whole table to plain text even
/// though every numeric row agrees on the columns.
pub fn table_rulers(info: &[RowInfo], tol: f64, lo: usize, hi: usize, min_gutter: f64) -> Vec<f64> {
    // Preserve the original (strict) public behaviour; callers that want the
    // relaxed merged-cell veto ask a `RulerWindow` for it.
    if hi <= lo {
        return Vec::new();
    }
    RowIndex::new(info, tol).window(lo, hi, min_gutter, false).rulers().to_vec()
}
