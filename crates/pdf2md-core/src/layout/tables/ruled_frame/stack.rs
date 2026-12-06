// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Stacked boxes: two ruled tables drawn one above the other (each with its
//! own vertical rules, separated by a white gap) can share their left column
//! rulers, so the word-gap scan runs one window from the upper table into the
//! lower one. The merged hit is then too tall for the upper frame to cover and
//! the two tables come out as one grid with the lower table's header as a body
//! row.
//!
//! A hit is cut where it leaves a detected frame's band, when every line below
//! that point sits inside a *separate* box: vertical rules that end above the
//! frame's band bottom (disjoint from it) and span the remaining lines. Each
//! part is then re-scanned on its own; when either part yields no table, the
//! hit is kept whole.

use super::detect::merge_verticals;
use super::{line_size, t, Frame, HEADER_GAP_SIZE_MULT};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{find_tables, TableHit};

/// Vertical slack between a rule's end and a band edge or baseline.
const BOX_Y_TOL_PT: f64 = 2.0;
/// The lower box lies beneath the frame: its rules sit within the frame's
/// outer rules, give or take this much.
const BOX_X_TOL_PT: f64 = 2.0;
/// A box below the frame shows at least its left and right rules.
const MIN_BOX_RULES: usize = 2;

/// Baseline of line `i` (`None` for an empty line).
fn baseline(lines: &[Vec<Span>], i: usize) -> Option<f64> {
    lines.get(i).and_then(|l| l.first()).map(|s| s.y)
}

/// Re-scan `lines[from..=to]` on its own, with indexes mapped back to the page.
fn rescan(lines: &[Vec<Span>], from: usize, to: usize) -> Vec<TableHit> {
    find_tables(&lines[from..=to])
        .into_iter()
        .map(|mut h| {
            h.start += from;
            h.end += from;
            h
        })
        .collect()
}

/// Index of the last line of `hit` inside `frame` when the hit starts in (or
/// just above, as a header) the frame and runs on below it into a separate box
/// drawn with its own rules; `None` otherwise.
fn stacked_cut(lines: &[Vec<Span>], hit: &TableHit, frame: &Frame, rules: &[(f64, f64, f64)]) -> Option<usize> {
    let top = baseline(lines, hit.start)?;
    if top < frame.lo - BOX_Y_TOL_PT || top > frame.hi + HEADER_GAP_SIZE_MULT * line_size(&lines[hit.start]) {
        return None;
    }
    let cut = (hit.start..hit.end).rev().find(|&i| baseline(lines, i).is_some_and(|y| y >= frame.lo - BOX_Y_TOL_PT))?;
    let below: Vec<(f64, f64)> = (cut + 1..=hit.end)
        .filter_map(|i| baseline(lines, i).map(|y| (y, line_size(&lines[i]))))
        .collect();
    if below.is_empty() || below.iter().any(|&(y, _)| y >= frame.lo - BOX_Y_TOL_PT) {
        return None;
    }
    // The lower box's rules end below the frame and hold every remaining line
    // (its header may sit just above its top rule, as in the frame itself).
    let box_rules = rules
        .iter()
        .filter(|&&(x, lo, hi)| {
            hi < frame.lo - BOX_Y_TOL_PT
                && x >= frame.boundaries[0] - BOX_X_TOL_PT
                && x <= frame.boundaries[frame.ncols()] + BOX_X_TOL_PT
                && below
                    .iter()
                    .all(|&(y, size)| y >= lo - BOX_Y_TOL_PT && y <= hi + HEADER_GAP_SIZE_MULT * size)
        })
        .count();
    (box_rules >= MIN_BOX_RULES).then_some(cut)
}

/// Cut every hit that runs from a frame into a separately ruled box below it
/// (see the module docs); other hits pass through unchanged.
pub(super) fn split_stacked_hits(
    lines: &[Vec<Span>],
    hits: Vec<TableHit>,
    frames: &[Frame],
    rules: &[(f64, f64, f64)],
) -> Vec<TableHit> {
    let merged = merge_verticals(rules);
    let mut out = Vec::with_capacity(hits.len());
    for hit in hits {
        let Some(cut) = frames.iter().find_map(|f| stacked_cut(lines, &hit, f, &merged)) else {
            out.push(hit);
            continue;
        };
        let (upper, lower) = (rescan(lines, hit.start, cut), rescan(lines, cut + 1, hit.end));
        if upper.is_empty() || lower.is_empty() {
            out.push(hit);
            continue;
        }
        t(|| format!("stack: hit {}..{} cut after line {cut}", hit.start, hit.end));
        out.extend(upper);
        out.extend(lower);
    }
    out.sort_by_key(|h| h.start);
    out
}
