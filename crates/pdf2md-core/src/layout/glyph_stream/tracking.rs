// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Word spaces drawn as character spacing (`Tc`).
//!
//! Some producers set the gap between two words with `Tc` on a two-glyph run
//! instead of a space glyph: the Fed Financial Stability Report draws the axis
//! labels `July Oct. Jan.` as `0.705 Tc (yO) Tj`, `0.669 Tc (.J) Tj`, and places
//! each next run by `Td` from the glyph ends, ignoring the run's trailing `Tc`.
//! The word-gap test subtracts a run's whole tracked advance, so that interior
//! gap never showed and the labels read `JulyO ct.J an.`.
//!
//! The same wide `Tc` is also ordinary letter spacing: a tracked heading
//! (`10 Tc (SPACED) Tj`) is one word, and pdfium reads it as one. So a wide
//! `Tc` counts as a word space only on the producer's own evidence: a two-glyph
//! run is cut into its glyphs ([`word_spaced_pair_split`]), and after the walk
//! the pair is resolved only when the next run in the stream starts at the
//! pair's glyph end, ignoring its trailing `Tc` (letter spacing is followed at
//! the full tracked advance). Such a pair whose tracking also stands out from
//! the median tracking of its line by a word gap gets only the line's tracking
//! as its advance ([`resolve_word_spaced_tracking`]), so the renderer sees the
//! space. A line that is tracked throughout keeps every glyph joined. A run of
//! three or more glyphs is never cut: its own equal gaps are its letter spacing.

use super::*;
use crate::layout::reading_order::WORD_GAP_EM;

/// Codes in a run whose `Tc` may be a word space: two glyphs, one interior gap.
const WORD_SPACED_RUN_CODES: usize = 2;
/// Advance assumed for a glyph without width metrics, in 1/1000 em (the same
/// half-em `push_span` assumes for a whole run).
pub(super) const NO_METRICS_ADVANCE: f64 = 500.0;
/// Baseline distance, in ems of the glyph, within which another span counts as
/// the same visual line (the tolerance `build_lines` merges runs by).
const SAME_LINE_EM: f64 = 0.5;

/// Byte offset at which a two-glyph run must be cut into single glyphs: its
/// `Tc` alone is a word-sized gap. `font_em` is the font size in text space
/// units (`Tf` size times the font's em scale), `hz` the `Tz` factor.
pub(super) fn word_spaced_pair_split(
    codec: &Codec,
    bytes: &[u8],
    tc: f64,
    hz: f64,
    font_em: f64,
) -> Option<usize> {
    if font_em <= 0.0 || tc * hz <= WORD_GAP_EM * font_em {
        return None;
    }
    let lens = codec.code_lengths(bytes);
    (lens.len() == WORD_SPACED_RUN_CODES).then(|| lens[0])
}

/// Per-glyph `Tc`, in ems of the glyph, at or above which a run's glyphs stand
/// a column pitch apart on that alone. Display letter spacing stays near half
/// an em (`10 Tc` at 20 pt), and a value or word a producer tracks inside one
/// table cell keeps up to about two and a half ems of blank beside each glyph.
/// The Bank of Japan Tankan sets `Tc` to its table's column pitch (4.4-4.7 em)
/// and draws single-digit values of adjacent cells as one string
/// (`(7981) Tj`); three ems sits between the two.
const CELL_PITCH_TRACKING_EM: f64 = 3.0;
/// Per-glyph `Tc`, in ems, at or above which a run is a column pitch when its
/// `TJ` array also takes that tracking back (see [`takes_tracking_back`]). The
/// BoJ Financial System Report draws chart axis labels at a 1.4-1.6 em pitch,
/// `1.5887 Tc [(0123456789) 276.5 (1) 1591.8 (0) ...] TJ`: single-digit labels
/// in one string, multi-digit ones with the tracking kerned out. Below an em
/// the tracking is letter spacing, and a kern of its size ordinary kerning.
const KERNED_CELL_PITCH_TRACKING_EM: f64 = 1.0;
/// Share of the run's `Tc` a single `TJ` number must move back for the array
/// to take its tracking back (the producers above cancel all of it).
const KERN_BACK_TC_FRAC: f64 = 0.8;

