// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labelled stacked bar charts as tables.
//!
//! A stacked bar is a run of filled segments laid end to end (left to right
//! for horizontal bars, bottom up for columns), each segment painted in the
//! colour of one legend swatch and carrying its value printed inside. The
//! bars of one chart lie side by side at an even pitch, and each has its
//! category label beside it (left of a horizontal bar, under a column). Such a
//! chart is a table: one row per category, one column per series, each value
//! in the cell of its bar's category and its segment's series.
//!
//! The table is built only when every piece maps without doubt: every value
//! sits inside exactly one segment and no segment holds two; every segment's
//! colour has a legend entry near the chart; every bar has a category label;
//! no other number sits on a bar's band (a total or an outside label would
//! map to no series). A segment too narrow for its label leaves its cell
//! empty; values never shift. Bars with no value inside stay a picture.

use super::bar_labels::{category_labels, stray_values};
use super::legend::{entries, Entry};
use super::tokens::{tick_value, Tok};
use crate::layout::glyph_stream::FillRect;
use crate::layout::Span;

/// Segments of one bar share their cross edges within this many points.
const EDGE_TOL_PT: f64 = 0.75;
/// Consecutive segments of one bar meet within this many points.
const JOIN_GAP_PT: f64 = 2.0;
/// Bars of one chart are at most this many bar thicknesses apart.
const BAND_GAP_MAX: f64 = 2.5;
/// Bars of one chart differ in thickness by at most this factor.
const THICKNESS_RATIO_MAX: f64 = 1.5;
/// A chart has at least this many bars, and this many of them stacked.
const MIN_BARS: usize = 2;
/// A chart's legend entries lie within this many em of its bars.
const LEGEND_REACH_EM: f64 = 8.0;
/// Legend entries whose swatches' tops are this many em apart are on
/// different legend rows.
const LEGEND_ROW_EM: f64 = 0.5;
/// At least this fraction of a chart's segments carry a value.
const MIN_LABELLED_FRACTION: f64 = 0.5;

