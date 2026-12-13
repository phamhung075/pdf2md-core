// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The category label of each bar of a stacked bar chart, and the numbers on
//! a bar's band that belong to no segment.
//!
//! A horizontal bar's label ends just left of the plot, on the bar's band (a
//! long label wraps into lines centred on the band). A column's label starts
//! just under the plot, under the column, and may run on in lines below.

use super::bars::Band;
use super::tokens::{tick_value, Tok};

/// A horizontal bar's label ends within this many em left of the plot.
const LABEL_GAP_EM: f64 = 3.0;
/// A column's label starts within this many em under the plot.
const LABEL_DROP_EM: f64 = 2.0;
/// A label's next line sits at most this many em under the line above.
const STACK_PITCH_EM: f64 = 1.6;
/// A label may reach this many points into the plot (anti-aliasing slack).
const EDGE_TOL_PT: f64 = 1.0;
/// A column's label may overhang its slot (half a pitch each side of the
/// column's centre) by this many em.
const SLOT_SLACK_EM: f64 = 1.0;
/// Text ending within this many em left of the horizontal bars' label column
/// is a second label column (a group label), which this reading cannot place.
const OUTER_COLUMN_GAP_EM: f64 = 3.0;
/// A number this many em past a bar's end still sits on the bar's band.
const END_REACH_EM: f64 = 4.0;

/// A label belongs to the nearest bar within this fraction of the pitch.
const LABEL_REACH_PITCH: f64 = 0.5;
/// A label-column line this many pitches past the first or last bar is still
/// the chart's (a heading over a group of bars).
const ORPHAN_REACH_PITCH: f64 = 1.0;

/// Distance between consecutive bar centres (bars in reading order).
fn pitch(bars: &[Band], horizontal: bool) -> f64 {
    let mut d: Vec<f64> = bars.windows(2).map(|w| (w[0].centre(horizontal) - w[1].centre(horizontal)).abs()).collect();
    d.sort_by(f64::total_cmp);
    d.get(d.len() / 2).copied().unwrap_or(0.0)
}