/// Whether a `TJ` array moves the pen back by (nearly) a whole `Tc` at some
/// point: the producer cancels its tracking inside a value, so the tracking
/// is the spacing between values, not letter spacing. `tfs` is the `Tf` size.
pub(super) fn takes_tracking_back(arr: &[Object], tc: f64, tfs: f64) -> bool {
    tc > 0.0
        && arr.iter().any(|o| {
            let n = match o {
                Object::Integer(v) => *v as f64,
                Object::Real(v) => *v as f64,
                _ => return false,
            };
            n / 1000.0 * tfs >= KERN_BACK_TC_FRAC * tc
        })
}

/// Byte lengths of the codes of a run whose `Tc` is a column pitch (see
/// [`CELL_PITCH_TRACKING_EM`], or [`KERNED_CELL_PITCH_TRACKING_EM`] when the
/// run's `TJ` array is `kerned_back`): each code is its own value and must
/// become its own span. `None` for ordinary tracking, and for a lone code
/// outside a kerned-back array (nothing shows its trailing `Tc` is a pitch).
pub(super) fn cell_pitch_codes(
    codec: &Codec,
    bytes: &[u8],
    (tc, hz, font_em): (f64, f64, f64),
    kerned_back: bool,
) -> Option<Vec<usize>> {
    let pitch_em = if kerned_back { KERNED_CELL_PITCH_TRACKING_EM } else { CELL_PITCH_TRACKING_EM };
    if font_em <= 0.0 || tc * hz < pitch_em * font_em {
        return None;
    }
    let lens = codec.code_lengths(bytes);
    (lens.len() > 1 || kerned_back).then_some(lens)
}

/// Per-glyph tracking of a horizontal span without spaces (`Tc` per glyph, in
/// device points) and its glyph count; `None` for spans `Tw` also widens.
fn glyph_tracking(s: &Span) -> Option<(f64, usize)> {
    let n = s.text.chars().count();
    if s.is_vertical || n == 0 || s.text.contains(' ') {
        return None;
    }
    Some(((s.word_advance - s.advance) / n as f64, n))
}

/// Median of `(value, weight)` pairs, each value counted `weight` times.
fn weighted_median(mut v: Vec<(f64, usize)>) -> Option<f64> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: usize = v.iter().map(|p| p.1).sum();
    let mut seen = 0usize;
    for (value, weight) in v {
        seen += weight;
        if 2 * seen >= total {
            return Some(value);
        }
    }
    None
}

/// Tolerance, in ems of the glyph, for "starts where the previous glyph's
/// tracked advance ends" (the second half of a split pair).
const PAIR_JOIN_TOL_EM: f64 = 0.05;
/// Fraction of a glyph's own tracking within which the next run must start
/// past the glyph's outline end to show the producer ignored the trailing `Tc`.
const TRAILING_TC_IGNORED_FRAC: f64 = 0.5;

/// `Tc` per glyph (device points) of a single-glyph span whose tracking alone
/// is word-sized.
fn wide_single_glyph_tracking(s: &Span) -> Option<f64> {
    let (t, n) = glyph_tracking(s)?;
    (n == 1 && t > WORD_GAP_EM * s.size).then_some(t)
}

/// Whether `b` sits on `a`'s baseline (within [`SAME_LINE_EM`] of `a`'s size).
fn same_line(a: &Span, b: &Span) -> bool {
    !b.is_vertical && (a.y - b.y).abs() <= SAME_LINE_EM * a.size
}

/// Index pairs `(a, a + 1)` of a two-glyph run cut by [`word_spaced_pair_split`]
/// whose `Tc` the producer used as a word space. The proof is the producer's
/// own placement: the run drawn next in the stream starts at the pair's glyph
/// end, ignoring the trailing `Tc`. Letter spacing (a tracked heading, a word or
/// a number among untracked runs) is followed at the full tracked advance, so
/// it never qualifies however its tracking compares with the line's.
fn word_spaced_pairs(spans: &[Span]) -> Vec<usize> {
    let mut pairs = Vec::new();
    for a in 0..spans.len().saturating_sub(2) {
        let (sa, sb, next) = (&spans[a], &spans[a + 1], &spans[a + 2]);
        let (Some(ta), Some(tb)) = (wide_single_glyph_tracking(sa), wide_single_glyph_tracking(sb))
        else {
            continue;
        };
        let tol = PAIR_JOIN_TOL_EM * sa.size;
        let is_pair = (ta - tb).abs() <= tol
            && same_line(sa, sb)
            && (sb.x - (sa.x + sa.word_advance)).abs() <= tol;
        let trailing_ignored = same_line(sb, next)
            && (next.x - (sb.x + sb.advance)).abs() <= TRAILING_TC_IGNORED_FRAC * tb;
        if is_pair && trailing_ignored {
            pairs.push(a);
        }
    }
    pairs
}

