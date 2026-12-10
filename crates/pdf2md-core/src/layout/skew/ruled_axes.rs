// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Drawn rule grids pin a page's axes.
//!
//! The span-cloud skew estimator reads any consistent slope in the baseline
//! anchors as a tilt. On a born-digital page that draws a ruled table grid the
//! slope can be pure layout: two ruled tables side by side whose rows start at
//! different heights put each right-hand row a fixed step below its left-hand
//! neighbour, which projects like a page turned a few degrees. Deskewing then
//! shears both tables' rows into each other. A tilted page (a scan with an OCR
//! text layer) carries its rules in the image, not as axis-aligned vector
//! rules, so an axis-aligned grid of drawn rules is direct evidence that the
//! text sits on the page axes.

/// A drawn rule shorter than this (pt) is a glyph-sized mark, not a rule.
const MIN_RULE_LEN_PT: f64 = 10.0;
/// Slack (pt) when deciding that a horizontal and a vertical rule meet, and
/// when merging two rules into one x (or y) position.
const MEET_TOL_PT: f64 = 2.0;
/// A vertical rule is part of a grid when it meets at least this many distinct
/// horizontal rules ...
const MIN_MEETS_PER_RULE: usize = 2;
/// ... and the page holds a grid when at least this many distinct vertical
/// rules do (a box with one interior column rule).
const MIN_GRID_VERTICALS: usize = 3;

/// Does the page draw an axis-aligned ruled grid: at least
/// [`MIN_GRID_VERTICALS`] distinct vertical rules (`(x, y0, y1)`) that each meet
/// [`MIN_MEETS_PER_RULE`] distinct horizontal rules (`(y, x0, x1)`)?
pub fn rules_pin_page_axes(vertical_rules: &[(f64, f64, f64)], horizontal_rules: &[(f64, f64, f64)]) -> bool {
    let long_h: Vec<(f64, f64, f64)> = horizontal_rules
        .iter()
        .map(|&(y, x0, x1)| (y, x0.min(x1), x0.max(x1)))
        .filter(|&(y, x0, x1)| y.is_finite() && x1 - x0 >= MIN_RULE_LEN_PT)
        .collect();
    let mut grid_xs: Vec<f64> = Vec::new();
    for &(x, a, b) in vertical_rules {
        let (y0, y1) = (a.min(b), a.max(b));
        if !x.is_finite() || y1 - y0 < MIN_RULE_LEN_PT {
            continue;
        }
        let mut ys: Vec<f64> = long_h
            .iter()
            .filter(|&&(y, x0, x1)| {
                x >= x0 - MEET_TOL_PT && x <= x1 + MEET_TOL_PT && y >= y0 - MEET_TOL_PT && y <= y1 + MEET_TOL_PT
            })
            .map(|&(y, _, _)| y)
            .collect();
        ys.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
        ys.dedup_by(|p, q| (*p - *q).abs() <= MEET_TOL_PT);
        if ys.len() >= MIN_MEETS_PER_RULE && !grid_xs.iter().any(|g| (g - x).abs() <= MEET_TOL_PT) {
            grid_xs.push(x);
        }
    }
    grid_xs.len() >= MIN_GRID_VERTICALS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box with column rules at `xs` from `y0` to `y1`, row rules at `ys`.
    fn grid(xs: &[f64], ys: &[f64], y0: f64, y1: f64) -> (Vec<(f64, f64, f64)>, Vec<(f64, f64, f64)>) {
        let v = xs.iter().map(|&x| (x, y0, y1)).collect();
        let h = ys.iter().map(|&y| (y, xs[0], xs[xs.len() - 1])).collect();
        (v, h)
    }

    #[test]
    fn a_ruled_box_with_a_column_rule_pins_the_axes() {
        let (v, h) = grid(&[72.0, 202.0, 284.0], &[594.0, 611.0, 628.0], 594.0, 679.0);
        assert!(rules_pin_page_axes(&v, &h));
    }

    #[test]
    fn underlines_or_column_rules_alone_do_not_pin_the_axes() {
        // Underlines only (a tilted OCR page's text decorations).
        let h: Vec<(f64, f64, f64)> = (0..6).map(|k| (700.0 - 14.0 * k as f64, 72.0, 300.0)).collect();
        assert!(!rules_pin_page_axes(&[], &h));
        // Column separators that no horizontal rule crosses (a two-column
        // page's gutter rule, a margin bar).
        let v = vec![(300.0, 72.0, 720.0), (310.0, 72.0, 720.0), (320.0, 72.0, 720.0)];
        assert!(!rules_pin_page_axes(&v, &[]));
        // Two vertical rules boxed by two horizontals: a frame, not a grid.
        let (v, h) = grid(&[72.0, 284.0], &[594.0, 679.0], 594.0, 679.0);
        assert!(!rules_pin_page_axes(&v, &h));
    }
}
