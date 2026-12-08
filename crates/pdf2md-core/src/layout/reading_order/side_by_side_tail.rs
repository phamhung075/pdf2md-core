// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The end of a side-by-side band: a heading printed under one side only,
//! clear of the band, heads the block below it (a "Definitions" box drawn
//! across the page under two prose columns), so it is no line of that side.
//! Kept in the band it would be read between the two sides, cutting the
//! paragraph that runs on from the left column into the right one.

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
    if tail.len() >= MIN_SIDE_LINES || !one_sided {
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