/// A bar chart read as a table: the spans it used (`(line, first span,
/// one past the last span)`), their largest size, its markdown lines, and the
/// extent of its bars, labels and legend.
#[derive(Clone, Debug)]
pub(crate) struct BarTable {
    pub spans: Vec<(usize, usize, usize)>,
    pub size: f64,
    pub lines: Vec<String>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// One bar: its segments (fill indices) in stacking order.
#[derive(Clone, Debug)]
pub(super) struct Band {
    pub segs: Vec<usize>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Band {
    pub fn centre(&self, horizontal: bool) -> f64 {
        if horizontal {
            0.5 * (self.y0 + self.y1)
        } else {
            0.5 * (self.x0 + self.x1)
        }
    }
    fn thickness(&self, horizontal: bool) -> f64 {
        if horizontal {
            self.y1 - self.y0
        } else {
            self.x1 - self.x0
        }
    }
}

/// Lengthwise and crosswise extent of a fill for a bar orientation.
fn spans(f: &FillRect, horizontal: bool) -> ((f64, f64), (f64, f64)) {
    if horizontal {
        ((f.x0, f.x1), (f.y0, f.y1))
    } else {
        ((f.y0, f.y1), (f.x0, f.x1))
    }
}

/// Runs of segments laid end to end along `horizontal` bars.
fn bands(segs: &[usize], fills: &[FillRect], horizontal: bool) -> Vec<Band> {
    let mut order: Vec<usize> = segs.to_vec();
    order.sort_by(|&a, &b| {
        let ((la, _), (ca, _)) = spans(&fills[a], horizontal);
        let ((lb, _), (cb, _)) = spans(&fills[b], horizontal);
        ca.total_cmp(&cb).then(la.total_cmp(&lb))
    });
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for &s in &order {
        let ((l0, _), (c0, c1)) = spans(&fills[s], horizontal);
        let joins = runs.iter_mut().rev().find(|r| {
            let ((_, pl1), (pc0, pc1)) = spans(&fills[*r.last().unwrap_or(&s)], horizontal);
            (pc0 - c0).abs() <= EDGE_TOL_PT && (pc1 - c1).abs() <= EDGE_TOL_PT && (l0 - pl1).abs() <= JOIN_GAP_PT
        });
        match joins {
            Some(r) => r.push(s),
            None => runs.push(vec![s]),
        }
    }
    runs.into_iter()
        .map(|segs| {
            let f = |g: fn(&FillRect) -> f64, min: bool| {
                segs.iter().map(|&s| g(&fills[s])).fold(if min { f64::INFINITY } else { f64::NEG_INFINITY }, |a, b| if min { a.min(b) } else { a.max(b) })
            };
            Band { x0: f(|r| r.x0, true), y0: f(|r| r.y0, true), x1: f(|r| r.x1, false), y1: f(|r| r.y1, false), segs }
        })
        .collect()
}

/// Bars that lie side by side at a steady pitch, in reading order (top-down
/// rows, left-to-right columns), where some bar carries a value.
fn charts(mut bands: Vec<Band>, horizontal: bool, valued: &[bool]) -> Vec<Vec<Band>> {
    if horizontal {
        bands.sort_by(|a, b| b.y1.total_cmp(&a.y1));
    } else {
        bands.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    }
    let mut out: Vec<Vec<Band>> = Vec::new();
    // Charts with a bar painted over another: not read.
    let mut clashed: Vec<bool> = Vec::new();
    for b in bands {
        let overlaps = |o: &Band| {
            let (lengthwise, crosswise) = if horizontal {
                (b.x0.max(o.x0) < b.x1.min(o.x1), b.y1.min(o.y1) - b.y0.max(o.y0))
            } else {
                (b.y0.max(o.y0) < b.y1.min(o.y1), b.x1.min(o.x1) - b.x0.max(o.x0))
            };
            lengthwise && crosswise > EDGE_TOL_PT
        };
        let mut clash = false;
        for (c, flag) in out.iter().zip(clashed.iter_mut()) {
            if c.iter().any(overlaps) {
                *flag = true;
                clash = true;
            }
        }
        // The next bar of a chart: one gap further on, as thick, and level
        // with it lengthwise (another chart beside it interleaves in order).
        let next_to = |prev: &Band| {
            let gap = if horizontal { prev.y0 - b.y1 } else { b.x0 - prev.x1 };
            let level = if horizontal { b.x0 < prev.x1 && prev.x0 < b.x1 } else { b.y0 < prev.y1 && prev.y0 < b.y1 };
            let (t0, t1) = (prev.thickness(horizontal), b.thickness(horizontal));
            level && gap >= -EDGE_TOL_PT && gap <= BAND_GAP_MAX * t0.max(t1) && t0.max(t1) <= THICKNESS_RATIO_MAX * t0.min(t1)
        };
        match out.iter_mut().zip(clashed.iter_mut()).rev().find(|(c, _)| c.last().is_some_and(next_to)) {
            Some((c, flag)) => {
                *flag |= clash;
                c.push(b)
            }
            None => {
                out.push(vec![b]);
                clashed.push(clash);
            }
        }
    }
    let mut keep = clashed.into_iter().map(|c| !c);
    out.retain(|_| keep.next().unwrap_or(false));
    out.retain(|c| {
        c.len() >= MIN_BARS
            && c.iter().filter(|b| b.segs.len() > 1).count() >= MIN_BARS
            && c.iter().any(|b| b.segs.iter().any(|&s| valued[s]))
    });
    out
}

fn rect_gap(a: (f64, f64, f64, f64), b: &FillRect) -> f64 {
    let dx = (b.x0 - a.2).max(a.0 - b.x1).max(0.0);
    let dy = (b.y0 - a.3).max(a.1 - b.y1).max(0.0);
    dx.hypot(dy)
}

fn cell(s: &str) -> String {
    s.trim().replace('|', "\\|")
}

/// Tokens with every run of numbers drawn one span each (`5 4`, the values
/// of two narrow segments set close) split into one token per number.
fn split_numbers(toks: &[Tok], lines: &[Vec<Span>]) -> Vec<Tok> {
    let mut out = Vec::with_capacity(toks.len());
    for t in toks {
        let spans = &lines[t.line][t.span_lo..t.span_hi];
        let parts: Vec<&Span> = spans.iter().filter(|s| !s.text.trim().is_empty()).collect();
        let words = t.text.split_whitespace().count();
        let numbers = parts.len() == words && words > 1 && parts.iter().all(|s| tick_value(s.text.trim()).is_some());
        if !numbers {
            out.push(t.clone());
            continue;
        }
        for (k, s) in spans.iter().enumerate().filter(|(_, s)| !s.text.trim().is_empty()) {
            let si = t.span_lo + k;
            let text = s.text.trim().to_string();
            out.push(Tok { text, x0: s.x, x1: s.x + s.advance, y: s.y, size: s.size, bold: s.is_bold, line: t.line, span_lo: si, span_hi: si + 1 });
        }
    }
    out
}

/// Every labelled stacked bar chart on the page, as a table.
pub(crate) fn find_bar_tables(lines: &[Vec<Span>], toks: &[Tok], fills: &[FillRect]) -> Vec<BarTable> {
    let toks = &split_numbers(toks, lines);
    let legend = entries(toks, fills);
    if legend.len() < MIN_BARS {
        return Vec::new();
    }
    let swatch: Vec<usize> = legend.iter().map(|e| e.swatch).collect();
    let names: Vec<usize> = legend.iter().flat_map(|e| e.names.iter().copied()).collect();
    // Segments in a legend colour; a segment painted twice is one segment.
    let same = |a: &FillRect, b: &FillRect| {
        a.colour == b.colour && [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].iter().all(|d| d.abs() <= EDGE_TOL_PT)
    };
    let mut segs: Vec<usize> = Vec::new();
    for i in 0..fills.len() {
        if !swatch.contains(&i) && legend.iter().any(|e| e.colour == fills[i].colour) && !segs.iter().any(|&j| same(&fills[i], &fills[j])) {
            segs.push(i);
        }
    }
    // Each number belongs to the segment around its centre (two segments
    // around one point overlap, and their chart is not read).
    let mut inside: Vec<Vec<usize>> = vec![Vec::new(); fills.len()];
    for (ti, t) in toks.iter().enumerate() {
        if tick_value(&t.text).is_none() {
            continue;
        }
        let (cx, cy) = (t.cx(), t.cy());
        let around = segs.iter().copied().find(|&s| {
            let f = &fills[s];
            cx > f.x0 && cx < f.x1 && cy > f.y0 && cy < f.y1
        });
        if let Some(s) = around {
            inside[s].push(ti);
        }
    }
    let valued: Vec<bool> = inside.iter().map(|v| !v.is_empty()).collect();
    let across = charts(bands(&segs, fills, true), true, &valued);
    let down = charts(bands(&segs, fills, false), false, &valued);
    // Segments that stack both ways are a grid of coloured cells, not bars.
    let (horizontal, found) = match (across.is_empty(), down.is_empty()) {
        (false, true) => (true, across),
        (true, false) => (false, down),
        _ => return Vec::new(),
    };
    found.into_iter().filter_map(|bars| table(&bars, horizontal, toks, fills, &legend, &inside, &names)).collect()
}

/// One chart's table, or `None` when any piece does not map without doubt.
fn table(
    bars: &[Band],
    horizontal: bool,
    toks: &[Tok],
    fills: &[FillRect],
    legend: &[Entry],
    inside: &[Vec<usize>],
    names: &[usize],
) -> Option<BarTable> {
    let all: Vec<usize> = bars.iter().flat_map(|b| b.segs.iter().copied()).collect();
    // A bar with no value at all, or a segment with two, is not read.
    if all.iter().any(|&s| inside[s].len() > 1) || bars.iter().any(|b| b.segs.iter().all(|&s| inside[s].is_empty())) {
        return None;
    }
    let labelled = all.iter().filter(|&&s| !inside[s].is_empty()).count();
    if (labelled as f64) < MIN_LABELLED_FRACTION * all.len() as f64 {
        return None;
    }
    let mut used: Vec<usize> = all.iter().flat_map(|&s| inside[s].iter().copied()).collect();
    let mut sizes: Vec<f64> = used.iter().map(|&t| toks[t].size).collect();
    sizes.sort_by(f64::total_cmp);
    let em = sizes[sizes.len() / 2];
    if stray_values(bars, horizontal, toks, &used, em) {
        return None;
    }
    let labels = category_labels(bars, horizontal, toks, &used, names, em)?;
    let mut extent = bars.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |a, b| {
        (a.0.min(b.x0), a.1.min(b.y0), a.2.max(b.x1), a.3.max(b.y1))
    });
    for tok in labels.iter().flatten().map(|&t| &toks[t]) {
        extent = (extent.0.min(tok.x0), extent.1.min(tok.bottom()), extent.2.max(tok.x1), extent.3.max(tok.top()));
    }
    // Series: the legend grows from the chart one entry at a time, each the
    // nearest entry of a colour still unnamed (a legend listed down the side,
    // or set wide along a row, reaches the chart through its own entries and
    // their names).
    let mut colours: Vec<_> = Vec::new();
    for &s in &all {
        if !colours.contains(&fills[s].colour) {
            colours.push(fills[s].colour);
        }
    }
    let mut series: Vec<&Entry> = Vec::new();
    let mut zone = extent;
    while series.len() < colours.len() {
        let gap = |e: &Entry| rect_gap(zone, &fills[e.swatch]);
        let e = legend
            .iter()
            .filter(|e| colours.contains(&e.colour) && !series.iter().any(|s| s.colour == e.colour))
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        if gap(e) > LEGEND_REACH_EM * em {
            return None;
        }
        // The entry's name reaches on to the next entry.
        for t in e.names.iter().map(|&t| &toks[t]) {
            zone = (zone.0.min(t.x0), zone.1.min(t.bottom()), zone.2.max(t.x1), zone.3.max(t.top()));
        }
        series.push(e);
    }
    if series.len() < MIN_BARS {
        return None;
    }
    let tol = LEGEND_ROW_EM * em;
    series.sort_by(|a, b| {
        let (fa, fb) = (&fills[a.swatch], &fills[b.swatch]);
        if (fa.y1 - fb.y1).abs() <= tol {
            fa.x0.total_cmp(&fb.x0)
        } else {
            fb.y1.total_cmp(&fa.y1)
        }
    });
    let mut lines = vec![
        format!("| |{}", series.iter().map(|e| format!(" {} |", cell(&e.name(toks)))).collect::<String>()),
        format!("| --- |{}", " --- |".repeat(series.len())),
    ];
    for (b, label) in bars.iter().zip(&labels) {
        // One segment per series in each bar.
        let mut row: Vec<Option<String>> = vec![None; series.len()];
        for &s in &b.segs {
            let k = series.iter().position(|e| e.colour == fills[s].colour)?;
            if row[k].is_some() {
                return None;
            }
            row[k] = Some(inside[s].first().map(|&t| cell(&toks[t].text)).unwrap_or_default());
        }
        let text = label.iter().map(|&t| toks[t].text.trim()).collect::<Vec<_>>().join(" ");
        let cells: String = row.iter().map(|c| format!(" {} |", c.as_deref().unwrap_or(""))).collect();
        lines.push(format!("| {} |{cells}", cell(&text)));
        used.extend(label.iter().copied());
    }
    for e in &series {
        used.extend(e.names.iter().copied());
    }
    // The table covers the bars, their labels and the legend.
    let (x0, y0, x1, y1) = zone;
    let size = used.iter().map(|&t| toks[t].size).fold(0.0, f64::max);
    let spans = used.iter().map(|&t| (toks[t].line, toks[t].span_lo, toks[t].span_hi)).collect();
    Some(BarTable { spans, size, lines, x0, y0, x1, y1 })
}
