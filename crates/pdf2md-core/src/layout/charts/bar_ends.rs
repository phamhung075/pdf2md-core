// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! End-labelled bar charts as tables.
//!
//! Each bar is one filled rectangle grown from a baseline shared by all the
//! chart's bars (the left edge of horizontal bars, the bottom of columns),
//! its value printed just past its end. With one colour the chart is one
//! series: a category-by-value table headed by the unit set at the plot's
//! corner (`Percent`), or by nothing. With several colours the bars are
//! clustered, one bar per series in each category, in the same order in
//! every cluster, and each colour is named by a legend swatch: a
//! category-by-series table.
//!
//! The table is built only when every piece maps without doubt: each value
//! starts just past exactly one bar's end, on that bar's band; no other number
//! sits on the plot (between bars, inside a bar, a second value past a bar);
//! every bar's length is its value to one scale, from at least two distinct
//! values (equal marks are not bars); every cluster has a category label and
//! no label is left without a cluster. A bar with no value leaves its cell
//! empty. Charts on a value axis keep their chart text (see `split_charts`).
//!
//! Clustered horizontal bars may sit under group headings, each a row of its
//! own with empty cells ([`super::bar_groups`]): runs of clusters on one
//! baseline, a heading's slot apart, are tried as one chart first.

use super::bar_ends_parts::{corner_unit, groups, scaled, Geometry};
use super::bar_groups::{headings, Plot, WIDE_GAP_BARS};
use super::bar_labels::{category_labels, orphan_label};
use super::bars::{cell, Band, BarTable};
use super::legend::{series, Entry};
use super::tokens::{tick_value, Tok};
use crate::layout::glyph_stream::FillRect;

/// Bars of one chart share their baseline and thickness within this many
/// points.
const EDGE_TOL_PT: f64 = 0.75;
/// Consecutive bars of one chart are at most this many bar thicknesses apart.
const BAND_GAP_MAX: f64 = WIDE_GAP_BARS;
/// Runs of bars on one baseline at most this many bar thicknesses apart may
/// be one chart with a group heading between them (a bound on the work: the
/// heading's slot itself is checked in [`super::bar_groups`]).
const HEADING_GAP_MAX: f64 = 8.0;
/// A chart has at least this many categories.
const MIN_CATEGORIES: usize = 2;
/// A value starts at most this many em of its size past its bar's end.
const END_GAP_EM: f64 = 1.5;
/// A value may start this many points short of its bar's end.
const END_OVERLAP_PT: f64 = 1.0;
/// Numbers up to this many em past the longest bar's end sit on the plot.
const PLOT_REACH_EM: f64 = 8.0;
/// At least this fraction of a chart's bars carry a value.
const MIN_VALUED_FRACTION: f64 = 0.5;

/// Lengthwise and crosswise extent of a fill for a bar orientation.
pub(super) fn along(f: &FillRect, horizontal: bool) -> ((f64, f64), (f64, f64)) {
    if horizontal {
        ((f.x0, f.x1), (f.y0, f.y1))
    } else {
        ((f.y0, f.y1), (f.x0, f.x1))
    }
}

/// Lengthwise start and crosswise centre of a token.
fn tok_at(t: &Tok, horizontal: bool) -> (f64, f64) {
    if horizontal {
        (t.x0, t.cy())
    } else {
        (t.bottom(), t.cx())
    }
}

