// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Geometric line-wrap continuation.
//!
//! The text-only paragraph reflow (`crate::reflow`) can only guess from
//! characters, so it refuses to join a line onto the next one when the next
//! opens on a capital (`... since the` / `April 2024 report ...`) or when the
//! first ends a sentence. The renderers still hold the geometry, which settles
//! the question: a body line that *fills the column measure* (the next line's
//! first word could not have fit after it), followed at body leading by a
//! line of the same size and style starting at the same left edge, is a
//! wrapped continuation of the same paragraph. Such a line is appended to the
//! previous output line here, before the reflow sees it.
//!
//! Everything else keeps its own line: headings and list items (by role), an
//! indented paragraph opening, extra paragraph spacing, a size or style change
//! at the wrap point (captions, notes, labels), short label lines that stop
//! well before the measure, rows split at a column gap, and the boundary
//! between two column streams (the callers reset the state there).

use super::wrap_join_text::{closed_hyphen_wrap, opens_with_note_marker, text_allows_join};
use super::*;

/// Shortfall from the measure, in em, still read as a full line (justified
/// text and trailing-space slop).
const FILL_TOL_EM: f64 = 1.0;
/// Width of an inter-word space, in em, for the "next word would not fit"
/// test on ragged-right text.
const SPACE_EM: f64 = 0.25;
/// Baseline pitch range, in em of the wrapped line, that can be body leading
/// at all. The upper bound stays under the renderers' 2 em blank-line break.
const MIN_WRAP_PITCH_EM: f64 = 0.9;
const MAX_WRAP_PITCH_EM: f64 = 1.9;
/// Body leading assumed when the column has too few running-text lines to
/// measure its own.
const DEFAULT_BODY_PITCH_EM: f64 = 1.35;
/// A wrap pitch matches the column's body leading (or the pitch just above
/// it in the same paragraph) within this, in em. More is paragraph spacing.
const PITCH_DRIFT_EM: f64 = 0.15;
/// Font-size difference, in points, still read as the same size.
const SIZE_TOL_PT: f64 = 0.5;
/// A continuation may start at most this far (em) right of the line above;
/// more is an indented paragraph opening or a hanging list body.
const INDENT_TOL_EM: f64 = 0.5;
/// The line above may sit at most this far (em) right of its continuation: a
/// first-line indent.
const FIRST_LINE_INDENT_EM: f64 = 4.0;
/// A numbered note's continuation may hang this far (em) right of the
/// note's first line, under its text rather than its number.
const HANGING_INDENT_EM: f64 = 2.5;
/// Running-text lines that must end at one right edge (within
/// [`FILL_TOL_EM`]) for it to be the column's measure. A single wider line is
/// an outlier (a running header, a URL), and two equally long labels are a
/// coincidence; a text block sets its margin with many lines.
const MARGIN_HITS: usize = 3;
/// Share of running-text lines allowed past a margin (at least one: a
/// running header or a long URL line).
const MAX_BEYOND_SHARE: f64 = 0.1;
/// A line ending within this many em short of the measure reads as a filled
/// running-text line (ragged-right text stops at most about a long word short).
const NEAR_MEASURE_EM: f64 = 4.0;
/// Share of a column's running-text lines *at the wrapped line's size* that
/// must end near the measure for that text to read as prose. A table's label
/// column (row labels of very different lengths) falls below it, while
/// footnotes in a different size beside it do not dilute it.
const PROSE_FILL_SHARE: f64 = 0.4;
/// A wrapped line carries at least this many words; shorter lines are labels
/// (a name, a date, a field) even when they happen to be the widest line.
pub(super) const MIN_WRAP_WORDS: usize = 3;

/// Dashes set closed up (no surrounding space) in running text.
const CLOSED_DASHES: &[char] = &['\u{2013}', '\u{2014}'];

/// Geometry of the last body line emitted, remembered so the next line can be
/// tested as its wrapped continuation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapEdge {
    x0: f64,
    x1: f64,
    y: f64,
    /// Size and style of the line's last visible span (the wrap point).
    size: f64,
    /// Largest size on the line: a line set mostly larger than the next (a
    /// roster name over its title) is a separate field even when its last
    /// span matches.
    max_size: f64,
    bold: bool,
    italic: bool,
    /// Pitch from the body line above this one, when it could be body
    /// leading (the fallback when the column leading is unknown).
    pitch: Option<f64>,
    words: usize,
    /// `out.len()` right after this line was written: a join is only valid
    /// while nothing else has been emitted since.
    end: usize,
}

fn visible(seg: &[Span]) -> impl Iterator<Item = &Span> {
    seg.iter().filter(|s| !s.text.trim().is_empty())
}

/// Right edge of the visible ink of `line`.
fn right_edge(line: &[Span]) -> f64 {
    visible(line).map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max)
}

/// No-break spaces: a line can never wrap at them, so `April\u{a0}2024` is one
/// unbreakable unit for the "next word would not fit" test.
const NO_BREAK_SPACES: &[char] = &['\u{a0}', '\u{2007}', '\u{202f}'];