/// Give both glyphs of every word-spaced pair ([`word_spaced_pairs`]) whose
/// `Tc` stands out from its line's letter spacing by a word gap the line's
/// tracking as their advance (see the module doc), so the renderer sees the
/// interior space and joins the second glyph to the next run. Spans keep their
/// order; only `word_advance` changes.
pub(super) fn resolve_word_spaced_tracking(spans: &mut [Span]) {
    let pairs = word_spaced_pairs(spans);
    if pairs.is_empty() {
        return;
    }
    let mut by_y: Vec<usize> = (0..spans.len()).filter(|&i| !spans[i].is_vertical).collect();
    by_y.sort_by(|&a, &b| spans[a].y.total_cmp(&spans[b].y));
    let mut updates = Vec::new();
    for c in pairs.into_iter().flat_map(|a| [a, a + 1]) {
        let s = &spans[c];
        let tol = SAME_LINE_EM * s.size;
        let lo = by_y.partition_point(|&i| spans[i].y < s.y - tol);
        let hi = by_y.partition_point(|&i| spans[i].y <= s.y + tol);
        let line = by_y[lo..hi].iter().filter_map(|&i| glyph_tracking(&spans[i])).collect();
        let Some(median) = weighted_median(line) else { continue };
        if s.word_advance - s.advance - median > WORD_GAP_EM * s.size {
            updates.push((c, s.advance + median.max(0.0)));
        }
    }
    for (i, word_advance) in updates {
        spans[i].word_advance = word_advance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(text: &str, x: f64, advance: f64, tracking: f64) -> Span {
        Span {
            text: text.to_string(),
            x,
            y: 100.0,
            size: 8.0,
            advance,
            word_advance: advance + tracking * text.chars().count() as f64,
            is_bold: false,
            is_italic: false,
            is_underline: false,
            is_vertical: false,
        }
    }

    #[test]
    fn weighted_median_counts_each_value_by_its_weight() {
        assert_eq!(weighted_median(vec![(5.0, 1), (0.1, 3)]), Some(0.1));
        assert_eq!(weighted_median(vec![(5.0, 3), (0.1, 1)]), Some(5.0));
        assert_eq!(weighted_median(Vec::new()), None);
    }

    #[test]
    fn outlier_glyph_tracking_drops_to_the_line_tracking() {
        // `ct` starts at `O`'s outline end (25.9): the trailing `Tc` was ignored.
        let mut spans = vec![
            glyph("Jul", 0.0, 10.0, 0.1),
            glyph("y", 10.3, 4.0, 5.6),
            glyph("O", 19.9, 6.0, 5.6),
            glyph("ct", 25.9, 8.0, 0.1),
        ];
        resolve_word_spaced_tracking(&mut spans);
        assert!((spans[1].word_advance - 4.1).abs() < 1e-9);
        assert!((spans[2].word_advance - 6.1).abs() < 1e-9);
        assert!((spans[0].word_advance - 10.3).abs() < 1e-9, "ordinary run untouched");
    }

    #[test]
    fn a_pair_without_proof_of_an_ignored_trailing_tc_keeps_its_advances() {
        // Same pair; the next run follows at the full tracked advance (31.5),
        // or there is none: letter spacing, even among untracked runs.
        for tail in [vec![glyph("ct", 31.5, 8.0, 0.1)], Vec::new()] {
            let mut spans =
                vec![glyph("Jul", 0.0, 10.0, 0.1), glyph("y", 10.3, 4.0, 5.6), glyph("O", 19.9, 6.0, 5.6)];
            spans.extend(tail);
            let before: Vec<f64> = spans.iter().map(|s| s.word_advance).collect();
            resolve_word_spaced_tracking(&mut spans);
            let after: Vec<f64> = spans.iter().map(|s| s.word_advance).collect();
            assert_eq!(before, after);
        }
    }

    #[test]
    fn a_line_tracked_throughout_keeps_its_advances() {
        let mut spans = vec![glyph("S", 0.0, 6.0, 5.0), glyph("P", 11.0, 6.0, 5.0), glyph("A", 22.0, 6.0, 5.0)];
        let before: Vec<f64> = spans.iter().map(|s| s.word_advance).collect();
        resolve_word_spaced_tracking(&mut spans);
        let after: Vec<f64> = spans.iter().map(|s| s.word_advance).collect();
        assert_eq!(before, after);
    }
}