/// Runs of bars on one baseline, of one thickness, side by side in reading
/// order (top-down rows, left-to-right columns), as chains of runs a heading's
/// gap apart.
fn runs(cands: &[usize], fills: &[FillRect], horizontal: bool) -> Vec<Vec<Vec<usize>>> {
    let key = |i: usize| {
        let ((l0, _), (c0, c1)) = along(&fills[i], horizontal);
        (l0, c1 - c0)
    };
    let mut seen = vec![false; cands.len()];
    let mut out = Vec::new();
    for a in 0..cands.len() {
        if seen[a] {
            continue;
        }
        let (base, thick) = key(cands[a]);
        let mut set: Vec<usize> = Vec::new();
        for b in a..cands.len() {
            let (l, t) = key(cands[b]);
            if !seen[b] && (l - base).abs() <= EDGE_TOL_PT && (t - thick).abs() <= EDGE_TOL_PT {
                seen[b] = true;
                set.push(cands[b]);
            }
        }
        let cross = |i: &usize| along(&fills[*i], horizontal).1;
        if horizontal {
            set.sort_by(|a, b| cross(b).1.total_cmp(&cross(a).1));
        } else {
            set.sort_by(|a, b| cross(a).0.total_cmp(&cross(b).0));
        }
        let mut chain: Vec<Vec<usize>> = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        for i in set {
            if let Some(&p) = run.last() {
                let gap = if horizontal { cross(&p).0 - cross(&i).1 } else { cross(&i).0 - cross(&p).1 };
                if gap > BAND_GAP_MAX * thick {
                    close(&mut out, &mut chain, std::mem::take(&mut run), gap <= HEADING_GAP_MAX * thick);
                }
            }
            run.push(i);
        }
        close(&mut out, &mut chain, run, false);
    }
    out
}

/// Ends `run`: onto `chain` (a run too short for a chart is left out), which
/// goes on to the next run when `joins`.
fn close(out: &mut Vec<Vec<Vec<usize>>>, chain: &mut Vec<Vec<usize>>, run: Vec<usize>, joins: bool) {
    if run.len() >= MIN_CATEGORIES {
        chain.push(run);
    }
    if !joins && !chain.is_empty() {
        out.push(std::mem::take(chain));
    }
}

/// Every end-labelled bar chart on the page, as a table.
pub(super) fn end_tables(toks: &[Tok], fills: &[FillRect], legend: &[Entry]) -> Vec<BarTable> {
    let numbers: Vec<usize> = (0..toks.len()).filter(|&i| tick_value(&toks[i].text).is_some()).collect();
    if numbers.len() < MIN_CATEGORIES || fills.len() < MIN_CATEGORIES {
        return Vec::new();
    }
    let names: Vec<usize> = legend.iter().flat_map(|e| e.names.iter().copied()).collect();
    // Bars: every fill but the swatches; a fill painted twice is one bar.
    let same = |a: &FillRect, b: &FillRect| {
        a.colour == b.colour && [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].iter().all(|d| d.abs() <= EDGE_TOL_PT)
    };
    let mut cands: Vec<usize> = Vec::new();
    for i in 0..fills.len() {
        if !legend.iter().any(|e| e.swatch == i) && !cands.iter().any(|&j| same(&fills[i], &fills[j])) {
            cands.push(i);
        }
    }
    let mut out: Vec<BarTable> = Vec::new();
    for horizontal in [true, false] {
        let geo = Geometry { toks, fills, horizontal };
        for chain in runs(&cands, fills, horizontal) {
            // Runs a heading apart: one chart of several groups, if every
            // piece maps; else each run on its own.
            if horizontal && chain.len() > 1 {
                if let Some(t) = table(&geo, &chain.concat(), &numbers, &names, legend) {
                    out.push(t);
                    continue;
                }
            }
            for run in &chain {
                out.extend(table(&geo, run, &numbers, &names, legend));
            }
        }
    }
    out
}

