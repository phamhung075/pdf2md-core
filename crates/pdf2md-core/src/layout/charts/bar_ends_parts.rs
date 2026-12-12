// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Pieces of an end-labelled bar chart ([`super::bar_ends`]): the scale that
//! ties every bar's length to its value, the clusters of a multi-series
//! chart, and the unit set at the plot's corner.

use super::bar_ends::along;
use super::tokens::{tick_value, Tok};
use crate::layout::glyph_stream::FillRect;

/// A bar's length may miss its value's length by half a unit of the value's
/// last printed digit (rounding) plus this many points (drawing precision).
const SCALE_SLACK_PT: f64 = 1.0;
/// A chart's longest and shortest valued bars differ by more than this many
/// points: equal marks (a line's markers, a table's shaded cells) show no
/// scale, whatever their numbers.
const MIN_LENGTH_SPREAD_PT: f64 = 3.0;
/// A gap between clusters is wider than this many times the gap between the
/// bars of one cluster, plus [`CLUSTER_GAP_TOL_PT`].
const CLUSTER_GAP_RATIO: f64 = 2.0;
const CLUSTER_GAP_TOL_PT: f64 = 0.75;
/// The unit sits within this many em of its size past the plot's edge.
const UNIT_REACH_EM: f64 = 1.5;
/// Bars share their baseline within this many points.
const EDGE_TOL_PT: f64 = 0.75;

/// What a chart is read from.
pub(super) struct Geometry<'a> {
    pub toks: &'a [Tok],
    pub fills: &'a [FillRect],
    pub horizontal: bool,
}

/// Half a unit of the last printed digit of `text` (`0.5` for `61`, `0.05`
/// for `1.5`).
fn half_unit(text: &str) -> f64 {
    let decimals = text.split_once('.').map_or(0, |(_, f)| f.chars().take_while(|c| c.is_ascii_digit()).count());
    0.5 * 10f64.powi(-(decimals as i32))
}

/// Whether every valued bar's length is its value to one scale, the lengths
/// differ, and no value is below zero.
pub(super) fn scaled(geo: &Geometry, run: &[usize], values: &[Option<usize>]) -> bool {
    let mut pairs: Vec<(f64, f64, f64)> = Vec::new();
    for (&b, v) in run.iter().zip(values) {
        let Some(t) = v else { continue };
        let text = geo.toks[*t].text.trim();
        let Some(value) = tick_value(text) else { return false };
        let ((l0, l1), _) = along(&geo.fills[b], geo.horizontal);
        if value <= 0.0 {
            return false;
        }
        pairs.push((l1 - l0, value, half_unit(text)));
    }
    let (short, long) = pairs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    if long - short <= MIN_LENGTH_SPREAD_PT {
        return false;
    }
    let mut ratios: Vec<f64> = pairs.iter().map(|p| p.0 / p.1).collect();
    ratios.sort_by(f64::total_cmp);
    let s = ratios[ratios.len() / 2];
    pairs.iter().all(|&(len, v, half)| (len - s * v).abs() <= s * half + SCALE_SLACK_PT)
}

/// The run's clusters (indices into `run`): one bar each with one colour, or
/// clusters split at the wide gaps, each holding every colour once in the
/// same order. `None` when the clusters are not alike.
pub(super) fn groups(geo: &Geometry, run: &[usize]) -> Option<Vec<Vec<usize>>> {
    let fills = geo.fills;
    let mut colours = Vec::new();
    for &b in run {
        if !colours.contains(&fills[b].colour) {
            colours.push(fills[b].colour);
        }
    }
    if colours.len() == 1 {
        return Some((0..run.len()).map(|k| vec![k]).collect());
    }
    let cross = |b: usize| along(&fills[b], geo.horizontal).1;
    let gaps: Vec<f64> = run
        .windows(2)
        .map(|w| if geo.horizontal { cross(w[0]).0 - cross(w[1]).1 } else { cross(w[1]).0 - cross(w[0]).1 })
        .collect();
    let inner = gaps.iter().copied().fold(f64::INFINITY, f64::min).max(0.0);
    let mut out: Vec<Vec<usize>> = vec![vec![0]];
    for (k, g) in gaps.iter().enumerate() {
        if *g > CLUSTER_GAP_RATIO * inner + CLUSTER_GAP_TOL_PT {
            out.push(Vec::new());
        }
        out.last_mut()?.push(k + 1);
    }
    let order = |c: &Vec<usize>| c.iter().map(|&k| fills[run[k]].colour).collect::<Vec<_>>();
    let first = order(&out[0]);
    (first.len() == colours.len() && out.iter().all(|c| order(c) == first)).then_some(out)
}

/// The unit printed at the plot's corner: under the end of the longest
/// horizontal bar, or over the start of the columns. `None` unless exactly
/// one single word sits there.
pub(super) fn corner_unit(geo: &Geometry, run: &[usize], values: &[Option<usize>], taken: &[usize]) -> Option<usize> {
    let (toks, fills) = (geo.toks, geo.fills);
    let ((base, _), _) = along(&fills[run[0]], geo.horizontal);
    let end = run.iter().map(|&b| along(&fills[b], geo.horizontal).0 .1).fold(base, f64::max);
    let low = run.iter().map(|&b| along(&fills[b], geo.horizontal).1 .0).fold(f64::INFINITY, f64::min);
    let top = values.iter().flatten().map(|&t| toks[t].top()).fold(end, f64::max);
    let at = |t: &Tok| {
        let reach = UNIT_REACH_EM * t.size;
        if geo.horizontal {
            t.bottom() < low && t.top() >= low - reach && t.x1 >= end - EDGE_TOL_PT
        } else {
            t.bottom() >= end - EDGE_TOL_PT && t.bottom() <= top + reach && t.x0 < low && t.x1 >= low - reach
        }
    };
    let mut found = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| !taken.contains(i) && tick_value(&t.text).is_none() && t.text.split_whitespace().count() == 1 && at(t));
    let (unit, _) = found.next()?;
    found.next().is_none().then_some(unit)
}