/// The bar whose centre is nearest `at`, if within half a pitch.
fn nearest(bars: &[Band], horizontal: bool, at: f64, reach: f64) -> Option<usize> {
    let (k, d) = bars
        .iter()
        .enumerate()
        .map(|(k, b)| (k, (b.centre(horizontal) - at).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (d <= reach).then_some(k)
}

/// Each bar's label tokens top-down, or `None` when a bar has no label.
/// `used` are the chart's values and legend names; `names` every legend name.
pub(super) fn category_labels(
    bars: &[Band],
    horizontal: bool,
    toks: &[Tok],
    used: &[usize],
    names: &[usize],
    em: f64,
) -> Option<Vec<Vec<usize>>> {
    let reach = LABEL_REACH_PITCH * pitch(bars, horizontal);
    let free = |i: &usize| !used.contains(i) && !names.contains(i);
    let mut labels: Vec<Vec<usize>> = vec![Vec::new(); bars.len()];
    let mut order: Vec<usize> = (0..toks.len()).filter(free).collect();
    order.sort_by(|&a, &b| toks[b].y.total_cmp(&toks[a].y));
    if horizontal {
        let left = bars.iter().map(|b| b.x0).fold(f64::INFINITY, f64::min);
        let mut rest = Vec::new();
        for i in order {
            let t = &toks[i];
            let k = nearest(bars, true, t.cy(), reach);
            match k {
                Some(k) if in_label_column(t, left, em) => labels[k].push(i),
                Some(_) => rest.push(i),
                None => {}
            }
        }
        let column = labels.iter().flatten().map(|&i| toks[i].x0).fold(f64::INFINITY, f64::min);
        let outer = |&i: &usize| toks[i].x1 <= column + EDGE_TOL_PT && toks[i].x1 >= column - OUTER_COLUMN_GAP_EM * em;
        if rest.iter().any(outer) {
            return None;
        }
    } else {
        let bottom = bars.iter().map(|b| b.y0).fold(f64::INFINITY, f64::min);
        for i in order {
            let t = &toks[i];
            let Some(k) = nearest(bars, false, t.cx(), reach) else { continue };
            // A label stays within its column's slot (an axis title spans several).
            let c = bars[k].centre(false);
            if t.x0 < c - reach - SLOT_SLACK_EM * em || t.x1 > c + reach + SLOT_SLACK_EM * em {
                continue;
            }
            let first = t.top() <= bottom + EDGE_TOL_PT && t.top() >= bottom - LABEL_DROP_EM * em;
            let runs_on = labels[k].last().is_some_and(|&p| {
                let p = &toks[p];
                p.y - t.y > 0.0 && p.y - t.y <= STACK_PITCH_EM * p.size.max(t.size)
            });
            if first || runs_on {
                labels[k].push(i);
            }
        }
    }
    labels.iter().all(|l| !l.is_empty()).then_some(labels)
}

/// Whether a number not among `used` sits on a bar's band: inside the plot or
/// just past a bar's end. Such a number (a total, a label set outside its
/// segment) maps to no series.
pub(super) fn stray_values(bars: &[Band], horizontal: bool, toks: &[Tok], used: &[usize], em: f64) -> bool {
    let reach = END_REACH_EM * em;
    toks.iter().enumerate().any(|(i, t)| {
        !used.contains(&i)
            && tick_value(&t.text).is_some()
            && bars.iter().any(|b| {
                if horizontal {
                    t.cy() > b.y0 && t.cy() < b.y1 && t.x1 > b.x0 && t.x0 < b.x1 + reach
                } else {
                    t.cx() > b.x0 && t.cx() < b.x1 && t.top() > b.y0 && t.bottom() < b.y1 + reach
                }
            })
    })
}

/// Whether `t` sits in the label column of horizontal bars starting at `left`.
pub(super) fn in_label_column(t: &Tok, left: f64, em: f64) -> bool {
    t.x1 <= left + EDGE_TOL_PT && t.x1 >= left - LABEL_GAP_EM * em
}

/// Whether a token free of the chart (`taken` are its values, labels and
/// legend names) sits where a category label would: in the label column of
/// horizontal bars within a pitch of the first or last bar or of a group
/// heading in `heads` (a line with no bar of its own), or in the first label
/// line under columns, up to a pitch past the first or last column (a
/// category drawn with no column). Such a label belongs to no bar, and the
/// chart is not read.
pub(super) fn orphan_label(bars: &[Band], horizontal: bool, toks: &[Tok], taken: &[usize], heads: &[usize], em: f64) -> bool {
    let reach = ORPHAN_REACH_PITCH * pitch(bars, horizontal);
    let free = toks.iter().enumerate().filter(|(i, _)| !taken.contains(i) && !heads.contains(i)).map(|(_, t)| t);
    if horizontal {
        let left = bars.iter().map(|b| b.x0).fold(f64::INFINITY, f64::min);
        let (lo, hi) = bars.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b.y0), a.1.max(b.y1)));
        let (lo, hi) = heads.iter().map(|&i| &toks[i]).fold((lo, hi), |a, t| (a.0.min(t.bottom()), a.1.max(t.top())));
        free.into_iter().any(|t| in_label_column(t, left, em) && t.cy() >= lo - reach && t.cy() <= hi + reach)
    } else {
        let bottom = bars.iter().map(|b| b.y0).fold(f64::INFINITY, f64::min);
        let (lo, hi) = bars.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b.x0), a.1.max(b.x1)));
        free.into_iter().any(|t| {
            t.top() <= bottom + EDGE_TOL_PT && t.top() >= bottom - LABEL_DROP_EM * em && t.cx() >= lo - reach && t.cx() <= hi + reach
        })
    }
}
