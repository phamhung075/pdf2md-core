// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Open column-ruled frames: a table drawn with *interior* column rules only.
//!
//! Statistical releases often separate the value columns with vertical rules
//! but draw no outer left/right rule. The value block's true extent is stated
//! by the header rule capping the column rules: it runs past the outermost
//! column rule on each side by about one column width, and the outer value
//! columns sit in those overhangs. Without this the detector takes the first
//! and last column rules as the frame edges and cuts the outer value columns
//! (and the row labels further left) out of the table.
//!
//! The implied edge is adopted per side only when the capping rule's overhang
//! is column-sized (relative to the interior column pitch) and holds in-band
//! content; a closed frame whose header rule ends at its outer rules, or a
//! page-wide rule far past them, is left alone. When the left edge is implied,
//! the unruled row-label column to its left becomes the frame's stub column.

use super::rows::{build_row, cell_is_value, populated};
use super::{line_size, Frame};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::line_words;

/// A capping header rule lies within this distance of the band's top.
const CAP_RULE_Y_TOL_PT: f64 = 3.0;
/// Collinear horizontal pieces closer than this are one rule drawn in pieces
/// (producers break a header rule at every column-rule join).
const CAP_RULE_JOIN_GAP_PT: f64 = 1.5;
/// An overhang counts as one implied outer column when its width is within
/// this range of the median interior column width.
const OPEN_EDGE_MIN_FRAC: f64 = 0.5;
const OPEN_EDGE_MAX_FRAC: f64 = 1.6;
/// An overhang is an implied value column only when at least this many
/// in-band lines carry a value there (a header band over a body drawn below it
/// holds at most a column-number row).
const MIN_OVERHANG_VALUE_ROWS: usize = 2;
/// The stub column's edge sits this far left of its leftmost word.
const STUB_MARGIN_PT: f64 = 1.0;

/// Horizontal rules at `y` (within tolerance), joined into continuous runs
/// `(x0, x1)`.
fn cap_runs(horizontal_rules: &[(f64, f64, f64)], y: f64) -> Vec<(f64, f64)> {
    let mut pieces: Vec<(f64, f64)> = horizontal_rules
        .iter()
        .filter(|r| (r.0 - y).abs() <= CAP_RULE_Y_TOL_PT && r.2 > r.1)
        .map(|r| (r.1, r.2))
        .collect();
    pieces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for (a, b) in pieces {
        match runs.last_mut() {
            Some(last) if a <= last.1 + CAP_RULE_JOIN_GAP_PT => last.1 = last.1.max(b),
            _ => runs.push((a, b)),
        }
    }
    runs
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(v[v.len() / 2])
}

/// In-band lines holding a bare value whose centre lies between `x0` and `x1`.
fn value_rows(lines: &[Vec<Span>], x0: f64, x1: f64, lo: f64, hi: f64) -> usize {
    lines
        .iter()
        .filter(|l| l.first().is_some_and(|s| (lo..=hi).contains(&s.y)))
        .filter(|l| {
            line_words(l).iter().any(|w| {
                let c = 0.5 * (w.x0 + w.x1);
                c > x0 && c < x1 && cell_is_value(&w.text)
            })
        })
        .count()
}

/// Leftmost in-band word start left of `x`, if any.
fn stub_left(lines: &[Vec<Span>], x: f64, lo: f64, hi: f64) -> Option<f64> {
    lines
        .iter()
        .filter(|l| l.first().is_some_and(|s| (lo..=hi).contains(&s.y)))
        .flat_map(|l| line_words(l))
        .filter(|w| 0.5 * (w.x0 + w.x1) < x)
        .map(|w| w.x0)
        .reduce(f64::min)
}

/// The implied outer boundaries of a frame whose column rules `xs` (ascending)
/// are all interior. Returns the boundaries to prepend (stub edge, implied left
/// edge) and to append (implied right edge); both empty when the frame is not
/// open.
pub(super) fn open_edges(
    lines: &[Vec<Span>],
    xs: &[f64],
    lo: f64,
    hi: f64,
    horizontal_rules: &[(f64, f64, f64)],
) -> (Vec<f64>, Vec<f64>) {
    let none = (Vec::new(), Vec::new());
    let (Some(&first), Some(&last)) = (xs.first(), xs.last()) else {
        return none;
    };
    let Some(pitch) = median(xs.windows(2).map(|w| w[1] - w[0]).collect()) else {
        return none;
    };
    let column_sized = |w: f64| (OPEN_EDGE_MIN_FRAC * pitch..=OPEN_EDGE_MAX_FRAC * pitch).contains(&w);
    let Some((x0, x1)) = cap_runs(horizontal_rules, hi).into_iter().find(|&(a, b)| a < first && b > last) else {
        return none;
    };
    let mut left = Vec::new();
    if column_sized(first - x0) && value_rows(lines, x0, first, lo, hi) >= MIN_OVERHANG_VALUE_ROWS {
        if let Some(stub) = stub_left(lines, x0, lo, hi) {
            left.push(stub - STUB_MARGIN_PT);
        }
        left.push(x0);
    }
    let mut right = Vec::new();
    if column_sized(x1 - last) && value_rows(lines, last, x1, lo, hi) >= MIN_OVERHANG_VALUE_ROWS {
        right.push(x1);
    }
    (left, right)
}

/// An open frame no generic hit fed (a short block the word-gap scan rejects)
/// still builds its own table when at least this many in-band lines ...
const MIN_OPEN_TABULAR_ROWS: usize = 2;
/// ... each populate this many columns (a label and two values).
const MIN_OPEN_ROW_CELLS: usize = 3;

/// Is `frame` an open column-ruled table that may build without a generic
/// hit? The column rules plus the capping header rule are the table evidence;
/// the rows must still read as label-and-values lines.
pub(super) fn is_open_table(lines: &[Vec<Span>], frame: &Frame) -> bool {
    if !frame.open {
        return false;
    }
    let tabular = lines
        .iter()
        .filter(|l| l.first().is_some_and(|s| (frame.lo..=frame.hi).contains(&s.y)))
        .filter(|l| populated(&build_row(&line_words(l), line_size(l), &frame.boundaries)) >= MIN_OPEN_ROW_CELLS)
        .count();
    tabular >= MIN_OPEN_TABULAR_ROWS
}

#[cfg(test)]
#[path = "open_edges_tests.rs"]
mod tests;
