// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Side-by-side box gutters inside a detected frame.
//!
//! Two ruled tables drawn side by side share their row band, so their vertical
//! rules chain into one candidate frame whose columns run across both tables:
//! the left table's right border and the right table's left border bound an
//! empty "column" that is really the white gutter between two boxes. Treating
//! that frame as one table interleaves the two tables' rows into one grid.
//!
//! A frame column is a gutter when (a) no word of the band lies inside it and
//! (b) the horizontal rules prove two boxes meet there: at least one rule ends
//! on the gutter's left boundary, at least one starts on its right boundary,
//! and none crosses it. An empty column inside one table is crossed by that
//! table's row rules, so it is never mistaken for a gutter.

use super::detect::band_has_content;
use super::Frame;
use crate::layout::glyph_stream::Span;

/// A horizontal rule ends (or starts) on a boundary when its endpoint lies
/// within this distance of it.
const RULE_END_TOL_PT: f64 = 2.0;
/// Vertical slack when deciding that a horizontal rule belongs to the band
/// (the top and bottom borders sit on the band's own edges).
const BAND_Y_TOL_PT: f64 = 2.0;
/// A box of a side-by-side pair must be ruled into at least this many columns
/// to build a table on its own (see [`Frame::is_box_pair`]).
const MIN_BOX_COLS: usize = 2;

/// Column indexes of `boundaries` that are gutters between two abutting boxes
/// (see the module docs). Only interior columns qualify: a gutter has a box on
/// each side.
pub(super) fn gutter_columns(
    lines: &[Vec<Span>],
    boundaries: &[f64],
    lo: f64,
    hi: f64,
    horizontal_rules: &[(f64, f64, f64)],
) -> Vec<usize> {
    let in_band: Vec<(f64, f64)> = horizontal_rules
        .iter()
        .filter(|&&(y, _, _)| y >= lo - BAND_Y_TOL_PT && y <= hi + BAND_Y_TOL_PT)
        .map(|&(_, x0, x1)| (x0.min(x1), x0.max(x1)))
        .collect();
    let ncols = boundaries.len().saturating_sub(1);
    (1..ncols.saturating_sub(1))
        .filter(|&c| {
            let (gl, gr) = (boundaries[c], boundaries[c + 1]);
            let crossed = in_band
                .iter()
                .any(|&(x0, x1)| x0 < gl + RULE_END_TOL_PT && x1 > gr - RULE_END_TOL_PT);
            let left_box_ends = in_band.iter().any(|&(_, x1)| (x1 - gl).abs() <= RULE_END_TOL_PT);
            let right_box_starts = in_band.iter().any(|&(x0, _)| (x0 - gr).abs() <= RULE_END_TOL_PT);
            !crossed && left_box_ends && right_box_starts && !band_has_content(lines, gl, gr, lo, hi)
        })
        .collect()
}

impl Frame {
    /// Columns that carry table content (every column but the gutters).
    pub(super) fn content_ncols(&self) -> usize {
        self.ncols() - self.gutters.len()
    }

    /// The most columns any one box of the frame holds. A dense-grid cap is a
    /// statement about one table: two side-by-side boxes are two tables, so
    /// their columns are not summed.
    pub(super) fn widest_box_ncols(&self) -> usize {
        self.sides().iter().map(Frame::ncols).max().unwrap_or(0)
    }

    /// Is the frame two or more side-by-side boxes, each ruled into at least
    /// [`MIN_BOX_COLS`] columns? The gutter already proves the boxes (row
    /// rules end on both its edges, nothing written inside it); interior
    /// column rules in every box make each one a table rather than a framed
    /// note, so the pair may build its tables without a generic hit.
    pub(super) fn is_box_pair(&self) -> bool {
        !self.gutters.is_empty() && self.sides().iter().all(|s| s.ncols() >= MIN_BOX_COLS)
    }

    /// The y-band boundaries `a..=b` agree on: their interior rules' common
    /// extent, or all of their rules' when the box has a single column.
    fn band_of(&self, a: usize, b: usize) -> (f64, f64) {
        let spans = if b - a >= 2 { &self.rule_spans[a + 1..b] } else { &self.rule_spans[a..=b] };
        let lo = spans.iter().map(|s| s.0).fold(f64::NEG_INFINITY, f64::max);
        let hi = spans.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
        (lo, hi)
    }

    /// The boxes this frame is made of, left to right: the frame itself when it
    /// has no gutter, otherwise one frame per run of columns between gutters,
    /// each over the band of its own rules.
    pub(super) fn sides(&self) -> Vec<Frame> {
        if self.gutters.is_empty() {
            return vec![self.clone()];
        }
        let mut out = Vec::new();
        let mut first = 0usize;
        for c in self.gutters.iter().copied().chain(std::iter::once(self.ncols())) {
            if c > first {
                let (lo, hi) = self.band_of(first, c);
                out.push(Frame {
                    boundaries: self.boundaries[first..=c].to_vec(),
                    lo,
                    hi,
                    gutters: Vec::new(),
                    rule_spans: self.rule_spans[first..=c].to_vec(),
                    open: self.open,
                    restored: (Vec::new(), Vec::new()),
                });
            }
            first = c + 1;
        }
        out
    }

    /// Widen a side-by-side frame's band to the union of its boxes' bands: a
    /// taller box must not lose its last rows to the shorter one's extent.
    pub(super) fn widen_to_sides(&mut self) {
        if self.gutters.is_empty() {
            return;
        }
        for side in self.sides() {
            if side.lo.is_finite() && side.hi.is_finite() && side.hi > side.lo {
                self.lo = self.lo.min(side.lo);
                self.hi = self.hi.max(side.hi);
            }
        }
    }
}

#[cfg(test)]
#[path = "gutter_tests.rs"]
mod tests;
