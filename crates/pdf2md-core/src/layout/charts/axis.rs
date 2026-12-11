// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Chart value axes: a stack (or row) of tick labels whose values step
//! evenly at an even pitch, next to painted plot ink.
//!
//! An evenly stepped, evenly spaced run of numbers is what a value axis is,
//! but a table can carry one too (a column of consecutive years, a header row
//! of years). Two checks keep tables out: the axis must have plot ink beside it
//! (gridlines, tick marks, bars, curves), and the labels must not share their
//! rows (or columns) with a column of other cells, which is what a table's row
//! labels and header do.

use std::collections::HashSet;

use super::table_header::heads_value_rows;
use super::tokens::{tick_value, Tok};
use crate::layout::glyph_stream::InkBox;

/// Fewest tick labels that make an axis.
const MIN_TICKS: usize = 4;
/// Alignment tolerance of a tick stack's common edge, in em.
const ALIGN_TOL_EM: f64 = 0.3;
/// Two ticks of one axis sit at least this far apart, in em of their size.
const MIN_PITCH_EM: f64 = 0.8;
/// A tick pitch may differ from the run's first pitch by this fraction.
const PITCH_TOL: f64 = 0.2;
/// A value step may differ from the run's first step by this fraction.
const STEP_TOL: f64 = 0.01;
/// Two tokens share a row when their baselines are this close, in em.
const ROW_TOL_EM: f64 = 0.35;
/// A token column aligned to within this many em counts as one column.
const COLUMN_TOL_EM: f64 = 0.5;
/// A table column beside (or under) the labels shows up on at least this
/// fraction of the axis rows (columns); a chart's legend or data labels do not.
const TABLE_ROW_FRACTION: f64 = 0.6;
/// Rows above and below a horizontal axis checked for a table body, in em.
const ALIGNED_WINDOW_EM: f64 = 4.0;
/// A cell above or below a tick is aligned with it within this fraction of
/// the tick pitch.
const ALIGNED_PITCH_FRACTION: f64 = 0.3;
/// A label set at most this fraction of a neighbour's size, its baseline
/// raised above the neighbour's by up to this many em of the neighbour's
/// size, is a footnote marker on the neighbour's row (`1995` with `10` raised
/// after it), not a label on a row of its own.
const MARK_SIZE_RATIO: f64 = 0.85;
const MARK_MAX_RISE_EM: f64 = 0.8;
/// The marker abuts its neighbour: it starts within this many em of the
/// neighbour's size past (or inside) the neighbour's end.
const MARK_ABUT_EM: f64 = 0.3;
/// Plot ink counts when it lies within this many em of the labels.
const INK_NEAR_EM: f64 = 4.0;
/// The nearby ink must span at least this fraction of the axis length.
const INK_COVER_FRACTION: f64 = 0.6;
/// The labels' box is shrunk by this much (points) before ink is tested
/// against it, so a gridline ending flush with a label does not cross it.
const LABEL_INSET_PT: f64 = 0.5;

/// One recognised value axis.
#[derive(Clone, Debug)]
pub(crate) struct Axis {
    /// Token indices, in axis order.
    pub toks: Vec<usize>,
    pub vertical: bool,
    /// Bounding box of the labels.
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// Label size and tick pitch (points).
    pub size: f64,
    pub pitch: f64,
}

/// Every value axis on the page.
pub(crate) fn find_axes(toks: &[Tok], ink: &[InkBox]) -> Vec<Axis> {
    let ticks: Vec<(usize, f64)> = toks.iter().enumerate().filter_map(|(i, t)| tick_value(&t.text).map(|v| (i, v))).collect();
    if ticks.len() < MIN_TICKS || ink.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<(Vec<usize>, bool)> = Vec::new();
    let edges: [fn(&Tok) -> f64; 3] = [|t| t.x1, |t| t.x0, |t| t.cx()];
    for edge in edges {
        for group in align_groups(toks, &ticks, edge) {
            runs.extend(stepped_runs(toks, &group, true));
        }
    }
    for row in rows(toks, &ticks) {
        runs.extend(stepped_runs(toks, &row, false));
    }
    let axes = dedupe(runs.into_iter().map(|r| make_axis(toks, r.0, r.1)).collect());
    let inked: Vec<Axis> = axes.into_iter().filter(|a| !is_marker_run(a, toks) && has_plot_ink(a, ink)).collect();
    // Only an axis with its own plot ink vouches for the rows it shares: a
    // table's two stepped columns (income "at least" / "less than") do not.
    let on_axis: HashSet<usize> = inked.iter().flat_map(|a| a.toks.iter().copied()).collect();
    // A horizontal run heading rows of labelled values is a table's column
    // header, however far below it the first value row starts.
    let header = |a: &Axis| !a.vertical && heads_value_rows(&a.toks, a.pitch, toks);
    inked.iter().filter(|a| !is_table_line(a, toks, &on_axis) && !header(a)).cloned().collect()
}

