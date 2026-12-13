// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Positioned text tokens for chart recognition, and tick-label parsing.

use crate::layout::reading_order::WORD_GAP_EM;
use crate::layout::Span;

/// A gap wider than this (in em of the run's size) starts a new token: chart
/// labels sit apart, while a word space inside a phrase is ~0.25-0.33 em.
const TOKEN_GAP_EM: f64 = 0.6;
/// Two spans on one visual line whose baselines differ by more than this (in
/// em) are separate tokens (a label sitting a little off the line's baseline).
const TOKEN_BASELINE_EM: f64 = 0.3;
/// Glyph box above / below the baseline, as a fraction of the size.
const ASCENT_EM: f64 = 0.8;
const DESCENT_EM: f64 = 0.2;
/// How close, in em of the run's size, the next run must start to the previous
/// run's tracked end (its `word_advance`) to continue it: closer than a word
/// space, so the renderer itself would put no space there.
const TRACKED_CONTINUE_EM: f64 = WORD_GAP_EM;
/// Largest per-glyph tracking, in em, that is letter spacing rather than a
/// word or label space drawn with `Tc` (axis ticks spaced by tracking).
const LETTER_TRACKING_MAX_EM: f64 = WORD_GAP_EM;
/// How close, in em of the run's size, the next run must start to the point
/// where the previous run's last glyph is drawn (its tracked end less that
/// glyph's own `Tc`) to continue it glyph to glyph: a `TJ` kern that takes the
/// tracking back exactly, within kerning jitter.
const DRAWN_END_TOL_EM: f64 = 0.05;
/// Widest `Tw` per space, in em of the run's size, that a run with spaces can
/// carry when its `Tc` is read from the run drawn after it. Wider, and the
/// next run was drawn in another text state: a `Tc` reset between two `TJ`s.
const BORROWED_TC_MAX_TW_EM: f64 = TOKEN_GAP_EM;
/// Longest text that can still be a tick label (`-$1,250.5T` is 10).
const MAX_TICK_CHARS: usize = 10;

/// One label-sized run of text: consecutive spans of a visual line with no
/// wide gap between them.
#[derive(Clone, Debug)]
pub(crate) struct Tok {
    pub text: String,
    pub x0: f64,
    pub x1: f64,
    /// Baseline of the token's first span.
    pub y: f64,
    pub size: f64,
    pub bold: bool,
    /// Index of the visual line and of the first / one-past-last span.
    pub line: usize,
    pub span_lo: usize,
    pub span_hi: usize,
}

impl Tok {
    pub fn top(&self) -> f64 {
        self.y + ASCENT_EM * self.size
    }
    pub fn bottom(&self) -> f64 {
        self.y - DESCENT_EM * self.size
    }
    pub fn cx(&self) -> f64 {
        0.5 * (self.x0 + self.x1)
    }
    pub fn cy(&self) -> f64 {
        0.5 * (self.top() + self.bottom())
    }
}

/// Split every visual line into tokens.
pub(crate) fn tokenize(lines: &[Vec<Span>]) -> Vec<Tok> {
    let mut out = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let mut cur: Option<Tok> = None;
        // End of the previous run including its tracking: the word-space test
        // measures from here, exactly as the renderer does.
        let mut word_end = f64::NEG_INFINITY;
        for (si, s) in line.iter().enumerate() {
            let size = s.size.max(0.1);
            let prev_word_end = std::mem::replace(&mut word_end, s.x + s.word_advance);
            if let Some(t) = cur.as_mut() {
                let join_at = if si > 0 { continuation_point(&line[si - 1], s) } else { None };
                let gap = join_at.map_or(s.x - t.x1, |at| s.x - at);
                let same_base = (s.y - t.y).abs() <= TOKEN_BASELINE_EM * size;
                if gap <= TOKEN_GAP_EM * size && same_base {
                    // A space shows both past the drawn glyphs and past the
                    // run's tracked advance.
                    let spaced = gap.min(s.x - prev_word_end) > WORD_GAP_EM * size;
                    if spaced && !t.text.ends_with(' ') && !s.text.starts_with(' ') {
                        t.text.push(' ');
                    }
                    t.text.push_str(&s.text);
                    t.x1 = t.x1.max(s.x + s.advance);
                    t.size = t.size.max(size);
                    t.bold &= s.is_bold || s.text.trim().is_empty();
                    t.span_hi = si + 1;
                    continue;
                }
            }
            if let Some(t) = cur.take() {
                push_tok(&mut out, t);
            }
            cur = Some(Tok {
                text: s.text.clone(),
                x0: s.x,
                x1: s.x + s.advance,
                y: s.y,
                size,
                bold: s.is_bold,
                line: li,
                span_lo: si,
                span_hi: si + 1,
            });
        }
        if let Some(t) = cur {
            push_tok(&mut out, t);
        }
    }
    out
}

