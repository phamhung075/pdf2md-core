// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Offset overprint: the same text drawn twice on one baseline, the copies
//! overlapping but too far apart for the faux-bold overstrike dedupe of
//! [`build_lines`] (a ghost copy starting an em to the left with wider
//! tracking, both ending at the same margin). Line building sorts glyphs by x
//! and would interleave the copies character by character, so the earlier
//! (lower) copy is dropped before any line building.
//!
//! A copy is a stream-contiguous run of spans on one baseline that reads left
//! to right; the next copy starts a new run because the pen steps back. Two
//! runs are copies when they read the same (ignoring spaces), share the
//! baseline and overlap along it by most of their width; their sizes may
//! differ (the copy drawn first lies beneath the other either way).

use super::*;
use std::collections::HashMap;

/// Largest baseline difference between two copies, in em.
const MAX_BASELINE_SHIFT_EM: f64 = 0.2;
/// Largest relative font-size change within one run.
const MAX_SIZE_DIFF: f64 = 0.1;
/// Overlap along the baseline, as a fraction of the narrower copy's width.
const MIN_OVERLAP_FRAC: f64 = 0.5;
/// A span starting more than this (em) before the previous span's end (the
/// pen stepping back over drawn text) starts a new run.
const BACKSTEP_EM: f64 = 0.5;
/// A forward gap wider than this (em) starts a new run (the next column).
const FORWARD_GAP_EM: f64 = 2.0;

/// A stream-contiguous run: span index range, text key and extent.
struct Run {
    start: usize,
    end: usize,
    key: String,
    x0: f64,
    x1: f64,
    y: f64,
    size: f64,
}

fn span_end(s: &Span) -> f64 {
    s.x + s.advance.max(s.word_advance)
}

fn runs_of(spans: &[Span]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (i, s) in spans.iter().enumerate() {
        let size = s.size.max(f64::EPSILON);
        let continues = i > 0 && runs.last().is_some_and(|r| {
            let prev = &spans[i - 1];
            !s.is_vertical
                && !prev.is_vertical
                && (s.y - prev.y).abs() <= MAX_BASELINE_SHIFT_EM * size
                && (s.size - r.size).abs() <= MAX_SIZE_DIFF * r.size
                && s.x >= span_end(prev) - BACKSTEP_EM * size
                && s.x <= span_end(prev) + FORWARD_GAP_EM * size
        });
        if !continues {
            runs.push(Run { start: i, end: i, key: String::new(), x0: s.x, x1: span_end(s), y: s.y, size: s.size });
        }
        let r = runs.last_mut().expect("a run was just ensured");
        r.end = i + 1;
        r.key.extend(s.text.chars().filter(|c| !c.is_whitespace()));
        r.x0 = r.x0.min(s.x);
        r.x1 = r.x1.max(span_end(s));
    }
    runs
}

/// True when `b` is an offset copy of `a` (not a faux-bold overstrike, which
/// [`build_lines`] collapses and marks bold).
fn is_offset_copy(a: &Run, b: &Run) -> bool {
    let size = a.size.max(b.size);
    let overlap = a.x1.min(b.x1) - a.x0.max(b.x0);
    let narrower = (a.x1 - a.x0).min(b.x1 - b.x0).max(f64::EPSILON);
    let max_shift = (OVERSTRIKE_MAX_SHIFT_EM * size).max(OVERSTRIKE_MIN_SHIFT_PT);
    let overstrike = (a.x0 - b.x0).abs() <= max_shift && (a.x1 - b.x1).abs() <= max_shift;
    (a.y - b.y).abs() <= MAX_BASELINE_SHIFT_EM * size
        && overlap >= MIN_OVERLAP_FRAC * narrower
        && !overstrike
}

/// Drop every run that a later run on the same baseline repeats at an offset.
pub(super) fn drop_offset_overprints(spans: &mut Vec<Span>) {
    let runs = runs_of(spans);
    let mut by_key: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut dropped = vec![false; spans.len()];
    for (j, r) in runs.iter().enumerate() {
        // Rotated text is measured along x by its unrotated advance, so
        // neighbouring rotated labels would look like copies: never matched.
        if spans[r.start].is_vertical {
            continue;
        }
        let earlier = by_key.entry(r.key.as_str()).or_default();
        for &i in earlier.iter() {
            let a = &runs[i];
            if !dropped[a.start] && is_offset_copy(a, r) {
                dropped[a.start..a.end].iter_mut().for_each(|d| *d = true);
            }
        }
        earlier.push(j);
    }
    if dropped.contains(&true) {
        let mut k = 0usize;
        spans.retain(|_| {
            k += 1;
            !dropped[k - 1]
        });
    }
}
