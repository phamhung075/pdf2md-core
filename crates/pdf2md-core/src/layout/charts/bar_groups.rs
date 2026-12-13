// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Group headings of a clustered horizontal bar chart ([`super::bar_ends`]).
//!
//! A chart may set its categories under headings (`Region`, then `Northeast`,
//! `Midwest`, ...): each heading is a line of the label column in a slot of
//! its own, one cluster pitch above the first cluster of its group, with no
//! bar. Where a heading sits between two groups, the gap between their
//! clusters is exactly two pitches; the first group may also open with one.
//!
//! A heading is read only when it maps without doubt: its slot is one pitch
//! over the cluster that follows it, so a heading is always followed by a
//! category (two headings in a row, or a heading under the last cluster, are
//! no slots); every wide gap holds a heading (an empty slot is two charts);
//! nothing else is drawn across the plot on its row (a mark there makes it a
//! category with a bar or value of its own). Only clustered charts carry
//! headings: a single series' bar-less label stays a doubt.

use super::bar_labels::in_label_column;
use super::bars::Band;
use super::tokens::Tok;
use crate::layout::glyph_stream::FillRect;

/// Clusters further apart than this many bar thicknesses have a slot
/// between them (the gap [`super::bar_ends`] splits runs at).
pub(super) const WIDE_GAP_BARS: f64 = 2.5;
/// A heading's slot and a wide gap's span may miss their pitch multiples by
/// this fraction of the pitch.
const SLOT_TOL_PITCH: f64 = 0.25;
/// A heading's slot spans two pitches between the clusters around it.
const SLOT_SPAN_PITCHES: f64 = 2.0;
/// A fill on a heading's row no taller than this many pitches is a mark (a
/// bar, a symbol); a taller one is a panel behind the chart.
const MARK_MAX_PITCH: f64 = 1.0;

/// What a chart's headings are read from.
pub(super) struct Plot<'a> {
    pub toks: &'a [Tok],
    pub fills: &'a [FillRect],
    /// The chart's values, labels and legend names.
    pub taken: &'a [usize],
    /// The legend's swatches.
    pub swatches: &'a [usize],
    /// The plot's baseline and how far past it values reach.
    pub left: f64,
    pub reach: f64,
    pub thick: f64,
    pub em: f64,
}

/// Each heading as `(k, tokens)`: the heading over cluster `k` (`bands` top
/// down), its tokens top-down. `None` when a wide gap is not one heading slot,
/// a slot between two groups holds no heading, or a heading's row carries
/// something else on the plot.
pub(super) fn headings(plot: &Plot, bands: &[Band]) -> Option<Vec<(usize, Vec<usize>)>> {
    let centres: Vec<f64> = bands.iter().map(|b| b.centre(true)).collect();
    let wide: Vec<bool> = bands.windows(2).map(|w| w[0].y0 - w[1].y1 > WIDE_GAP_BARS * plot.thick).collect();
    let mut steps: Vec<f64> = centres.windows(2).zip(&wide).filter(|(_, w)| !**w).map(|(c, _)| c[0] - c[1]).collect();
    steps.sort_by(f64::total_cmp);
    let Some(&pitch) = steps.get(steps.len() / 2) else {
        // No pitch to place a slot by: only a chart without wide gaps reads.
        return (!wide.contains(&true)).then(Vec::new);
    };
    let tol = SLOT_TOL_PITCH * pitch;
    // Slots: one over the first cluster, one in every wide gap.
    let mut slots: Vec<(usize, f64, bool)> = vec![(0, centres[0] + pitch, false)];
    for (k, _) in wide.iter().enumerate().filter(|(_, w)| **w) {
        if (centres[k] - centres[k + 1] - SLOT_SPAN_PITCHES * pitch).abs() > tol {
            return None;
        }
        slots.push((k + 1, centres[k] - pitch, true));
    }
    let free: Vec<usize> = (0..plot.toks.len()).filter(|i| !plot.taken.contains(i)).collect();
    let mut out = Vec::new();
    for (k, at, required) in slots {
        let mut line: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&i| in_label_column(&plot.toks[i], plot.left, plot.em) && (plot.toks[i].cy() - at).abs() <= tol)
            .collect();
        if line.is_empty() {
            if required {
                return None;
            }
            continue;
        }
        if !row_clear(plot, &line, &free, pitch) {
            return None;
        }
        line.sort_by(|&a, &b| plot.toks[b].y.total_cmp(&plot.toks[a].y).then(plot.toks[a].x0.total_cmp(&plot.toks[b].x0)));
        out.push((k, line));
    }
    Some(out)
}

/// Whether nothing but the heading is drawn across the plot on its row: no
/// other token and no bar-sized fill.
fn row_clear(plot: &Plot, line: &[usize], free: &[usize], pitch: f64) -> bool {
    let (lo, hi) = line.iter().map(|&i| &plot.toks[i]).fold((f64::INFINITY, f64::NEG_INFINITY), |a, t| (a.0.min(t.bottom()), a.1.max(t.top())));
    let across = |x0: f64, x1: f64| x1 > plot.left && x0 < plot.reach;
    let text = free.iter().filter(|i| !line.contains(i)).map(|&i| &plot.toks[i]).any(|t| t.cy() > lo && t.cy() < hi && across(t.x0, t.x1));
    let marks = plot.fills.iter().enumerate().any(|(i, f)| {
        !plot.swatches.contains(&i) && f.y1 > lo && f.y0 < hi && f.y1 - f.y0 <= MARK_MAX_PITCH * pitch && across(f.x0, f.x1)
    });
    !text && !marks
}
