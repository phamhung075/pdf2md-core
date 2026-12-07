// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! From a value axis to a chart region: the plot ink beside the axis, then
//! the chart's own small text around it (legend, axis titles, category and
//! data labels, source notes) and its bold title.

use super::axis::Axis;
use super::tokens::Tok;
use crate::layout::glyph_stream::InkBox;
use crate::layout::reading_order::{estimate_body_size, H3_MIN_RATIO};

/// Plot ink joins the region when it lies within this many em of it.
const GROW_GAP_EM: f64 = 1.5;
/// Plot ink stays within one tick pitch of the axis's first and last tick.
const BAND_SLACK_PITCHES: f64 = 1.0;
/// Text inside the region is chart text up to this multiple of the tick size.
const INSIDE_MAX_RATIO: f64 = 1.6;
/// Text next to the region is chart text up to this multiple of the tick size
/// (legend, axis titles, source notes are set at or near the tick size; the
/// page's body text is larger).
const ADJACENT_MAX_RATIO: f64 = 1.2;
/// "Next to" means within this many em of the tick size.
const ADJACENT_GAP_EM: f64 = 2.0;
/// A bold title above the region may be up to this multiple of the tick size.
const TITLE_MAX_RATIO: f64 = 1.6;
/// A title sits within this many em of its own size above the region.
const TITLE_GAP_EM: f64 = 2.0;
/// The tick labels' box is shrunk by this much (points) before ink is tested
/// against it, so a gridline ending flush with a label does not count.
const LABEL_INSET_PT: f64 = 0.5;
/// A label row joins a plot it spans at least this fraction of (the narrower
/// of the two widths).
const AXIS_ROW_OVERLAP: f64 = 0.5;
/// Regions this close (points) are one chart (a dual-axis plot).
const MERGE_GAP_PT: f64 = 2.0;

