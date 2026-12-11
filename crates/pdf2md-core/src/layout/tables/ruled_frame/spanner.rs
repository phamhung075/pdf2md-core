// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Spanner header lines: a unit or period caption ("Percent change from
//! preceding month") centred over several value columns, directly above the
//! frame's body. It is one continuous text run that crosses column boundaries,
//! so it fills a single cell and fails the several-columns header test; yet it
//! belongs to the header band, and the column-header line above it must still
//! be reached by the header walk.

use super::super::rulers::WordTok;
use super::super::ledger::column_of;
use super::rows::cell_is_value;
use super::EDGE_EPS_PT;
use crate::layout::glyph_stream::Span;
use crate::layout::tables::header_rows::fold_header_lines;

/// Gaps up to this many em join words into one text run (a word space).
const RUN_GAP_EM: f64 = 0.5;
/// A spanner caption holds at most this many words.
const MAX_SPANNER_WORDS: usize = 8;

/// The spanner row of a line (`words`, text `size`) over the frame's value
/// columns, or `None` when the line is not one. A spanner holds one text run
/// that lies within the value columns (it starts right of the first column,
/// ends inside the frame) and crosses at least one interior boundary; any other
/// text sits in the first (stub) column; text outside the frame is ignored.
/// No run may be a bare value. The run is
/// one cell, in the column where it starts, so a caption the producer spaced
/// wide is not cut at a boundary.
pub(super) fn spanner_row(words: &[WordTok], size: f64, boundaries: &[f64]) -> Option<Vec<String>> {
    let n = boundaries.len();
    if n < 4 {
        return None;
    }
    let (left, stub_end, right) = (boundaries[0], boundaries[1], boundaries[n - 1]);
    let interior = &boundaries[1..n - 1];
    // Words wholly outside the frame belong to the surrounding flow (a
    // neighbouring table's caption on the same baseline), as in `build_row`.
    let mut sorted: Vec<&WordTok> = words.iter().filter(|w| w.x1 > left + EDGE_EPS_PT && w.x0 < right - EDGE_EPS_PT).collect();
    sorted.sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal));
    let mut runs: Vec<(f64, f64, String)> = Vec::new();
    for w in sorted {
        match runs.last_mut() {
            Some(r) if w.x0 - r.1 <= RUN_GAP_EM * size.max(0.1) => {
                r.1 = r.1.max(w.x1);
                r.2.push(' ');
                r.2.push_str(&w.text);
            }
            _ => runs.push((w.x0, w.x1, w.text.clone())),
        }
    }
    let crosses = |x0: f64, x1: f64| interior.iter().any(|&b| b > x0 + EDGE_EPS_PT && b < x1 - EDGE_EPS_PT);
    let mut row = vec![String::new(); n - 1];
    let mut spanners = 0usize;
    for (x0, x1, text) in &runs {
        if cell_is_value(text) {
            return None;
        }
        let in_values = *x0 >= stub_end - EDGE_EPS_PT && *x1 <= right + EDGE_EPS_PT;
        let col = if in_values && crosses(*x0, *x1) && text.split_whitespace().count() <= MAX_SPANNER_WORDS {
            spanners += 1;
            column_of(x0 + EDGE_EPS_PT, interior)
        } else if 0.5 * (x0 + x1) < stub_end {
            0
        } else {
            return None;
        };
        if !row[col].is_empty() {
            row[col].push(' ');
        }
        row[col].push_str(text);
    }
    (spanners == 1).then_some(row)
}

/// Fold the header band into rows like [`fold_header_lines`], except that each
/// spanner line (`spanners` holds their line indices and rows) is its own row:
/// folded into the column-header line above it, the caption would read as part
/// of the first value column's header.
pub(super) fn fold_header_with_spanners(
    lines: &[Vec<Span>],
    header: &[(usize, Vec<String>)],
    spanners: &[(usize, Vec<String>)],
    natural_pitch: f64,
) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut group: Vec<(usize, Vec<String>)> = Vec::new();
    for h in header {
        if let Some((_, row)) = spanners.iter().find(|s| s.0 == h.0) {
            rows.extend(fold_header_lines(lines, &group, natural_pitch));
            group.clear();
            rows.push(row.clone());
        } else {
            group.push(h.clone());
        }
    }
    rows.extend(fold_header_lines(lines, &group, natural_pitch));
    rows
}
