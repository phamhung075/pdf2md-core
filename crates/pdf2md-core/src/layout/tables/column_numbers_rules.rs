// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The vertical rules a column-numbered table's header band draws (see
//! [`super::column_numbers`]).
//!
//! A statistical annex draws vertical rules only inside its header band: one
//! after every leaf column, and through the spanner tiers only between the
//! column groups. The rules crossing a label's line state exactly which
//! columns it heads: a spanner centred over its group is far narrower than
//! the group, and two short labels in neighbouring columns may sit closer
//! than a gutter. The rules crossing the number row state the column edges.

use super::super::rulers::WordTok;

/// A rule crosses a line when it runs through the line's mid-height: this
/// fraction of the font size above the baseline.
const MID_HEIGHT_EM: f64 = 0.35;
/// Slack (points) of a rule's ends and of a label's edges against a rule.
const RULE_SLACK_PT: f64 = 1.0;
/// A line is read against its rules only when at least this many cross it
/// (a lone stub rule states no column groups).
const MIN_CROSSING_RULES: usize = 2;

/// Vertical rule segments `(x, y0, y1)` of the page.
#[derive(Debug, Clone, Copy)]
pub(super) struct BandRules<'a> {
    segs: &'a [(f64, f64, f64)],
}

impl<'a> BandRules<'a> {
    pub(super) fn new(segs: &'a [(f64, f64, f64)]) -> Self {
        Self { segs }
    }

    /// x of every rule crossing the line at baseline `y` set at `size`, left
    /// to right; empty when fewer than [`MIN_CROSSING_RULES`] cross it.
    pub(super) fn crossing(&self, y: f64, size: f64) -> Vec<f64> {
        let mut xs = self.all_crossing(y, size);
        if xs.len() < MIN_CROSSING_RULES {
            xs.clear();
        }
        xs
    }

    /// [`Self::crossing`] for a line of a band whose lines below are ruled:
    /// its top tier, crossed by the stub rule at `stub` alone where the
    /// frame is open on the right, is ruled too.
    pub(super) fn crossing_top_tier(&self, y: f64, size: f64, stub: f64) -> Vec<f64> {
        let xs = self.all_crossing(y, size);
        match xs.as_slice() {
            [x] if (x - stub).abs() <= RULE_SLACK_PT => xs,
            _ => self.crossing(y, size),
        }
    }

    fn all_crossing(&self, y: f64, size: f64) -> Vec<f64> {
        let mid = y + MID_HEIGHT_EM * size;
        let mut xs: Vec<f64> = self
            .segs
            .iter()
            .filter(|s| s.1.min(s.2) - RULE_SLACK_PT <= mid && mid <= s.1.max(s.2) + RULE_SLACK_PT)
            .map(|s| s.0)
            .collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() <= RULE_SLACK_PT);
        xs
    }
}

/// The rule-bounded slot `[left, right]` holding `[x0, x1]` among the rules
/// `xs` crossing its line: the nearest rule left of it and the nearest right
/// of it (none right of it: the band's open right side). `None` when no rule
/// lies left of it (a stub label) or a rule runs through it.
pub(in crate::layout::tables) fn slot(xs: &[f64], x0: f64, x1: f64) -> Option<(f64, f64)> {
    if xs.iter().any(|&x| x > x0 + RULE_SLACK_PT && x < x1 - RULE_SLACK_PT) {
        return None;
    }
    let left = xs.iter().copied().filter(|&x| x <= x0 + RULE_SLACK_PT).fold(f64::NEG_INFINITY, f64::max);
    let right = xs.iter().copied().filter(|&x| x >= x1 - RULE_SLACK_PT).fold(f64::INFINITY, f64::min);
    left.is_finite().then_some((left, right))
}

/// Split gutter cells wherever a rule crossing the line runs between two of
/// a cell's words: labels of neighbouring columns set closer than a gutter.
pub(in crate::layout::tables) fn split_at_rules(cells: Vec<Vec<WordTok>>, xs: &[f64]) -> Vec<Vec<WordTok>> {
    let mut out = Vec::with_capacity(cells.len());
    for cell in cells {
        let mut cur: Vec<WordTok> = Vec::new();
        for w in cell {
            let ruled = cur.last().is_some_and(|p: &WordTok| xs.iter().any(|&x| x >= p.x1 - RULE_SLACK_PT && x <= w.x0 + RULE_SLACK_PT));
            if ruled {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(w);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