fn is_break_space(c: char) -> bool {
    c.is_whitespace() && !NO_BREAK_SPACES.contains(&c)
}

/// Width of the first unbreakable unit of `seg`: up to the first breaking
/// space, across spans that abut without a word gap (a span holding several
/// words is apportioned by characters).
fn first_word_width(seg: &[Span]) -> f64 {
    let mut width = 0.0;
    let mut prev_end: Option<f64> = None;
    for s in seg.iter().skip_while(|s| s.text.trim().is_empty()) {
        if let Some(end) = prev_end {
            if s.x - end > SPACE_EM * 0.5 * s.size.max(0.1) {
                break;
            }
        }
        let text = if prev_end.is_none() { s.text.trim_start() } else { s.text.as_str() };
        let total = text.chars().count().max(1) as f64;
        if let Some(k) = text.chars().position(is_break_space) {
            width += s.advance * k as f64 / total;
            break;
        }
        width += s.advance;
        prev_end = Some(s.x + s.advance);
    }
    width
}

/// Rough word count of a visual line from its geometry: spans that abut
/// without a word gap are one word; a span's own breaking spaces split it.
fn word_count(line: &[Span]) -> usize {
    let mut words = 0;
    let mut prev: Option<&Span> = None;
    for s in visible(line) {
        let starts_new = prev.map_or(true, |p| {
            s.x - (p.x + p.advance) > SPACE_EM * 0.5 * s.size.max(0.1)
                || p.text.ends_with(is_break_space)
                || s.text.starts_with(is_break_space)
        });
        let pieces = s.text.split(is_break_space).filter(|w| !w.is_empty()).count();
        words += if starts_new { pieces } else { pieces.saturating_sub(1) };
        prev = Some(s);
    }
    words
}

/// Right margin of a column, from its running-text lines (short lines such
/// as a page number or a margin label are skipped).
struct ColumnMeasure {
    /// The widest right edge reached by at least [`MARGIN_HITS`] lines, or the
    /// widest edge of all when no edge is shared.
    right: f64,
    /// Whether `right` is shared by [`MARGIN_HITS`] lines.
    confirmed: bool,
    /// `(right edge, size)` of every running-text line considered.
    edges: Vec<(f64, f64)>,
}

fn column_measure(lines: &[Vec<Span>]) -> ColumnMeasure {
    let mut edges: Vec<(f64, f64)> = lines
        .iter()
        .filter(|l| word_count(l) >= MIN_WRAP_WORDS)
        .filter_map(|l| Some((right_edge(l), visible(l).last()?.size.max(0.1))))
        .collect();
    edges.sort_by(|a, b| b.0.total_cmp(&a.0));
    // A margin is shared by several lines and crossed by (almost) none: a
    // cluster of equal label widths with longer lines past it is no margin.
    let allowed_beyond = (edges.len() as f64 * MAX_BEYOND_SHARE).floor() as usize;
    let shared = edges.iter().find(|(x, size)| {
        let tol = FILL_TOL_EM * size;
        edges.iter().filter(|(y, _)| (x - y).abs() <= tol).count() >= MARGIN_HITS
            && edges.iter().filter(|(y, _)| *y > x + tol).count() <= allowed_beyond.max(1)
    });
    ColumnMeasure {
        right: shared.or(edges.first()).map_or(f64::NEG_INFINITY, |e| e.0),
        confirmed: shared.is_some(),
        edges,
    }
}

fn is_wrap_pitch(pitch: f64, em: f64) -> bool {
    (MIN_WRAP_PITCH_EM * em..=MAX_WRAP_PITCH_EM * em).contains(&pitch)
}

/// Body leading of a column: the lower median baseline pitch between
/// consecutive running-text lines (paragraph spacing only ever adds to the
/// pitch, so ties resolve toward the leading), or `None` when there are none
/// to measure.
fn column_body_pitch(lines: &[Vec<Span>]) -> Option<f64> {
    let text: Vec<&Vec<Span>> = lines.iter().filter(|l| word_count(l) >= MIN_WRAP_WORDS).collect();
    let mut pitches: Vec<f64> = text
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (visible(w[0]).next()?, visible(w[1]).next()?);
            let pitch = a.y - b.y;
            is_wrap_pitch(pitch, a.size.max(0.1)).then_some(pitch)
        })
        .collect();
    if pitches.is_empty() {
        return None;
    }
    pitches.sort_by(f64::total_cmp);
    Some(pitches[(pitches.len() - 1) / 2])
}

impl ListRunState {
    /// Start a new column context: forget the previous line and take the
    /// measure (right margin) and body leading from `lines`.
    pub(crate) fn begin_column(&mut self, lines: &[Vec<Span>]) {
        self.wrap = None;
        let m = column_measure(lines);
        (self.measure, self.measure_confirmed, self.column_edges) = (m.right, m.confirmed, m.edges);
        self.body_pitch = column_body_pitch(lines);
    }

