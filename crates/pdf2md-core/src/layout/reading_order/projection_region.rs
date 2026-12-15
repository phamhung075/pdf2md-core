// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two-column region recovery by vertical projection (narrow gutters).

use super::*;

/// Fewest rows a projection run must span to be read as a column block; a
/// shorter run is usually an accidental short alignment inside running prose.
pub(super) const PROJECTION_MIN_RUN_ROWS: usize = 6;

/// Largest baseline gap, in em of the larger of the two rows' type, that a
/// projection run may bridge between consecutive rows. Column rows, paragraph
/// breaks and a heading above its column sit well inside it; a page title
/// separated from the body by an empty stretch of page is outside it, so the
/// title is not read as the top of whichever column shares its edge.
const PROJECTION_MAX_ROW_GAP_EM: f64 = 5.0;

/// A span straddles `gx` when it covers that x position — content on both
/// sides of `gx` with no gutter there.
pub(super) fn straddles(line: &[Span], gx: f64) -> bool {
    line.iter().any(|s| s.x + 0.5 < gx && s.x + s.advance - 0.5 > gx)
}

/// Whether the vertical white between `prev` and `next` (consecutive rows)
/// separates two blocks rather than two lines of one region.
fn vertical_break(prev: &[Span], next: &[Span]) -> bool {
    let (Some(a), Some(b)) = (prev.first(), next.first()) else {
        return false;
    };
    let size = prev.iter().chain(next.iter()).map(|s| s.size).fold(0.0f64, f64::max).max(0.1);
    (a.y - b.y).abs() > PROJECTION_MAX_ROW_GAP_EM * size
}

/// Candidate gutters: the midpoint of every inter-span gap at least 0.5em
/// wide (white narrower than a word space cannot separate columns), plus each
/// line's own left and right content edge — a column whose rows never merged
/// across the gutter shows it only as those facing edges.
fn candidate_gutters(lines: &[Vec<Span>]) -> Vec<f64> {
    let mut cands: Vec<f64> = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let size = line.iter().map(|s| s.size).fold(0.0f64, f64::max).max(0.1);
        for w in line.windows(2) {
            let a_end = w[0].x + w[0].advance;
            let gap = w[1].x - a_end;
            if gap >= 0.5 * size {
                cands.push((a_end + w[1].x) / 2.0);
            }
        }
        cands.push(line.iter().map(|s| s.x).fold(f64::INFINITY, f64::min));
        cands.push(line.iter().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max));
    }
    cands.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cands.dedup_by(|a, b| (*a - *b).abs() < 3.0);
    cands
}

/// Split `rows` (a straddle-free run at candidate `gx`) into two columns when
/// it reads as a genuine two-column block, else `None`.
pub(super) fn split_run(rows: &[Vec<Span>], gx: f64) -> Option<(Vec<Vec<Span>>, Vec<Vec<Span>>)> {
    // Snap the gutter to the centre of the white actually available across the
    // run (the candidate came from a single row, and column edges are ragged).
    let (mut left_end, mut right_start) = (f64::NEG_INFINITY, f64::INFINITY);
    for line in rows {
        for s in line {
            if s.x >= gx {
                right_start = right_start.min(s.x);
            } else {
                left_end = left_end.max(s.x + s.advance);
            }
        }
    }
    if !(left_end < right_start) {
        return None;
    }
    let snap = 0.5 * (left_end + right_start);
    if rows.iter().any(|l| straddles(l, snap)) {
        return None;
    }
    let on_left = |s: &Span| s.x + s.advance <= snap + 0.5;
    if !may_hold_columns(rows, rows, on_left) {
        return None;
    }
    let mut left: Vec<Vec<Span>> = Vec::new();
    let mut right: Vec<Vec<Span>> = Vec::new();
    for line in rows {
        let (l, r): (Vec<Span>, Vec<Span>) = line.iter().cloned().partition(on_left);
        if !l.is_empty() {
            left.push(l);
        }
        if !r.is_empty() {
            right.push(r);
        }
    }
    columns_pass(rows, &left, &right, left_end, right_start).then_some((left, right))
}

/// Whether [`columns_pass`] could take a block cut from `rows` at all, read off
/// the rows in place: it needs three rows on each side, a side that wraps, and
/// a side clean in every row (of `core`, the rows the block surely holds). On
/// a dense grid nearly every cut fails here, before its sides are copied out.
pub(super) fn may_hold_columns(rows: &[Vec<Span>], core: &[Vec<Span>], on_left: impl Fn(&Span) -> bool) -> bool {
    let on_right = |s: &Span| !on_left(s);
    let has_rows = |side: &dyn Fn(&Span) -> bool| rows.iter().filter(|r| r.iter().any(side)).take(3).count() == 3;
    has_rows(&on_left)
        && has_rows(&on_right)
        && (sides_are_clean(core, &on_left) || sides_are_clean(core, on_right))
        && (side_wraps(rows, &on_left) || side_wraps(rows, on_right))
}

