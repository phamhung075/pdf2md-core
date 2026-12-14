// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Drawn-rule frame detection: merge collinear vertical rules, then find the
//! frames whose interior rules agree on one row band. See [`super`] for the
//! table model built from a detected frame.

use super::gutter::gutter_columns;
use super::open_edges::{open_edges, restored_edges};
use super::{t, Frame, EDGE_EPS_PT};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::line_words;

/// Two collinear vertical rules closer than this are one separator drawn in
/// pieces.
const RULE_X_MERGE_TOL_PT: f64 = 2.0;
/// Two collinear rules separated by a vertical gap larger than this are *not*
/// one separator: they belong to two stacked tables that share the same column
/// x-positions (two sections of the same statement). The union would otherwise
/// form one tall frame spanning the prose between them. A rule drawn in pieces
/// keeps sub-point gaps at the row joins, far below this floor.
const RULE_Y_MERGE_MAX_GAP_PT: f64 = 3.0;
/// A frame's column rule must overlap at least this fraction of the band to
/// count as one of its separators.
const MIN_RULE_BAND_COVERAGE: f64 = 0.6;
/// A frame needs a left rule, a right rule and at least one interior rule, so
/// at least two columns: a narrow label/value box drawn with only its column
/// rules is still a table.
const MIN_FRAME_RULES: usize = 3;
/// A frame band shorter than this is not a table.
const MIN_FRAME_HEIGHT_PT: f64 = 24.0;
/// An outer rule may extend at most this fraction of the band beyond it before
/// it is page furniture (the page border) rather than the frame edge.
const MAX_OUTER_OVERSHOOT_FRAC: f64 = 0.35;

/// White gap between two collinear rules' y-extents (0 when they touch or
/// overlap).
fn vertical_gap(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    (b0 - a1).max(a0 - b1).max(0.0)
}