    /// Continue the current column context with more of its lines: the measure
    /// can only widen, and the leading is re-measured when the lines allow.
    pub(crate) fn extend_column(&mut self, lines: &[Vec<Span>]) {
        let m = column_measure(lines);
        // An unconfirmed edge (one outlier line) never widens a measure that
        // earlier lines already set.
        if m.confirmed || self.column_edges.is_empty() {
            self.measure = self.measure.max(m.right);
        }
        self.measure_confirmed |= m.confirmed;
        self.column_edges.extend(m.edges);
        self.body_pitch = column_body_pitch(lines).or(self.body_pitch);
    }

    /// Whether `seg` continues the last emitted body line as a wrap. With
    /// `hanging`, the output line opens on a note number, so its continuation
    /// may hang under the note text.
    fn continues(&self, prev: &WrapEdge, seg: &[Span], pitch: f64, hanging: bool) -> bool {
        let Some(first) = visible(seg).next() else {
            return false;
        };
        let em = prev.size.max(0.1);
        let x0 = first.x;
        let x1 = right_edge(seg);
        let body_pitch = self.body_pitch.or(prev.pitch).unwrap_or(DEFAULT_BODY_PITCH_EM * em);
        let leading = is_wrap_pitch(pitch, em) && pitch <= body_pitch + PITCH_DRIFT_EM * em;
        let same_face = (first.size - prev.size).abs() <= SIZE_TOL_PT
            && (first.size - prev.max_size).abs() <= SIZE_TOL_PT
            && first.is_bold == prev.bold
            && first.is_italic == prev.italic;
        let indent_tol = if hanging { HANGING_INDENT_EM } else { INDENT_TOL_EM };
        let aligned = x0 <= prev.x0 + indent_tol * em
            && x0 >= prev.x0 - FIRST_LINE_INDENT_EM * em
            && x0 < prev.x1;
        let right = self.measure.max(prev.x1).max(x1);
        let shortfall = right - prev.x1;
        let fills = shortfall <= FILL_TOL_EM * em || shortfall < first_word_width(seg) + SPACE_EM * em;
        leading
            && same_face
            && aligned
            && fills
            && self.measure_confirmed
            && self.is_prose(em)
            && prev.words >= MIN_WRAP_WORDS
    }

    /// Whether the column's text at `size` reads as running text: enough of
    /// its lines end near the measure (not short of it, nor past it). A
    /// table's label column does not, and its longest label "filling" the
    /// column is no wrap.
    fn is_prose(&self, size: f64) -> bool {
        let same: Vec<f64> = self
            .column_edges
            .iter()
            .filter(|(_, s)| (s - size).abs() <= SIZE_TOL_PT)
            .map(|(x, _)| *x)
            .collect();
        let near = same
            .iter()
            .filter(|x| (-FILL_TOL_EM * size..=NEAR_MEASURE_EM * size).contains(&(self.measure - **x)))
            .count();
        near as f64 >= PROSE_FILL_SHARE * same.len() as f64
    }
}

/// Write one rendered visual line (`text`, already formatted for `role`) to
/// `out`, appending it to the previous output line when the geometry says it
/// is that line's wrapped continuation. `whole` is false when the visual line
/// was split at a column gap: a fragment never joins and is never joined.
pub(crate) fn emit_line(
    out: &mut String,
    state: &mut ListRunState,
    seg: &[Span],
    role: &LineRole,
    text: &str,
    whole: bool,
) {
    let body = whole && matches!(role, LineRole::Body);
    let y = seg.first().map_or(0.0, |s| s.y);
    let prev = state.wrap.take().filter(|p| p.end == out.len() && out.ends_with('\n'));
    let pitch = prev.map(|p| p.y - y);
    let start = out[..out.len().saturating_sub(1)].rfind('\n').map_or(0, |i| i + 1);
    let join = body
        && prev.is_some_and(|p| {
            let hanging = opens_with_note_marker(&out[start..out.len() - 1]);
            state.continues(&p, seg, p.y - y, hanging)
        })
        && text_allows_join(&out[start..out.len() - 1], text);
    if join {
        out.pop(); // the previous line's '\n'
        let mut last = out.split_off(start);
        if !crate::reflow::merge_same_emphasis(&mut last, text) {
            // A line broken after an en/em dash (a range, an aside) joins
            // tight: `1990–` + `March 1991` is `1990–March 1991`; so does a
            // compound or range broken at its hyphen (`États‑` + `Unis`).
            if !last.trim_end().ends_with(CLOSED_DASHES) && !closed_hyphen_wrap(&last, text) {
                last.push(' ');
            }
            last.push_str(text.trim_start());
        }
        out.push_str(&last);
    } else {
        out.push_str(text);
    }
    out.push('\n');
    if !body {
        return;
    }
    let Some(last) = visible(seg).last() else {
        return;
    };
    let em = last.size.max(0.1);
    state.wrap = Some(WrapEdge {
        x0: visible(seg).next().map_or(last.x, |s| s.x),
        x1: right_edge(seg),
        y,
        size: last.size,
        max_size: visible(seg).map(|s| s.size).fold(last.size, f64::max),
        bold: last.is_bold,
        italic: last.is_italic,
        pitch: pitch.filter(|p| is_wrap_pitch(*p, em)),
        words: text.split_whitespace().count(),
        end: out.len(),
    });
}