/// Axis-aligned box `(x0, y0, x1, y1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    fn union(self, o: Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    /// Chebyshev gap between two boxes (0 when they touch or overlap).
    fn gap(self, o: Rect) -> f64 {
        (o.x0 - self.x1).max(self.x0 - o.x1).max(o.y0 - self.y1).max(self.y0 - o.y1).max(0.0)
    }
    fn overlaps(self, o: Rect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
    fn contains_point(self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

fn ink_rect(g: &InkBox) -> Rect {
    Rect { x0: g.x0, y0: g.y0, x1: g.x1, y1: g.y1 }
}

pub(crate) fn tok_rect(t: &Tok) -> Rect {
    Rect { x0: t.x0, y0: t.bottom(), x1: t.x1, y1: t.top() }
}

/// One recognised chart: its region, tick size, and the tokens it claims.
#[derive(Clone, Debug)]
pub(crate) struct Chart {
    /// Region with everything claimed so far, title included.
    pub rect: Rect,
    /// Region without the title: what a title line must sit above.
    pub core: Rect,
    /// The plot itself: axes and plot ink, before any text was claimed.
    pub plot: Rect,
    pub tick_size: f64,
    /// Largest vertical-axis tick pitch (0 when the chart has none).
    pub pitch: f64,
    /// Bold title tokens above the plot.
    pub title: Vec<usize>,
    /// Every other token of the chart.
    pub body: Vec<usize>,
    /// Tick labels of the vertical value axes, top tick first: each axis
    /// reads as one unit. A horizontal axis reads as a row of labels.
    pub axes: Vec<Vec<usize>>,
    /// Tick labels of the horizontal axes, left tick first.
    pub rows: Vec<Vec<usize>>,
    /// Every axis's tick labels.
    pub ticks: Vec<usize>,
}

/// Box of an axis's tick labels, shrunk by [`LABEL_INSET_PT`].
fn label_rect(a: &Axis) -> Rect {
    Rect { x0: a.x0 + LABEL_INSET_PT, y0: a.y0 + LABEL_INSET_PT, x1: a.x1 - LABEL_INSET_PT, y1: a.y1 - LABEL_INSET_PT }
}

/// The axis plus every piece of plot ink chained to it inside the axis band.
fn plot_region(a: &Axis, ink: &[InkBox], all_labels: &[Rect]) -> Rect {
    let slack = BAND_SLACK_PITCHES * a.pitch;
    let mut r = Rect { x0: a.x0, y0: a.y0, x1: a.x1, y1: a.y1 };
    let band = r;
    let in_band = |g: &Rect| {
        if a.vertical {
            g.y0 >= band.y0 - slack && g.y1 <= band.y1 + slack
        } else {
            g.x0 >= band.x0 - slack && g.x1 <= band.x1 + slack
        }
    };
    let mut used = vec![false; ink.len()];
    let gap = GROW_GAP_EM * a.size;
    loop {
        let mut grew = false;
        for (i, g) in ink.iter().enumerate() {
            let g = ink_rect(g);
            // Ink painted under tick labels — a frame, a panel fill, a
            // page-area background, a neighbouring chart's panel — is not plot
            // ink and says nothing about where this plot ends (plot ink stops
            // short of its labels).
            let under_labels = all_labels.iter().any(|l| g.overlaps(*l));
            if used[i] || !in_band(&g) || under_labels || r.gap(g) > gap {
                continue;
            }
            used[i] = true;
            r = r.union(g);
            grew = true;
        }
        if !grew {
            return r;
        }
    }
}

/// Whether two plot regions are one chart: they touch (a dual-axis plot), or
/// a category/value row sits under (or over) a plot with a vertical axis,
/// within one tick pitch of it and mostly across the same width.
fn same_chart(a: &Chart, b: &Chart) -> bool {
    if a.rect.gap(b.rect) <= MERGE_GAP_PT {
        return true;
    }
    if a.axes.is_empty() == b.axes.is_empty() {
        return false;
    }
    let overlap = a.rect.x1.min(b.rect.x1) - a.rect.x0.max(b.rect.x0);
    let narrower = (a.rect.x1 - a.rect.x0).min(b.rect.x1 - b.rect.x0);
    overlap >= AXIS_ROW_OVERLAP * narrower && a.rect.gap(b.rect) <= a.pitch.max(b.pitch)
}

/// Merge axes into charts by their plot regions.
pub(crate) fn charts_from_axes(axes: &[Axis], ink: &[InkBox]) -> Vec<Chart> {
    let labels: Vec<Rect> = axes.iter().map(label_rect).collect();
    let mut charts: Vec<Chart> = Vec::new();
    for a in axes {
        let rect = plot_region(a, ink, &labels);
        let (axes, rows, pitch) = if a.vertical {
            (vec![a.toks.clone()], Vec::new(), a.pitch)
        } else {
            (Vec::new(), vec![a.toks.clone()], 0.0)
        };
        let mut chart = Chart {
            rect,
            core: rect,
            plot: rect,
            tick_size: a.size,
            pitch,
            title: Vec::new(),
            body: Vec::new(),
            axes,
            rows,
            ticks: a.toks.clone(),
        };
        while let Some(k) = charts.iter().position(|c| same_chart(c, &chart)) {
            let other = charts.swap_remove(k);
            chart.rect = chart.rect.union(other.rect);
            chart.core = chart.rect;
            chart.plot = chart.rect;
            chart.tick_size = chart.tick_size.min(other.tick_size);
            chart.pitch = chart.pitch.max(other.pitch);
            chart.axes.extend(other.axes);
            chart.rows.extend(other.rows);
            chart.ticks.extend(other.ticks);
        }
        charts.push(chart);
    }
    charts
}

/// Body size of the page's text outside the charts: every character of a
/// token that is neither a tick label nor inside a plot votes once, so a few
/// long prose lines outweigh many short labels.
fn body_size(charts: &[Chart], toks: &[Tok]) -> f64 {
    let sizes: Vec<f64> = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| !charts.iter().any(|c| c.ticks.contains(i) || c.plot.contains_point(t.cx(), t.cy())))
        .flat_map(|(_, t)| std::iter::repeat_n(t.size, t.text.chars().count()))
        .collect();
    estimate_body_size(&sizes)
}

/// Claim the chart text of every chart: tokens inside the region, then small
/// tokens chained to it and bold titles just above it. A token is claimed once.
pub(crate) fn claim_text(charts: &mut [Chart], toks: &[Tok]) {
    // A bold line the heading pass grades as a heading is the page's section
    // heading, never a chart's title, however close it sits above the plot.
    let heading_min = H3_MIN_RATIO * body_size(charts, toks);
    let mut owner: Vec<Option<usize>> = vec![None; toks.len()];
    for (ci, c) in charts.iter().enumerate() {
        for &t in &c.ticks {
            owner[t] = Some(ci);
        }
    }
    for (ci, c) in charts.iter_mut().enumerate() {
        for (ti, t) in toks.iter().enumerate() {
            if owner[ti].is_none() && t.size <= INSIDE_MAX_RATIO * c.tick_size && c.rect.contains_point(t.cx(), t.cy()) {
                owner[ti] = Some(ci);
            }
        }
    }
    // Each free token goes to the nearest chart that can claim it, so a label
    // between two charts joins its own plot, whichever chart grows first.
    loop {
        let mut grew = false;
        for (ti, t) in toks.iter().enumerate() {
            if owner[ti].is_some() {
                continue;
            }
            let r = tok_rect(t);
            let best = charts
                .iter()
                .enumerate()
                .filter_map(|(ci, c)| {
                    if t.bold && t.size >= heading_min {
                        return None;
                    }
                    let adjacent = t.size <= ADJACENT_MAX_RATIO * c.tick_size
                        && c.rect.gap(r) <= ADJACENT_GAP_EM * c.tick_size;
                    let title = !adjacent && is_title(c, t, toks);
                    (adjacent || title).then(|| (ci, title, c.rect.gap(r)))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((ci, title, _)) = best {
                let c = &mut charts[ci];
                owner[ti] = Some(ci);
                c.rect = c.rect.union(r);
                if title {
                    c.title.push(ti);
                } else {
                    c.core = c.core.union(r);
                }
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    for (ti, o) in owner.iter().enumerate() {
        if let Some(ci) = o {
            if !charts[*ci].title.contains(&ti) {
                charts[*ci].body.push(ti);
            }
        }
    }
    // A bold line set at the title position — above the plot, with no other
    // chart text above it — is the title even when it is small enough to have
    // been claimed as adjacent text. Bold tick labels stay on their axis.
    for c in charts.iter_mut() {
        let top_bold: Vec<usize> = c
            .body
            .iter()
            .copied()
            .filter(|&t| {
                let tok = &toks[t];
                tok.bold && !c.ticks.contains(&t) && tok.bottom() >= c.plot.y1 - 0.5 * tok.size && is_top_line(c, toks, t)
            })
            .collect();
        c.body.retain(|t| !top_bold.contains(t));
        c.title.extend(top_bold);
    }
}

/// A bold token sitting just above the chart (or just above a title line
/// already found) and overlapping it horizontally.
fn is_title(c: &Chart, t: &Tok, toks: &[Tok]) -> bool {
    if !t.bold || t.size > TITLE_MAX_RATIO * c.tick_size || t.x1 <= c.core.x0 || t.x0 >= c.core.x1 {
        return false;
    }
    let slack = 0.5 * t.size;
    if t.bottom() < c.core.y1 - slack {
        return false;
    }
    let below = c.title.iter().map(|&i| toks[i].top()).filter(|&top| top <= t.bottom() + slack).fold(c.core.y1, f64::max);
    t.bottom() - below <= TITLE_GAP_EM * t.size
}

/// No non-bold chart token sits above `t`.
fn is_top_line(c: &Chart, toks: &[Tok], t: usize) -> bool {
    c.body.iter().all(|&o| toks[o].bold || toks[o].y <= toks[t].y)
}