/// The column gates of a run split into `left` and `right` halves, whose
/// facing edges are `left_end` and `right_start`; `rows` is the whole run.
pub(super) fn columns_pass(
    rows: &[Vec<Span>],
    left: &[Vec<Span>],
    right: &[Vec<Span>],
    left_end: f64,
    right_start: f64,
) -> bool {
    if left.len() < 3 || right.len() < 3 {
        return false;
    }
    // The running-gutter pass can also miss a *narrow* gutter between
    // two clean text columns: when the left column is justified flush
    // against the facing column (a body paragraph whose last word ends
    // exactly at the side column's left edge) no row ever shows the
    // standalone `1.2em` gap the pass needs, so both regions fall back
    // to one interleaved stream and the side column's text is woven into
    // the body prose line-by-line. The projection has already proved a
    // straddle-free corridor over several rows with text on both sides;
    // accept it when both halves are clean single columns that read as
    // text and the corridor left real white.
    //
    // "Multi-word" is measured per whitespace-separated word, not per
    // span: a bilingual block (French and English side by side) is
    // routinely drawn as one `Tj` run per line, so `avg_words_per_row`
    // reports 1.0 for a column that plainly carries a sentence. The
    // wrapped-continuation check is likewise required on *either* side
    // rather than both: the French column continues across lines
    // ("... (si" / "votre tarif ...") while each English list item
    // starts capitalized, and the corridor plus the clean halves are
    // what establish the split.
    //
    // Both halves must also be *columns* rather than fragments: each
    // side's rows have to share a starting edge (a few points of
    // raggedness at most). Cutting one full-width paragraph at a
    // recurring gap yields halves whose start x jumps with the
    // sentence — the `enedis_hp_hc` false positives spread 100-360pt,
    // against the bilingual e-ticket's 22pt.
    //
    // The corridor and the start spread are measured against the region's
    // *body* size, not its largest type: a section heading inside one column
    // (the second line of a two-line 20pt heading above 10pt justified
    // columns) otherwise doubles the bar and a genuine 0.9em gutter between
    // body columns is read as a word space, weaving the two columns line by
    // line.
    let two_clean_text_columns = {
        let gap = right_start - left_end;
        let size = body_size_for(rows);
        rows_are_clean(left)
            && rows_are_clean(right)
            && gap >= 0.6 * size
            && words_per_row(left) >= 2.5
            && words_per_row(right) >= 2.5
            && column_start_spread(left) <= 4.0 * size
            && column_start_spread(right) <= 4.0 * size
            && (wrapped_prose(left) || wrapped_prose(right))
    };
    // A span-count prose gate still admits the shape this fallback was written
    // for (a column of one-word spans); when it fails, the word-based
    // two-clean-columns gate is the second chance.
    if !two_clean_text_columns && (avg_words_per_row(left) < 2.5 || avg_words_per_row(right) < 2.5) {
        return false;
    }
    two_clean_text_columns || projection_prose_beside_grid(left, right)
}

/// Recover a two-column block whose inter-column gutter is *narrower* than the
/// `1.2em` a standalone row split needs and which therefore never seeds the
/// running-gutter pass: a prose column facing a multi-column grid with only a
/// few points of white between them (common in tightly-typeset two-column
/// academic pages). Works from the vertical projection instead: find an x where
/// a contiguous run of rows has no span straddling it, then split the whole run
/// there. Returns `(start_index, end_index, left_rows, right_rows)`.
pub(super) fn projection_columns_region(lines: &[Vec<Span>], trim: EdgeTrim) -> Option<RunSplit> {
    if lines.len() < PROJECTION_MIN_RUN_ROWS {
        return None;
    }
    let mut best: Option<RunSplit> = None;
    for gx in candidate_gutters(lines) {
        let mut i = 0;
        while i < lines.len() {
            if lines[i].is_empty() || straddles(&lines[i], gx) {
                i += 1;
                continue;
            }
            let start = i;
            while i < lines.len()
                && !lines[i].is_empty()
                && !straddles(&lines[i], gx)
                && (i == start || !vertical_break(&lines[i - 1], &lines[i]))
            {
                i += 1;
            }
            let end = i - 1;
            if end - start + 1 < PROJECTION_MIN_RUN_ROWS {
                continue;
            }
            let Some(found) = split_trimmed_run(lines, start, end, gx, trim) else {
                continue;
            };
            // Longest run wins; a tie keeps the earlier (leftmost) gutter, the
            // page gutter rather than an internal grid one.
            let score = found.1 - found.0 + 1;
            if best.as_ref().map_or(true, |b| score > b.1 - b.0 + 1) {
                best = Some(found);
            }
        }
    }
    best
}