/// One chart's table, or `None` when any piece does not map without doubt.
fn table(geo: &Geometry, run: &[usize], numbers: &[usize], names: &[usize], legend: &[Entry]) -> Option<BarTable> {
    let (toks, fills, horizontal) = (geo.toks, geo.fills, geo.horizontal);
    let free = |i: &usize| !names.contains(i);
    // Each bar's value: the first number starting just past its end, on its
    // band (a second one is left over, and refused below as a stray). A
    // number on the bands of two bars painted over each other is neither's.
    let mut values: Vec<Option<usize>> = vec![None; run.len()];
    for &ti in numbers.iter().filter(|i| free(i)) {
        let t = &toks[ti];
        let (start, mid) = tok_at(t, horizontal);
        let past = |b: usize| {
            let ((_, end), (c0, c1)) = along(&fills[b], horizontal);
            mid > c0 && mid < c1 && start >= end - END_OVERLAP_PT && start <= end + END_GAP_EM * t.size
        };
        let mut ends = (0..run.len()).filter(|&k| past(run[k]));
        match (ends.next(), ends.next()) {
            (Some(_), Some(_)) => return None,
            (Some(k), None) if values[k].is_none() => values[k] = Some(ti),
            _ => {}
        }
    }
    let used: Vec<usize> = values.iter().flatten().copied().collect();
    if used.is_empty() || (used.len() as f64) < MIN_VALUED_FRACTION * run.len() as f64 {
        return None;
    }
    let mut sizes: Vec<f64> = used.iter().map(|&t| toks[t].size).collect();
    sizes.sort_by(f64::total_cmp);
    let em = sizes[sizes.len() / 2];
    // No other number on the plot: between the bars, inside one, or a
    // second one past a bar's end.
    let ((base, _), _) = along(&fills[run[0]], horizontal);
    let reach = run.iter().map(|&b| along(&fills[b], horizontal).0 .1).fold(base, f64::max) + PLOT_REACH_EM * em;
    let (lo, hi) = run.iter().map(|&b| along(&fills[b], horizontal).1).fold((f64::INFINITY, f64::NEG_INFINITY), |a, c| (a.0.min(c.0), a.1.max(c.1)));
    let on_plot = |t: &Tok| {
        let (l0, l1, mid) = if horizontal { (t.x0, t.x1, t.cy()) } else { (t.bottom(), t.top(), t.cx()) };
        mid >= lo && mid <= hi && l1 > base && l0 < reach
    };
    if numbers.iter().any(|i| free(i) && !used.contains(i) && on_plot(&toks[*i])) {
        return None;
    }
    // Nor, beside horizontal bars, a run starting on the plot with a number
    // glued to other text (`5.2  6.9`, a value after a number hidden in its
    // bar): its bar would read as having no value. (Over columns the plot's
    // reach takes in the chart's title.)
    let glued = |(i, t): (usize, &Tok)| {
        free(&i) && t.x0 >= base && tick_value(&t.text).is_none() && t.text.contains(|c: char| c.is_ascii_digit()) && on_plot(t)
    };
    if horizontal && toks.iter().enumerate().any(glued) {
        return None;
    }
    if !scaled(geo, run, &values) {
        return None;
    }
    // Clusters: one bar per series, in one colour order.
    let clusters = groups(geo, run)?;
    let colours: Vec<_> = clusters[0].iter().map(|&k| fills[run[k]].colour).collect();
    let bands: Vec<Band> = clusters
        .iter()
        .map(|c| {
            let segs: Vec<usize> = c.iter().map(|&k| run[k]).collect();
            let fold = |g: fn(&FillRect) -> f64, min: bool| {
                segs.iter().map(|&s| g(&fills[s])).fold(if min { f64::INFINITY } else { f64::NEG_INFINITY }, |a, b| if min { a.min(b) } else { a.max(b) })
            };
            Band { x0: fold(|r| r.x0, true), y0: fold(|r| r.y0, true), x1: fold(|r| r.x1, false), y1: fold(|r| r.y1, false), segs }
        })
        .collect();
    // Group headings, over horizontal bars.
    let heads = if horizontal {
        let swatches: Vec<usize> = legend.iter().map(|e| e.swatch).collect();
        let taken = [used.as_slice(), names].concat();
        let thick = along(&fills[run[0]], true).1;
        let plot = Plot { toks, fills, taken: &taken, swatches: &swatches, left: base, reach, thick: thick.1 - thick.0, em };
        headings(&plot, &bands)?
    } else {
        Vec::new()
    };
    // A bar-less label over a single series stays a doubt (a heading, or a
    // category drawn with no bar).
    if colours.len() == 1 && !heads.is_empty() {
        return None;
    }
    let head_toks: Vec<usize> = heads.iter().flat_map(|(_, h)| h.iter().copied()).collect();
    let labels = category_labels(&bands, horizontal, toks, &[used.as_slice(), &head_toks].concat(), names, em)?;
    let mut taken: Vec<usize> = used.iter().chain(labels.iter().flatten()).copied().collect();
    if orphan_label(&bands, horizontal, toks, &[taken.as_slice(), names].concat(), &head_toks, em) {
        return None;
    }
    taken.extend(&head_toks);
    let mut extent = bands.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |a, b| {
        (a.0.min(b.x0), a.1.min(b.y0), a.2.max(b.x1), a.3.max(b.y1))
    });
    for tok in taken.iter().map(|&t| &toks[t]) {
        extent = (extent.0.min(tok.x0), extent.1.min(tok.bottom()), extent.2.max(tok.x1), extent.3.max(tok.top()));
    }
    let (series_heads, order, zone) = if colours.len() == 1 {
        let unit = corner_unit(geo, run, &values, &[taken.as_slice(), names].concat());
        let mut zone = extent;
        if let Some(u) = unit {
            let t = &toks[u];
            zone = (zone.0.min(t.x0), zone.1.min(t.bottom()), zone.2.max(t.x1), zone.3.max(t.top()));
            taken.push(u);
        }
        (vec![unit.map(|u| cell(&toks[u].text)).unwrap_or_default()], vec![0], zone)
    } else {
        let (series, zone) = series(legend, &colours, extent, fills, toks, em)?;
        // Columns follow the legend; `order[j]` is column j's slot in a cluster.
        let order: Vec<usize> = series.iter().map(|e| colours.iter().position(|c| *c == e.colour)).collect::<Option<_>>()?;
        taken.extend(series.iter().flat_map(|e| e.names.iter().copied()));
        (series.iter().map(|e| cell(&e.name(toks))).collect(), order, zone)
    };
    let rows = Rows { clusters: &clusters, labels: &labels, values: &values, heads: &heads };
    Some(assemble(toks, &rows, &series_heads, &order, zone, &taken))
}

