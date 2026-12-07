// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Edge-row trimming for the two-column projection: a straddle-free run that
//! fails the column gates as a whole is retried without a few rows at its ends.

use super::*;

/// Most rows trimmed from each end of a straddle-free run when the whole run
/// fails the column gates. A run's edge rows are where a neighbouring block
/// slips into the corridor without crossing it (a chart's label row above the
/// right column, a caption under the left one); its start x then breaks the
/// facing column's shared edge and rejected an otherwise clean block.
pub(super) const PROJECTION_MAX_EDGE_TRIM: usize = 6;

/// Whether [`projection_columns_region`] may retry a rejected run with its
/// edge rows trimmed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum EdgeTrim {
    /// Reading order: retry a rejected run without its edge rows.
    Allowed,
    /// The table scanner bands the page's own geometry and must not have rows
    /// dropped from a run's edges to make it split.
    Never,
}

/// A columns split of rows `start..=end`: `(start, end, left, right)`.
pub(super) type RunSplit = (usize, usize, Vec<Vec<Span>>, Vec<Vec<Span>>);

/// One run split at `gx` once, so every trimmed window is judged on slices of
/// it instead of re-partitioning (and re-cloning) the rows per window.
struct RunSides {
    /// Non-empty left / right parts of the run's rows, in row order.
    left: Vec<Vec<Span>>,
    right: Vec<Vec<Span>>,
    /// `left_at[i]`: how many of `left` come from rows before row `i`
    /// (length `rows + 1`); likewise `right_at`.
    left_at: Vec<usize>,
    right_at: Vec<usize>,
    /// Per row: right end of its left part, left start of its right part.
    left_end: Vec<f64>,
    right_start: Vec<f64>,
    /// Whether every row that no trim removes has a clean left / right part.
    left_core_clean: bool,
    right_core_clean: bool,
}

impl RunSides {
    fn new(rows: &[Vec<Span>], gx: f64) -> Self {
        let n = rows.len();
        let core = PROJECTION_MAX_EDGE_TRIM..n.saturating_sub(PROJECTION_MAX_EDGE_TRIM);
        let mut sides = RunSides {
            left: Vec::new(),
            right: Vec::new(),
            left_at: Vec::with_capacity(n + 1),
            right_at: Vec::with_capacity(n + 1),
            left_end: Vec::with_capacity(n),
            right_start: Vec::with_capacity(n),
            left_core_clean: true,
            right_core_clean: true,
        };
        for (i, line) in rows.iter().enumerate() {
            sides.left_at.push(sides.left.len());
            sides.right_at.push(sides.right.len());
            let (l, r): (Vec<Span>, Vec<Span>) = line.iter().cloned().partition(|s| s.x < gx);
            sides.left_end.push(l.iter().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max));
            sides.right_start.push(r.iter().map(|s| s.x).fold(f64::INFINITY, f64::min));
            if core.contains(&i) {
                sides.left_core_clean &= rows_are_clean(std::slice::from_ref(&l));
                sides.right_core_clean &= rows_are_clean(std::slice::from_ref(&r));
            }
            if !l.is_empty() {
                sides.left.push(l);
            }
            if !r.is_empty() {
                sides.right.push(r);
            }
        }
        sides.left_at.push(sides.left.len());
        sides.right_at.push(sides.right.len());
        sides
    }

    /// Whether any trimmed window could pass [`columns_pass`]. A window's
    /// sides are contiguous sub-runs of the whole run's sides, and the gates
    /// need three rows on each side, a wrapped-prose side and a side whose
    /// every row is clean. So no window can pass when a side of the whole run
    /// holds fewer than three rows (`gx` at a page margin), when neither side
    /// wraps, or when both sides carry an unclean row among the core rows that
    /// no trim removes (a table cut at one of its cell gutters).
    fn trim_can_help(&self) -> bool {
        self.left.len() >= 3
            && self.right.len() >= 3
            && (self.left_core_clean || self.right_core_clean)
            && (wrapped_prose(&self.left) || wrapped_prose(&self.right))
    }

    /// [`split_run`] on rows `s..=e` (run-relative) of `rows`.
    fn split_window(&self, rows: &[Vec<Span>], s: usize, e: usize) -> Option<(Vec<Vec<Span>>, Vec<Vec<Span>>)> {
        let left_end = self.left_end[s..=e].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let right_start = self.right_start[s..=e].iter().copied().fold(f64::INFINITY, f64::min);
        if !(left_end < right_start) {
            return None;
        }
        let snap = 0.5 * (left_end + right_start);
        let window = &rows[s..=e];
        if window.iter().any(|l| straddles(l, snap)) {
            return None;
        }
        let left = &self.left[self.left_at[s]..self.left_at[e + 1]];
        let right = &self.right[self.right_at[s]..self.right_at[e + 1]];
        columns_pass(window, left, right, left_end, right_start).then(|| (left.to_vec(), right.to_vec()))
    }
}

/// Split the straddle-free run `start..=end` at `gx`. When the whole run fails
/// (and `trim` allows it), retry with up to [`PROJECTION_MAX_EDGE_TRIM`] rows
/// trimmed off either end; the least-trimmed accepted window wins. A run that
/// no window can rescue ([`RunSides::trim_can_help`]) is not retried:
/// retrying every rejected run at every candidate gutter (a page margin is
/// one, and the whole page is its run) multiplied the conversion time of
/// whole documents.
pub(super) fn split_trimmed_run(
    lines: &[Vec<Span>],
    start: usize,
    end: usize,
    gx: f64,
    trim: EdgeTrim,
) -> Option<RunSplit> {
    let rows = &lines[start..=end];
    if let Some((left, right)) = split_run(rows, gx) {
        return Some((start, end, left, right));
    }
    if trim == EdgeTrim::Never || rows.len() <= PROJECTION_MIN_RUN_ROWS {
        return None;
    }
    let sides = RunSides::new(rows, gx);
    if !sides.trim_can_help() {
        return None;
    }
    let last = rows.len() - 1;
    for total in 1..=2 * PROJECTION_MAX_EDGE_TRIM {
        for head in 0..=total.min(PROJECTION_MAX_EDGE_TRIM) {
            let tail = total - head;
            if tail > PROJECTION_MAX_EDGE_TRIM || head + tail + PROJECTION_MIN_RUN_ROWS > rows.len() {
                continue;
            }
            if let Some((left, right)) = sides.split_window(rows, head, last - tail) {
                return Some((start + head, start + last - tail, left, right));
            }
        }
    }
    None
}