/// Merge collinear vertical rules (same x within [`RULE_X_MERGE_TOL_PT`], y
/// extents no more than [`RULE_Y_MERGE_MAX_GAP_PT`] apart) into one separator
/// whose y-extent is their union. Returns `(x, ylo, yhi)` sorted by x.
pub(super) fn merge_verticals(rules: &[(f64, f64, f64)]) -> Vec<(f64, f64, f64)> {
    let mut sorted: Vec<(f64, f64, f64)> = rules
        .iter()
        .filter(|&&(x, y0, y1)| x.is_finite() && y0.is_finite() && y1.is_finite())
        .map(|&(x, y0, y1)| (x, y0.min(y1), y0.max(y1)))
        .collect();
    sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut out: Vec<(f64, f64, f64)> = Vec::new();
    for (x, y0, y1) in sorted {
        // Merge into the nearest existing separator that is collinear in x and
        // overlaps or nearly touches in y. Picking the *nearest* x (not just the
        // last one) keeps two stacked tables' same-x rules separate while still
        // fusing the two sides of a double-stroked rule.
        let mut best: Option<usize> = None;
        let mut best_dx = f64::INFINITY;
        for (i, &(gx, g0, g1)) in out.iter().enumerate() {
            let dx = (x - gx).abs();
            if dx <= RULE_X_MERGE_TOL_PT
                && vertical_gap(g0, g1, y0, y1) <= RULE_Y_MERGE_MAX_GAP_PT
                && dx < best_dx
            {
                best_dx = dx;
                best = Some(i);
            }
        }
        match best {
            Some(i) => {
                let g = &mut out[i];
                // Keep a running mean x so a chain of near-collinear pieces
                // does not drift onto the next separator.
                g.0 = 0.5 * (g.0 + x);
                g.1 = g.1.min(y0);
                g.2 = g.2.max(y1);
            }
            None => out.push((x, y0, y1)),
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}


/// Does any in-band line carry a word whose centre lies strictly between
/// `x0` and `x1`?
pub(super) fn band_has_content(lines: &[Vec<Span>], x0: f64, x1: f64, lo: f64, hi: f64) -> bool {
    if x1 - x0 <= EDGE_EPS_PT {
        return false;
    }
    lines.iter().any(|line| {
        line.first().map(|s| (lo..=hi).contains(&s.y)).unwrap_or(false)
            && line_words(line).iter().any(|w| {
                let c = 0.5 * (w.x0 + w.x1);
                c > x0 + EDGE_EPS_PT && c < x1 - EDGE_EPS_PT
            })
    })
}

/// Collinear rules grouped by x: a producer may draw one column separator in
/// several segments (a full-width section row interrupts it). The group keeps
/// every segment so the frame detector can measure the column's *total*
/// coverage of a band rather than one contiguous run.
struct XGroup {
    x: f64,
    segs: Vec<(f64, f64)>,
}

/// Group `merged` (already x-sorted) into collinear x-groups.
fn group_by_x(merged: &[(f64, f64, f64)]) -> Vec<XGroup> {
    let mut out: Vec<XGroup> = Vec::new();
    for &(x, y0, y1) in merged {
        match out
            .iter_mut()
            .find(|g| (g.x - x).abs() <= RULE_X_MERGE_TOL_PT)
        {
            Some(g) => g.segs.push((y0, y1)),
            None => out.push(XGroup {
                x,
                segs: vec![(y0, y1)],
            }),
        }
    }
    out.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Derive every candidate frame on the page from the drawn vertical rules.
/// `horizontal_rules` (`(y, x0, x1)`) only serve to recognise the empty gutter
/// between two side-by-side boxes (see [`super::gutter`]).
pub(super) fn find_frames(
    lines: &[Vec<Span>],
    rules: &[(f64, f64, f64)],
    horizontal_rules: &[(f64, f64, f64)],
) -> Vec<Frame> {
    let merged = merge_verticals(rules);
    t(|| {
        format!(
            "verticals={} merged={:?}",
            rules.len(),
            merged
                .iter()
                .map(|&(x, lo, hi)| format!("{x:.0}[{lo:.0},{hi:.0}]"))
                .collect::<Vec<_>>()
        )
    });
    let groups = group_by_x(&merged);
    let mut candidates: Vec<Frame> = Vec::new();

    for &(_, sy0, sy1) in &merged {
        let (slo, shi) = (sy0, sy1);
        let height = shi - slo;
        if height < MIN_FRAME_HEIGHT_PT {
            continue;
        }
        // A candidate column can have its rule drawn in segments broken by a
        // full-width row (a section title). Its *total* overlap with the seed
        // band — not one contiguous run — decides membership, so a column that
        // is empty in some rows still counts. The overshoot test uses only the
        // segments that overlap this band, so a stacked table's other section
        // does not annex it.
        let mut members: Vec<(f64, f64, f64)> = Vec::new();
        for g in &groups {
            let overlap: f64 = g
                .segs
                .iter()
                .map(|&(a, b)| (b.min(shi) - a.max(slo)).max(0.0))
                .sum();
            if overlap / height < MIN_RULE_BAND_COVERAGE {
                continue;
            }
            let clip = g
                .segs
                .iter()
                .filter(|&&(a, b)| b > slo && a < shi)
                .fold(None, |acc: Option<(f64, f64)>, &(a, b)| {
                    Some(match acc {
                        Some((lo, hi)) => (lo.min(a), hi.max(b)),
                        None => (a, b),
                    })
                });
            let Some((glo, ghi)) = clip else {
                continue;
            };
            let overshoot = (slo - glo).max(0.0) + (ghi - shi).max(0.0);
            if overshoot / height > MAX_OUTER_OVERSHOOT_FRAC {
                continue;
            }
            members.push((g.x, glo, ghi));
        }
        if members.len() < MIN_FRAME_RULES {
            continue;
        }
        members.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        // The band is what the *interior* rules agree on; the outer rules may
        // span the whole page frame and would otherwise annex rows below the
        // table.
        let interior = &members[1..members.len() - 1];
        let lo = interior
            .iter()
            .map(|r| r.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let hi = interior
            .iter()
            .map(|r| r.2)
            .fold(f64::INFINITY, f64::min);
        if !lo.is_finite() || !hi.is_finite() || hi - lo < MIN_FRAME_HEIGHT_PT {
            continue;
        }
        let (members, lo, hi) = (members, lo, hi);

        // A table's left edge is frequently the page's own left border: it
        // extends far past the row band, so the overshoot filter above drops it,
        // yet without it the wide first (label) column is lost. Adopt the
        // nearest rule to the left that spans the band, but only when the strip
        // between it and the first column rule actually holds table content —
        // so a small centered grid does not annex a distant page border. The
        // right edge is deliberately *not* extended this way: a rule beyond the
        // rightmost column rule is the start of a sidebar or the page border,
        // and the work order keeps anything outside the outer vertical rules out
        // of the table.
        let first_x = members[0].0;
        let left_edge = merged
            .iter()
            .filter(|r| r.0 < first_x - RULE_X_MERGE_TOL_PT)
            .filter(|r| {
                let band_height = hi - lo;
                let overlap = (r.2.min(hi) - r.1.max(lo)).max(0.0);
                band_height > 0.0 && overlap / band_height >= MIN_RULE_BAND_COVERAGE
            })
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
            .copied();
        let adopt_left = left_edge.filter(|r| band_has_content(lines, r.0, first_x, lo, hi));
        let mut boundaries: Vec<f64> = members.iter().map(|r| r.0).collect();
        let mut rule_spans: Vec<(f64, f64)> = members.iter().map(|r| (r.1, r.2)).collect();
        let mut open = false;
        let (left_open, right_open);
        if let Some(r) = adopt_left {
            boundaries.insert(0, r.0);
            rule_spans.insert(0, (r.1, r.2));
            (left_open, right_open) = (false, true);
        } else {
            // No outer rule: a capping header rule may state the outer value
            // columns the interior rules leave open (see [`open_edges`]).
            let (left, right) = open_edges(lines, &boundaries, lo, hi, horizontal_rules);
            open = !left.is_empty() || !right.is_empty();
            (left_open, right_open) = (left.is_empty(), right.is_empty());
            boundaries.splice(0..0, left.iter().copied());
            rule_spans.splice(0..0, left.iter().map(|_| (lo, hi)));
            boundaries.extend(&right);
            rule_spans.extend(right.iter().map(|_| (lo, hi)));
        }
        // A side still open may be closed by an in-band rule crossing every
        // column rule (a boxed header's bottom rule, the body's closing rule).
        let (left, right) = restored_edges(lines, &boundaries, lo, hi, horizontal_rules);
        let restored = (if left_open { left } else { Vec::new() }, if right_open { right } else { Vec::new() });
        let gutters = gutter_columns(lines, &boundaries, lo, hi, horizontal_rules);
        let mut frame = Frame { boundaries, lo, hi, gutters, rule_spans, open, restored };
        frame.widen_to_sides();
        candidates.push(frame);
    }
    t(|| {
        format!(
            "candidates={}",
            candidates
                .iter()
                .map(|c| format!(
                    "{}cols[{:.0},{:.0}]{:?} gutters={:?}",
                    c.ncols(),
                    c.lo,
                    c.hi,
                    c.boundaries.iter().map(|b| b.round()).collect::<Vec<_>>(),
                    c.gutters
                ))
                .collect::<Vec<_>>()
                .join(" ")
        )
    });

    // Deduplicate identical boundaries, then prefer the widest column set and
    // the tallest band; drop candidates whose band overlaps an accepted one.
    candidates.sort_by(|a, b| {
        b.ncols()
            .cmp(&a.ncols())
            .then(
                (b.hi - b.lo)
                    .partial_cmp(&(a.hi - a.lo))
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    let mut chosen: Vec<Frame> = Vec::new();
    for c in candidates {
        // Same rules and an overlapping band is the same frame seen from another
        // seed. Same rules with *disjoint* bands are two stacked tables that
        // share their column x-positions (two statement sections): both are
        // real and must be kept, or one section's table is never re-cut.
        let dup = chosen.iter().any(|f| {
            f.boundaries.len() == c.boundaries.len()
                && f.boundaries
                    .iter()
                    .zip(&c.boundaries)
                    .all(|(a, b)| (a - b).abs() <= RULE_X_MERGE_TOL_PT)
                && c.lo <= f.hi
                && c.hi >= f.lo
        });
        if dup {
            continue;
        }
        let overlaps = chosen.iter().any(|f| {
            // Only frames sharing horizontal space are the same region: two
            // side-by-side frames (left table, right table) have overlapping
            // bands but disjoint x-ranges and must both survive.
            let x_overlap = f.boundaries[0] <= c.boundaries[c.ncols()]
                && c.boundaries[0] <= f.boundaries[f.ncols()];
            let lo = f.lo.max(c.lo);
            let hi = f.hi.min(c.hi);
            x_overlap && hi - lo > 0.5 * (f.hi - f.lo).min(c.hi - c.lo)
        });
        if overlaps {
            continue;
        }
        chosen.push(c);
    }
    chosen
}

#[cfg(test)]
#[path = "detect_restored_tests.rs"]
mod restored_tests;