/// A chart's rows: each cluster (indices into the run) with its label tokens
/// and each bar's value, and the group headings `(cluster after, tokens)`.
struct Rows<'a> {
    clusters: &'a [Vec<usize>],
    labels: &'a [Vec<usize>],
    values: &'a [Option<usize>],
    heads: &'a [(usize, Vec<usize>)],
}

/// The table's markdown and extent.
fn assemble(toks: &[Tok], rows: &Rows, heads: &[String], order: &[usize], zone: (f64, f64, f64, f64), taken: &[usize]) -> BarTable {
    let mut lines = vec![
        format!("| |{}", heads.iter().map(|h| format!(" {h} |")).collect::<String>()),
        format!("| --- |{}", " --- |".repeat(heads.len())),
    ];
    let text = |line: &[usize]| line.iter().map(|&t| toks[t].text.trim()).collect::<Vec<_>>().join(" ");
    let values = rows.values;
    for (k, (c, label)) in rows.clusters.iter().zip(rows.labels).enumerate() {
        for (_, head) in rows.heads.iter().filter(|(at, _)| *at == k) {
            lines.push(format!("| {} |{}", cell(&text(head)), " |".repeat(heads.len())));
        }
        let text = text(label);
        let cells: String = order
            .iter()
            .map(|&slot| format!(" {} |", values[c[slot]].map(|t| cell(&toks[t].text)).unwrap_or_default()))
            .collect();
        lines.push(format!("| {} |{cells}", cell(&text)));
    }
    let (x0, y0, x1, y1) = zone;
    let size = taken.iter().map(|&t| toks[t].size).fold(0.0, f64::max);
    let spans = taken.iter().map(|&t| (toks[t].line, toks[t].span_lo, toks[t].span_hi)).collect();
    BarTable { spans, size, lines, x0, y0, x1, y1 }
}