/// Tick tokens whose `edge` agrees, each group sorted top-down.
fn align_groups(toks: &[Tok], ticks: &[(usize, f64)], edge: fn(&Tok) -> f64) -> Vec<Vec<(usize, f64)>> {
    let mut sorted: Vec<(usize, f64)> = ticks.to_vec();
    sorted.sort_by(|a, b| edge(&toks[a.0]).total_cmp(&edge(&toks[b.0])));
    let mut groups: Vec<Vec<(usize, f64)>> = Vec::new();
    for t in sorted {
        let tok = &toks[t.0];
        match groups.last_mut() {
            Some(g) if (edge(tok) - edge(&toks[g[0].0])).abs() <= ALIGN_TOL_EM * tok.size => g.push(t),
            _ => groups.push(vec![t]),
        }
    }
    groups.retain(|g| g.len() >= MIN_TICKS);
    for g in &mut groups {
        g.sort_by(|a, b| toks[b.0].y.total_cmp(&toks[a.0].y));
    }
    groups
}

/// Tick tokens grouped by baseline row, each row sorted left to right.
fn rows(toks: &[Tok], ticks: &[(usize, f64)]) -> Vec<Vec<(usize, f64)>> {
    let mut sorted: Vec<(usize, f64)> = ticks.to_vec();
    sorted.sort_by(|a, b| toks[b.0].y.total_cmp(&toks[a.0].y));
    let mut out: Vec<Vec<(usize, f64)>> = Vec::new();
    for t in sorted {
        let tok = &toks[t.0];
        match out.last_mut() {
            Some(r) if (toks[r[0].0].y - tok.y).abs() <= ROW_TOL_EM * tok.size => r.push(t),
            _ => out.push(vec![t]),
        }
    }
    out.retain(|r| r.len() >= MIN_TICKS);
    for r in &mut out {
        r.sort_by(|a, b| toks[a.0].cx().total_cmp(&toks[b.0].cx()));
    }
    out
}

