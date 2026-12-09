// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A side of a side-by-side band that is itself prose columns. On a page of
//! three prose columns either gutter leaves two of the columns on one side;
//! when the columns keep their own baselines, a visual line of that side
//! holds the rows of both columns that happen to share a baseline and the
//! next holds a row of one of them only, so the side as a whole reads as
//! ragged, half-measure lines (no prose) even though each of its columns is
//! running text. The side is split again at a gutter that runs through all
//! its lines; when every resulting column is prose, so is the side (its own
//! split is made when the side is rendered, `render_regions`).
//!
//! A borderless table of wordy text cells looks the same, column for column;
//! but its rows start on one baseline across the columns, each after a row
//! gap in every column, where the paragraphs of prose columns break apart.
//! Columns whose blocks start together are a table's, not prose.

use super::*;

/// Gutters searched inside one side: a side of a band holds at most this many
/// further levels of columns (three columns need one, four two).
const MAX_NESTED_SPLITS: usize = 2;
/// A line set more than this many of its column's leadings below the line
/// above starts a block of that column (a paragraph, a table row).
const BLOCK_GAP_LEADINGS: f64 = 1.3;
/// Columns share rows when at least this many of their blocks start on one
/// baseline (the top line aside) ...
const MIN_SHARED_ROWS: usize = 2;
/// ... and at least this share of the blocks of the column with fewer.
const SHARED_ROW_SHARE: f64 = 0.5;

/// Whether a side of a band reads as running prose: one prose column, or
/// prose columns split by a gutter clear in every one of its lines.
pub(super) fn reads_as_prose_columns(rows: &[Vec<Span>], frame: &Frame) -> bool {
    prose_columns(rows, frame, MAX_NESTED_SPLITS)
}

fn prose_columns(rows: &[Vec<Span>], frame: &Frame, depth: usize) -> bool {
    if is_prose(rows) {
        return true;
    }
    if depth == 0 || rows.len() < 2 * MIN_SIDE_LINES {
        return false;
    }
    let inks: Vec<(f64, f64)> = rows.iter().flat_map(|l| line_inks(l)).collect();
    let x0 = inks.iter().map(|e| e.0).fold(f64::INFINITY, f64::min);
    let x1 = inks.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
    if !(x1 > x0) {
        return false;
    }
    let side = Frame { x0, x1, ..*frame };
    let mut free = side.gutters(&[(x0, x1)]);
    for l in rows {
        free = side.cut(&free, l);
        if free.is_empty() {
            return false;
        }
    }
    free.iter().any(|&(lo, hi)| {
        let (left, right) = split_lines(rows, 0.5 * (lo + hi));
        left.len() >= MIN_SIDE_LINES
            && right.len() >= MIN_SIDE_LINES
            && !share_rows(&left, &right)
            && prose_columns(&left, frame, depth - 1)
            && prose_columns(&right, frame, depth - 1)
    })
}

/// Baseline of a line: that of its longest run (a raised marker aside).
fn baseline(line: &[Span]) -> Option<f64> {
    line.iter().filter(|s| !s.text.trim().is_empty()).max_by_key(|s| s.text.trim().chars().count()).map(|s| s.y)
}

/// Baselines of the lines of a column that start a block: set more than
/// `BLOCK_GAP_LEADINGS` of the column's (median) leading below the line above.
fn block_starts(rows: &[Vec<Span>]) -> Vec<f64> {
    let ys: Vec<f64> = rows.iter().filter_map(|l| baseline(l)).collect();
    let mut steps: Vec<f64> = ys.windows(2).map(|p| p[0] - p[1]).filter(|d| *d > BASELINE_TOL).collect();
    if steps.is_empty() {
        return Vec::new();
    }
    steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let leading = steps[steps.len() / 2];
    ys.windows(2).filter(|p| p[0] - p[1] > BLOCK_GAP_LEADINGS * leading).map(|p| p[1]).collect()
}

/// Whether two columns are a table's: enough of their blocks start on one
/// baseline (`MIN_SHARED_ROWS`, `SHARED_ROW_SHARE`).
fn share_rows(left: &[Vec<Span>], right: &[Vec<Span>]) -> bool {
    let (a, b) = (block_starts(left), block_starts(right));
    let shared = a.iter().filter(|y| b.iter().any(|z| (*y - z).abs() < BASELINE_TOL)).count();
    shared >= MIN_SHARED_ROWS && shared as f64 >= SHARED_ROW_SHARE * a.len().min(b.len()) as f64
}
