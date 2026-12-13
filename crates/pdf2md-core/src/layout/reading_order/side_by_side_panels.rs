// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Figure panels side by side: a report sets its figures in boxes, two to a
//! row, each a title over its chart (and the chart's notes). Once the charts
//! have left the lines for one placeholder line each (`split_charts`), a row
//! of panels is little more than the titles, and mirrored panel layouts set
//! both titles on shared baselines: on that evidence alone the band reads as
//! a wide table's header (`baselines_independent`), the band is not split,
//! and the page's reading order pairs the two titles line by line and reads
//! both titles before either chart, gluing one title's wrap onto the other.
//! A chart drawn wholly on one side of the gutter is independent evidence:
//! two such panels side by side (or one beside a prose column) are separate
//! regions however their titles' baselines fall. A grid of panels is read
//! row by row.

use super::*;

/// A panel holds at most this many text lines per chart drawn on its side
/// (a two-line title and the chart's note lines the chart did not claim);
/// a side with more is a text column that also holds a chart.
const PANEL_TEXT_LINES_PER_CHART: usize = 4;

/// The chart a placeholder line stands for, when the chart is drawn wholly
/// on its side (`left` or right) of the gutter at `gx`.
fn own_chart<'a>(line: &[Span], gx: f64, left: bool, frame: &'a Frame) -> Option<&'a ChartBlock> {
    frame.chart_of(line).filter(|c| if left { c.x1 <= gx } else { c.x0 >= gx })
}

/// Whether one side of a band reads as figure panels: at least one chart of
/// its own, and few text lines per chart.
fn panel_side(side: &[Vec<Span>], gx: f64, left: bool, frame: &Frame) -> bool {
    let charts = side.iter().filter(|l| own_chart(l, gx, left, frame).is_some()).count();
    let text = side.iter().filter(|l| frame.chart_of(l).is_none()).count();
    charts > 0 && text <= PANEL_TEXT_LINES_PER_CHART * charts
}

/// Whether the halves of a band split at `gx` are figure panels side by side,
/// or a panel beside a prose column. Charts whose regions overlap (a chart
/// grown across the gutter over its neighbour) leave the owner of their text
/// unknown: no panels.
pub(super) fn figure_panels(left: &[Vec<Span>], right: &[Vec<Span>], gx: f64, frame: &Frame) -> bool {
    let charts: Vec<&ChartBlock> = left.iter().chain(right).filter_map(|l| frame.chart_of(l)).collect();
    let overlap = |a: &ChartBlock, b: &ChartBlock| a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
    if charts.iter().enumerate().any(|(k, a)| charts[k + 1..].iter().any(|b| overlap(a, b))) {
        return false;
    }
    let (l, r) = (panel_side(left, gx, true, frame), panel_side(right, gx, false, frame));
    let sides = (l && r) || (l && is_prose(right)) || (r && is_prose(left));
    sides && !is_value_side(left) && !is_value_side(right)
}

/// The gutter of a band among the `free` intervals its lines leave: the
/// widest one also clear of the charts placed in `lines` (a chart's region
/// reaches past its text, its axis labels at its edge), else the widest.
pub(super) fn gutter(free: &[(f64, f64)], lines: &[Vec<Span>], frame: &Frame) -> Option<(f64, f64)> {
    let widest = |f: &[(f64, f64)]| {
        f.iter().copied().max_by(|a, b| (a.1 - a.0).partial_cmp(&(b.1 - b.0)).unwrap_or(std::cmp::Ordering::Equal))
    };
    let mut clear = free.to_vec();
    for c in lines.iter().filter_map(|l| frame.chart_of(l)) {
        clear = subtract(&clear, c.x0, c.x1);
    }
    widest(&frame.gutters(&clear)).or_else(|| widest(free))
}

/// Number of lines from `i` on that continue the paragraph of the line above
/// them (same left edge, size, leading and weight): they end that paragraph
/// and open no panel, even when a word gap of theirs lies over the gutter.
pub(super) fn paragraph_lead(lines: &[Vec<Span>], i: usize, end: usize) -> usize {
    let bold = |l: &[Span]| l.iter().find(|s| !s.text.trim().is_empty()).is_some_and(|s| s.is_bold);
    let mut k = 0;
    while i + k > 0 && i + k < end {
        let (prev, line) = (&lines[i + k - 1], &lines[i + k]);
        if !continues(prev, line) || bold(prev) != bold(line) {
            break;
        }
        k += 1;
    }
    k
}

/// The halves of an accepted band, cut into rows of panels read one after
/// the other (a grid is read row by row), when the band was accepted as
/// panels or both its sides are panels; otherwise the halves as they are.
pub(super) fn rows(mut left: Vec<Vec<Span>>, mut right: Vec<Vec<Span>>, gx: f64, panels: bool, frame: &Frame) -> Vec<Halves> {
    if !panels && !(panel_side(&left, gx, true, frame) && panel_side(&right, gx, false, frame)) {
        return vec![(left, right)];
    }
    let mut out = Vec::new();
    while let (Some(l), Some(r)) = (next_row(&left, gx, true, frame), next_row(&right, gx, false, frame)) {
        let (rest_left, rest_right) = (left.split_off(l), right.split_off(r));
        out.push((left, right));
        (left, right) = (rest_left, rest_right);
    }
    out.push((left, right));
    out
}

/// Index of the first line of the second row of panels on one side: the
/// side's first two charts of its own, and between them the largest
/// vertical gap among the first chart's bottom, the lines between (its
/// notes, then the next title) and the second chart's top. `None` without
/// two charts, or when the second row does not start below the first chart
/// (charts stacked side by side within one column).
fn next_row(side: &[Vec<Span>], gx: f64, left: bool, frame: &Frame) -> Option<usize> {
    let mut own = side.iter().enumerate().filter_map(|(k, l)| own_chart(l, gx, left, frame).map(|c| (k, c)));
    let ((j, first), (k, second)) = (own.next()?, own.next()?);
    let (mut start, mut top, mut gap) = (k, second.y1, f64::NEG_INFINITY);
    let mut above = first.y0;
    for m in j + 1..=k {
        let y = if m == k { second.y1 } else { side[m].first().map_or(above, |s| s.y) };
        if above - y > gap {
            (start, top, gap) = (m, y, above - y);
        }
        above = y;
    }
    (top < first.y0).then_some(start)
}