/// Maximal runs of `seq` (already in axis order) whose positions step at an
/// even pitch and whose values step by an even, non-zero amount.
fn stepped_runs(toks: &[Tok], seq: &[(usize, f64)], vertical: bool) -> Vec<(Vec<usize>, bool)> {
    let pos = |i: usize| if vertical { toks[i].y } else { toks[i].cx() };
    let mut out = Vec::new();
    let mut start = 0;
    while start + 1 < seq.len() {
        let pitch0 = (pos(seq[start + 1].0) - pos(seq[start].0)).abs();
        let step0 = seq[start + 1].1 - seq[start].1;
        let size = toks[seq[start].0].size;
        if pitch0 < MIN_PITCH_EM * size || step0 == 0.0 {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end + 1 < seq.len() {
            let pitch = (pos(seq[end + 1].0) - pos(seq[end].0)).abs();
            let step = seq[end + 1].1 - seq[end].1;
            if (pitch - pitch0).abs() > PITCH_TOL * pitch0 || (step - step0).abs() > STEP_TOL * step0.abs() {
                break;
            }
            end += 1;
        }
        if end + 1 - start >= MIN_TICKS {
            out.push((seq[start..=end].iter().map(|t| t.0).collect(), vertical));
        }
        start = end;
    }
    out
}

fn make_axis(toks: &[Tok], idx: Vec<usize>, vertical: bool) -> Axis {
    let f = |g: fn(&Tok) -> f64, init: f64, pick: fn(f64, f64) -> f64| idx.iter().map(|&i| g(&toks[i])).fold(init, pick);
    let mut sizes: Vec<f64> = idx.iter().map(|&i| toks[i].size).collect();
    sizes.sort_by(f64::total_cmp);
    let span = if vertical {
        toks[idx[0]].y - toks[idx[idx.len() - 1]].y
    } else {
        toks[idx[idx.len() - 1]].cx() - toks[idx[0]].cx()
    };
    Axis {
        x0: f(|t| t.x0, f64::INFINITY, f64::min),
        y0: f(|t| t.bottom(), f64::INFINITY, f64::min),
        x1: f(|t| t.x1, f64::NEG_INFINITY, f64::max),
        y1: f(|t| t.top(), f64::NEG_INFINITY, f64::max),
        size: sizes[sizes.len() / 2],
        pitch: span.abs() / (idx.len() - 1) as f64,
        toks: idx,
        vertical,
    }
}

/// Keep the longest of runs found under several alignments; drop a run whose
/// tokens another kept run already holds.
fn dedupe(mut axes: Vec<Axis>) -> Vec<Axis> {
    axes.sort_by(|a, b| b.toks.len().cmp(&a.toks.len()));
    let mut kept: Vec<Axis> = Vec::new();
    for a in axes {
        let overlaps = kept.iter().any(|k| k.vertical == a.vertical && a.toks.iter().any(|t| k.toks.contains(t)));
        if !overlaps {
            kept.push(a);
        }
    }
    kept
}

/// Painted ink lies right beside the labels and spans most of the axis.
/// Ink crossing the labels themselves is not plot ink: gridlines and tick
/// marks stop at the plot edge, while a table's rules run under its row
/// labels. The span is the extent of the ink along the axis (a gridline has
/// no extent across its own direction, so a union of extents would miss it).
fn has_plot_ink(a: &Axis, ink: &[InkBox]) -> bool {
    let near = INK_NEAR_EM * a.size;
    let (lo, hi) = if a.vertical { (a.y0, a.y1) } else { (a.x0, a.x1) };
    let (mut cover_lo, mut cover_hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for g in ink.iter().filter(|g| !crosses_labels(a, g)) {
        let (g_lo, g_hi, gap) = if a.vertical {
            (g.y0, g.y1, (g.x0 - a.x1).max(a.x0 - g.x1))
        } else {
            (g.x0, g.x1, (g.y0 - a.y1).max(a.y0 - g.y1))
        };
        if gap > near || g_hi < lo || g_lo > hi {
            continue;
        }
        cover_lo = cover_lo.min(g_lo.max(lo));
        cover_hi = cover_hi.max(g_hi.min(hi));
    }
    cover_hi - cover_lo >= INK_COVER_FRACTION * (hi - lo)
}

/// Whether `g` overlaps the axis's label box, shrunk by [`LABEL_INSET_PT`].
fn crosses_labels(a: &Axis, g: &InkBox) -> bool {
    g.x0 < a.x1 - LABEL_INSET_PT
        && g.x1 > a.x0 + LABEL_INSET_PT
        && g.y0 < a.y1 - LABEL_INSET_PT
        && g.y1 > a.y0 + LABEL_INSET_PT
}

/// The labels are a table's row labels (other cells share their rows in one
/// column, aligned on its left edge, right edge or centre) or a table row
/// (cells sit above or below most of them).
fn is_table_line(a: &Axis, toks: &[Tok], on_axis: &HashSet<usize>) -> bool {
    let tol = COLUMN_TOL_EM * a.size;
    let edges: [fn(&Tok) -> f64; 3] = [|t| t.x0, |t| t.x1, |t| t.cx()];
    let mut hits: [Vec<(f64, usize)>; 3] = Default::default();
    for (k, &ti) in a.toks.iter().enumerate() {
        let t = &toks[ti];
        for (j, o) in toks.iter().enumerate() {
            if a.toks.contains(&j) {
                continue;
            }
            let dy = (o.y - t.y).abs();
            if a.vertical {
                // A dual-axis plot's other axis (or a neighbouring chart's
                // axis) shares the rows.
                if dy > ROW_TOL_EM * t.size || on_axis.contains(&j) {
                    continue;
                }
                for (e, edge) in edges.iter().enumerate() {
                    hits[e].push((edge(o), k));
                }
            } else if dy > ROW_TOL_EM * t.size
                && dy <= ALIGNED_WINDOW_EM * t.size
                && (o.cx() - t.cx()).abs() <= tol.max(ALIGNED_PITCH_FRACTION * a.pitch)
            {
                hits[0].push((t.cx(), k));
            }
        }
    }
    let need = (TABLE_ROW_FRACTION * a.toks.len() as f64).ceil() as usize;
    if !a.vertical {
        let mut ticks: Vec<usize> = hits[0].iter().map(|h| h.1).collect();
        ticks.sort_unstable();
        ticks.dedup();
        return ticks.len() >= need;
    }
    hits.iter_mut().any(|h| has_shared_column(h, tol, need))
}

/// Most of the labels are footnote markers raised on the text they follow
/// (stepped note numbers on consecutive rows of a year column), not ticks.
fn is_marker_run(a: &Axis, toks: &[Tok]) -> bool {
    let need = (TABLE_ROW_FRACTION * a.toks.len() as f64).ceil() as usize;
    let marks = a.toks.iter().filter(|&&ti| toks.iter().any(|o| raised_on(&toks[ti], o))).count();
    marks >= need
}

/// Is `mark` set smaller, raised on `base`'s row and abutting its end (a
/// footnote marker on `base`)?
fn raised_on(mark: &Tok, base: &Tok) -> bool {
    let rise = mark.y - base.y;
    let gap = mark.x0 - base.x1;
    mark.size <= MARK_SIZE_RATIO * base.size
        && rise > 0.0
        && rise <= MARK_MAX_RISE_EM * base.size
        && gap.abs() <= MARK_ABUT_EM * base.size
}

/// Some column of `hits` (`(edge, axis row)`), `tol` wide, holds cells on at
/// least `need` distinct axis rows.
fn has_shared_column(hits: &mut [(f64, usize)], tol: f64, need: usize) -> bool {
    hits.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut i = 0;
    while i < hits.len() {
        let mut j = i;
        while j + 1 < hits.len() && hits[j + 1].0 - hits[i].0 <= tol {
            j += 1;
        }
        let mut rows: Vec<usize> = hits[i..=j].iter().map(|h| h.1).collect();
        rows.sort_unstable();
        rows.dedup();
        if rows.len() >= need {
            return true;
        }
        i = j + 1;
    }
    false
}