/// Where `s` continues the word `prev` was drawing, if it does: the point the
/// gap to `s` is measured from.
///
/// The producer split a letter-spaced run mid-word (`(…attained by studen)(ts.
/// While)`) and drew the rest exactly where the first part's `Tc` tracking
/// ends. Over a long run that tracking alone (`0.005 Tc` x 127 glyphs at 6.5 pt
/// is 4 pt) passes the token gap. Only a junction of two glyphs qualifies: a
/// run ending or starting in a space (a `Tw` gap to a page number), or tracking
/// wide enough to be a word space (ticks spaced by `Tc`), keeps its glyph-end
/// gap. That point is the tracked end.
///
/// Wide tracking is letter spacing too when a `TJ` kern takes it back: the
/// Bank of Japan's chart panel titles are `.2222 Tc [(    M)221.9(a)225(j)…]TJ`,
/// each run starting where the previous run's last glyph is drawn. Interior
/// `Tc` (after the leading spaces as well) puts that glyph past `x + advance`,
/// so the glyph-end gap read `M ajor banks`. A run starting at that drawn end
/// continues the word from there.
fn continuation_point(prev: &Span, s: &Span) -> Option<f64> {
    let size = s.size.max(0.1);
    let glyphs = prev.text.chars().count().max(1) as f64;
    let per_glyph = (prev.word_advance - prev.advance) / glyphs;
    let joins_glyphs = !prev.text.ends_with(char::is_whitespace) && !s.text.starts_with(char::is_whitespace);
    if !joins_glyphs {
        return None;
    }
    let tracked_end = prev.x + prev.word_advance;
    if per_glyph <= LETTER_TRACKING_MAX_EM * size && (s.x - tracked_end).abs() <= TRACKED_CONTINUE_EM * size {
        return Some(tracked_end);
    }
    let tc = char_spacing(prev, s)?;
    let drawn_end = tracked_end - tc;
    ((s.x - drawn_end).abs() <= DRAWN_END_TOL_EM * size).then_some(drawn_end)
}

/// Per-glyph tracking of a run without spaces: its `Tc` alone.
fn spaceless_tracking(s: &Span) -> Option<f64> {
    let n = s.text.chars().count();
    (n > 0 && !s.text.contains(char::is_whitespace)).then(|| (s.word_advance - s.advance) / n as f64)
}

/// The `Tc` that `prev` adds after its last glyph, from the producer's own
/// numbers: `prev`'s spacing per glyph when it has no spaces, else the
/// spacing per glyph of the spaceless run `s` drawn next in the same text
/// state. A run with spaces mixes their `Tw` into its average (eleven
/// `Tw`-padded spaces before `T` in `(its           T)`), so that average
/// misplaces its last glyph.
///
/// The borrowed `Tc` must explain `prev`'s spacing with a plausible `Tw`
/// per space: a `Tc` reset between the runs leaves all of `prev`'s
/// tracking to its spaces.
fn char_spacing(prev: &Span, s: &Span) -> Option<f64> {
    if let Some(tc) = spaceless_tracking(prev) {
        return Some(tc);
    }
    let tc = spaceless_tracking(s)?;
    let spaces = prev.text.chars().filter(|c| c.is_whitespace()).count() as f64;
    let glyphs = prev.text.chars().count() as f64;
    let tw = (prev.word_advance - prev.advance - glyphs * tc) / spaces;
    (tw <= BORROWED_TC_MAX_TW_EM * prev.size.max(0.1)).then_some(tc)
}

/// Glyph width, per 1000 em, assumed for a character outside Latin-1 when a
/// run's leading spaces are measured (a digit's width).
const WIDE_GLYPH_W: f64 = 556.0;

/// Where a run's first glyph is drawn. A run padded with leading spaces
/// (`(          13.7)`, set to right-align its digits) starts at its origin
/// but draws past the spaces: their share of the run's advance, the shares
/// taken from Helvetica's widths.
pub(crate) fn ink_start(s: &Span) -> f64 {
    let lead = s.text.chars().take_while(|c| c.is_whitespace()).count();
    if lead == 0 {
        return s.x;
    }
    let w = |c: char| crate::glyph_data::HELVETICA_WIDTHS.get(c as usize).copied().unwrap_or(WIDE_GLYPH_W);
    let total: f64 = s.text.chars().map(w).sum();
    let pad: f64 = s.text.chars().take(lead).map(w).sum();
    if total > 0.0 {
        s.x + s.advance * pad / total
    } else {
        s.x
    }
}

fn push_tok(out: &mut Vec<Tok>, mut t: Tok) {
    let trimmed = t.text.trim();
    if trimmed.is_empty() {
        return;
    }
    t.text = trimmed.to_string();
    out.push(t);
}

/// The numeric value of a tick label (`0`, `-2`, `−10`, `$0.5T`, `25%`,
/// `1,250`, `2024`), or `None` for anything else. Units and currency signs are
/// dropped: an axis is recognised by its evenly stepped values, so only the
/// number matters.
pub(crate) fn tick_value(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > MAX_TICK_CHARS {
        return None;
    }
    let mut s = t;
    let mut negative = false;
    let strip_sign = |s: &mut &str, negative: &mut bool| {
        for minus in ['-', '\u{2212}', '\u{2013}'] {
            if let Some(rest) = s.strip_prefix(minus) {
                *s = rest;
                *negative = !*negative;
                return;
            }
        }
        if let Some(rest) = s.strip_prefix('+') {
            *s = rest;
        }
    };
    strip_sign(&mut s, &mut negative);
    for cur in ['$', '\u{20ac}', '\u{a3}', '\u{a5}'] {
        if let Some(rest) = s.strip_prefix(cur) {
            s = rest;
            break;
        }
    }
    strip_sign(&mut s, &mut negative);
    if let Some(rest) = s.strip_suffix(|c: char| matches!(c, '%' | 'T' | 'B' | 'M' | 'K' | 'k')) {
        s = rest;
    }
    if s.is_empty() || !s.starts_with(|c: char| c.is_ascii_digit()) || !s.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if !s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') || s.matches('.').count() > 1 {
        return None;
    }
    // Thousands groups must be exactly three digits; a decimal comma is not a
    // tick label format the axis check needs.
    let (int_part, frac) = match s.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (s, None),
    };
    let groups: Vec<&str> = int_part.split(',').collect();
    if groups.len() > 1 && (groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3)) {
        return None;
    }
    let digits: String = groups.concat();
    let v: f64 = match frac {
        Some(f) if !f.is_empty() => format!("{digits}.{f}").parse().ok()?,
        Some(_) => return None,
        None => digits.parse().ok()?,
    };
    Some(if negative { -v } else { v })
}
