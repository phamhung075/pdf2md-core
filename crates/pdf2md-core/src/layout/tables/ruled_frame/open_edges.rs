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
//!
//! A boxed header states the edges lower down: the row-label head is a box of
//! its own spanning the header rows, so the group heads' bottom rule (the
//! band's top) starts *at* the first column rule and implies nothing on the
//! left, and only the header's bottom rule — or the rule closing the body —
//! runs the table's full width. [`restored_edges`] reads every in-band rule
//! crossing all the column rules, nearest overhang first per side; on the left
//! the overhang may also be the row-label stub itself, however wide (one label
//! run per line, enclosed by the rule). These restored edges only widen the
//! table the frame builds: whether it builds is still judged on the frame
//! without them (see [`super::Frame::as_built`]).

use super::rows::{build_row, cell_is_value, populated};
use super::{line_size, Frame};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{line_words, WordTok};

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
/// An in-band rule crosses the column rules when it reaches each outer column
/// rule to within this distance (a box's rule stops at the stroke's edge).
const CROSS_TOL_PT: f64 = 1.5;
/// A stub overhang is the row-label column when at least this many in-band
/// lines carry a label there ...
const MIN_STUB_LABEL_ROWS: usize = 2;
/// ... and no line's stub text holds a gap wider than this many text sizes
/// (two cells: the strip is more than one label column).
const STUB_MAX_GAP_SIZES: f64 = 1.0;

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

/// In-band lines holding, between `x0` and `x1`, a mark the same line also
/// carries between the column rules `first` and `last` (a rank column's "(X)"
/// repeated in the row's other rank columns): a column of the table's own
/// marks, though no value.
fn repeated_mark_rows(lines: &[Vec<Span>], x0: f64, x1: f64, first: f64, last: f64, lo: f64, hi: f64) -> usize {
    let centre = |w: &WordTok| 0.5 * (w.x0 + w.x1);
    lines
        .iter()
        .filter(|l| l.first().is_some_and(|s| (lo..=hi).contains(&s.y)))
        .filter(|l| {
            let words = line_words(l);
            words.iter().any(|w| {
                (x0..x1).contains(&centre(w)) && words.iter().any(|v| (first..last).contains(&centre(v)) && v.text == w.text)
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

/// Every run of a horizontal rule inside the band `lo..=hi` (within the cap
/// tolerance) that crosses all the column rules `first..=last`.
fn crossing_runs(horizontal_rules: &[(f64, f64, f64)], first: f64, last: f64, lo: f64, hi: f64) -> Vec<(f64, f64)> {
    let mut ys: Vec<f64> = horizontal_rules
        .iter()
        .map(|r| r.0)
        .filter(|y| (lo - CAP_RULE_Y_TOL_PT..=hi + CAP_RULE_Y_TOL_PT).contains(y))
        .collect();
    ys.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    ys.dedup();
    ys.into_iter()
        .flat_map(|y| cap_runs(horizontal_rules, y))
        .filter(|&(a, b)| a <= first + CROSS_TOL_PT && b >= last - CROSS_TOL_PT)
        .collect()
}

/// The overhang ends among `ends` beyond `edge` (direction `dir`: -1 left,
/// +1 right), nearest first: a page-wide rule further out never wins over the
/// table's own rule.
fn overhangs(ends: impl Iterator<Item = f64>, edge: f64, dir: f64) -> Vec<f64> {
    let mut v: Vec<f64> = ends.filter(|&x| dir * (x - edge) > 0.0).collect();
    v.sort_by(|a, b| (dir * (a - edge)).partial_cmp(&(dir * (b - edge))).unwrap_or(std::cmp::Ordering::Equal));
    v
}

/// Is the strip `x0..first` the frame's row-label stub? At least
/// [`MIN_STUB_LABEL_ROWS`] in-band lines label it, each line's strip text is
/// one run (a single column), and no in-band word starts left of `x0` (the
/// rule encloses the labels; a word straddling its end is not enclosed).
fn is_label_stub(lines: &[Vec<Span>], x0: f64, first: f64, lo: f64, hi: f64) -> bool {
    let mut labels = 0;
    for l in lines.iter().filter(|l| l.first().is_some_and(|s| (lo..=hi).contains(&s.y))) {
        let words = line_words(l);
        if words.iter().any(|w| w.x0 < x0 - CROSS_TOL_PT) {
            return false;
        }
        let strip: Vec<_> = words.iter().filter(|w| 0.5 * (w.x0 + w.x1) < first).collect();
        let max_gap = STUB_MAX_GAP_SIZES * line_size(l);
        if strip.windows(2).any(|p| p[1].x0 - p[0].x1 > max_gap) {
            return false;
        }
        let text: Vec<&str> = strip.iter().map(|w| w.text.as_str()).collect();
        if !text.is_empty() && !cell_is_value(&text.join(" ")) {
            labels += 1;
        }
    }
    labels >= MIN_STUB_LABEL_ROWS
}

/// The outer boundaries the in-band crossing rules restore to a frame whose
/// column rules `xs` (ascending) leave a side open (see the module docs): the
/// boundaries to prepend (stub edge, left edge) and to append (right edge).
pub(super) fn restored_edges(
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
    let value_column = |a: f64, b: f64| {
        let w = b - a;
        (OPEN_EDGE_MIN_FRAC * pitch..=OPEN_EDGE_MAX_FRAC * pitch).contains(&w)
            && (value_rows(lines, a, b, lo, hi) >= MIN_OVERHANG_VALUE_ROWS
                || repeated_mark_rows(lines, a, b, first, last, lo, hi) >= MIN_OVERHANG_VALUE_ROWS)
    };
    let runs = crossing_runs(horizontal_rules, first, last, lo, hi);
    let mut left = Vec::new();
    for x0 in overhangs(runs.iter().map(|r| r.0), first, -1.0) {
        if value_column(x0, first) {
            if let Some(stub) = stub_left(lines, x0, lo, hi) {
                left.push(stub - STUB_MARGIN_PT);
            }
            left.push(x0);
            break;
        }
        if is_label_stub(lines, x0, first, lo, hi) {
            left.push(x0);
            break;
        }
    }
    let right = overhangs(runs.iter().map(|r| r.1), last, 1.0).into_iter().find(|&x1| value_column(last, x1));
    (left, right.into_iter().collect())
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

impl Frame {
    /// The frame a table is built on: its boundaries widened by the restored
    /// outer edges. Whether the frame builds — and over which hits — is judged
    /// on the frame its rules state, so a restored edge changes only which
    /// outer columns the built table keeps (the row labels and the last value
    /// column of a boxed-header table), not the decisions taken on it.
    pub(super) fn as_built(&self) -> Frame {
        let (left, right) = &self.restored;
        if left.is_empty() && right.is_empty() {
            return self.clone();
        }
        let band = (self.lo, self.hi);
        let mut f = self.clone();
        f.boundaries = left.iter().chain(&self.boundaries).chain(right).copied().collect();
        f.rule_spans = left.iter().map(|_| band).chain(self.rule_spans.iter().copied()).chain(right.iter().map(|_| band)).collect();
        f.gutters = self.gutters.iter().map(|g| g + left.len()).collect();
        f.open = true;
        f.restored = (Vec::new(), Vec::new());
        f
    }
}

#[cfg(test)]
#[path = "open_edges_tests.rs"]
mod tests;
