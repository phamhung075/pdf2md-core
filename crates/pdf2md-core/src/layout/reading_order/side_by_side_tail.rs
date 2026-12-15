// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The end of a side-by-side band: a heading printed under one side only,
//! clear of the band, heads the block below it (a "Definitions" box drawn
//! across the page under two prose columns), so it is no line of that side.
//! Kept in the band it would be read between the two sides, cutting the
//! paragraph that runs on from the left column into the right one. The
//! start of a band mirrors this: an opening line on one side that sits a
//! block gap above the next line on its side (a running head over one
//! column, a figure's stray tick label) begins no column, so it and the
//! lines above it are no lines of either side. A chart drawn across the
//! gutter that closes the band is no line of either side either.

use super::*;

/// A blank gap of more than this many ems (of the line above it, and of the
/// body) between two baselines separates two blocks: a paragraph's leading is
/// well under it.
const BLOCK_GAP_EM: f64 = 2.0;

/// Start of the lines at the end of the run `start..end` that head the block
/// below the band rather than end one of its sides (`end` when there are
/// none): fewer than `MIN_SIDE_LINES` lines, all on one side of the gutter
/// at `gx`, below a block gap, and nearer the line under the run than the
/// band above them.
pub(super) fn heading_tail_start(lines: &[Vec<Span>], start: usize, end: usize, gx: f64, frame: &Frame) -> usize {
    let y = |l: &[Span]| l.first().map(|s| s.y);
    let gap = |a: &[Span], b: &[Span]| y(a).zip(y(b)).map(|(a, b)| a - b);
    let em = |l: &[Span]| first_ink(l).map_or(frame.body, |f| f.2).max(frame.body);
    let block_gap = |k: usize| gap(&lines[k - 1], &lines[k]).is_some_and(|d| d > BLOCK_GAP_EM * em(&lines[k - 1]));
    let Some(g) = (start + 1..end).rev().find(|&k| block_gap(k)) else {
        return end;
    };
    let tail = &lines[g..end];
    let side = |l: &[Span]| line_inks(l).iter().map(|e| e.0 < gx).collect::<Vec<_>>();
    let one_sided = tail.iter().all(|l| !crosses(l, gx))
        && tail.iter().flat_map(|l| side(l)).collect::<std::collections::HashSet<_>>().len() == 1;
    // A chart's placeholder is no heading: it closes its side's panel.
    if tail.len() >= MIN_SIDE_LINES || !one_sided || tail.iter().any(|l| frame.chart_of(l).is_some()) {
        return end;
    }
    let (Some(above), Some(below)) = (gap(&lines[g - 1], &lines[g]), lines.get(end).and_then(|n| gap(&lines[end - 1], n)))
    else {
        return end;
    };
    if frame.in_margin(&lines[end]) || below >= above {
        return end;
    }
    g
}

/// Opening or closing (`from_top`) run of one-sided lines on one side of
/// `gx` within `start..end`, and that side: the lines from the edge of the
/// run inwards up to the first two-sided line or line on the other side.
fn edge_run(lines: &[Vec<Span>], start: usize, end: usize, gx: f64, from_top: bool) -> Option<(Vec<usize>, bool)> {
    let side = |k: usize| line_inks(&lines[k]).first().map(|e| e.0 < gx).filter(|_| !crosses(&lines[k], gx));
    let order: Vec<usize> = if from_top { (start..end).collect() } else { (start..end).rev().collect() };
    let left = side(*order.first()?)?;
    Some((order.into_iter().take_while(|&k| side(k) == Some(left)).collect(), left))
}

/// Whether line `k` sits more than a block gap above the next line on its
/// side of `gx` (or there is none).
fn detached(lines: &[Vec<Span>], k: usize, end: usize, left: bool, gx: f64, frame: &Frame) -> bool {
    let y = |l: &[Span]| l.first().map_or(0.0, |s| s.y);
    let em = first_ink(&lines[k]).map_or(frame.body, |f| f.2).max(frame.body);
    (k + 1..end)
        .find(|&m| line_inks(&lines[m]).iter().any(|e| (e.0 < gx) == left))
        .is_none_or(|m| y(&lines[k]) - y(&lines[m]) > BLOCK_GAP_EM * em)
}

/// Start of the band's own lines within the accepted run `start..end` split
/// at `gx`: past the lowest opening one-sided line that sits a block gap
/// above the next line on its side, or has none, with fewer than
/// `MIN_SIDE_LINES` lines up to it (a paragraph set off above the rest of its
/// column is column text): it begins no column (`start` when there is no such
/// line). The lines up to it are read before the band, in page order.
pub(super) fn body_start(lines: &[Vec<Span>], start: usize, end: usize, gx: f64, frame: &Frame) -> usize {
    let Some((run, left)) = edge_run(lines, start, end, gx, true) else {
        return start;
    };
    run.into_iter()
        .take_while(|&k| k - start < MIN_SIDE_LINES - 1 && frame.chart_of(&lines[k]).is_none())
        .filter(|&k| detached(lines, k, end, left, gx, frame))
        .last()
        .map_or(start, |k| k + 1)
}

/// End of the band's own lines within `start..end`: at the highest of the
/// placeholders closing the run whose chart is drawn across the gutter at
/// `gx` (under both sides), `end` when there is none. A placeholder stands at
/// its chart's left edge, so its own ink keeps the gutter open under a chart
/// that spans it; read inside one side, the chart would come between the two.
pub(super) fn body_end(lines: &[Vec<Span>], start: usize, end: usize, gx: f64, frame: &Frame) -> usize {
    let across = |k: usize| frame.chart_of(&lines[k]).is_some_and(|c| c.x0 < gx && c.x1 > gx);
    (start + 1..end).rev().take_while(|&k| across(k)).last().unwrap_or(end)
}

/// Lines from `end` on that carry on the unfinished last paragraph of the one
/// prose side of a band (the other side being a figure): `(prose side is
/// left, line count)`. The first starts at or left of the prose side's left
/// edge, at its size, within a paragraph's leading below its last line; the
/// rest each continue the line above.
pub(super) fn run_on(lines: &[Vec<Span>], end: usize, left: &[Vec<Span>], right: &[Vec<Span>], frame: &Frame) -> Option<(bool, usize)> {
    let prose_left = is_prose(left);
    if prose_left == is_prose(right) {
        return None;
    }
    let side = if prose_left { left } else { right };
    let last = side.last()?;
    let text: String = last.iter().map(|s| s.text.as_str()).collect();
    if text.trim_end().ends_with(SENTENCE_ENDS) {
        return None;
    }
    let side_x = side.iter().filter_map(|l| first_ink(l)).map(|f| f.0).fold(f64::INFINITY, f64::min);
    let first = lines.get(end).filter(|l| !frame.in_margin(l))?;
    let (_, x, em) = next_line(last, first)?;
    if x > side_x + CONTINUATION_X_EM * em {
        return None;
    }
    let mut n = 1;
    while lines.get(end + n).is_some_and(|l| !frame.in_margin(l) && continues(&lines[end + n - 1], l)) {
        n += 1;
    }
    Some((prose_left, n))
}
