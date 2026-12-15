// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Footnote markers on table cells.
//!
//! A footnote marker is a smaller digit (or `*`, `†`, a lower-case letter such
//! as a release's `r` revised / `p` preliminary, ...) raised above the
//! label it annotates. The cell builders read a visual line's words by their
//! horizontal gaps only, so the marker abuts its label and is glued onto it
//! (`Leveraged loans1`), changing the label's text. Prose already renders such
//! a marker as inline LaTeX (`word$^{1}$`, see [`crate::layout::latex_math`]);
//! this pass gives table cells the same rendering, from the same geometry: a
//! marker is recognised on the visual line and its glued token in the cell is
//! rewritten.

use std::collections::HashSet;

use super::rulers::TableHit;
use crate::layout::glyph_stream::Span;
use crate::layout::latex_math::LatexExpr;
use crate::models::CELL_LINE_BREAK_PENDING;

/// A marker holds at most this many characters.
const MAX_MARK_CHARS: usize = 3;
/// A marker is set at most this fraction of its label's font size.
const MAX_MARK_SIZE_RATIO: f64 = 0.85;
/// A marker's baseline sits between these multiples of the label's font size
/// above the label's baseline.
const MIN_RISE_EM: f64 = 0.12;
const MAX_RISE_EM: f64 = 0.8;
/// A marker set at its label's own size (a release that raises its notes
/// without shrinking them) is at most this many times the label's size
/// (rounding of the two runs' sizes)...
const MAX_FULL_SIZE_MARK_RATIO: f64 = 1.02;
/// ...and its baseline rises at least this many em: a smaller offset between
/// two runs of one size is baseline jitter, not a superscript.
const MIN_FULL_SIZE_RISE_EM: f64 = 0.2;
/// A list of notes on one label (`2,4`): note numbers joined by this
/// separator, at most [`MAX_MARK_LIST_CHARS`] characters in all.
const MARK_LIST_SEPARATOR: char = ',';
const MAX_MARK_LIST_CHARS: usize = 5;
/// A note list may also be set as separate raised runs (`15 `, `, `, `16`):
/// every run after the first sits on the first mark's baseline and at its
/// size, within this many em of the label's font.
const MAX_LIST_RUN_OFFSET_EM: f64 = 0.1;
/// A marker and the glyph run before it are at most this far apart (em of the
/// label's font): the marker abuts the word it annotates.
const MAX_ABUT_GAP_EM: f64 = 0.3;
/// Non-digit footnote symbols.
const MARK_SYMBOLS: [char; 7] = ['*', '†', '‡', '§', '¶', '#', '+'];
/// A stub year may carry a footnote marker (a series break noted on the year):
/// four digits within this range. Any other number before a raised digit
/// keeps the glued reading (an exponent or a value, not a note).
const MARKED_YEARS: std::ops::RangeInclusive<u32> = 1800..=2099;
const YEAR_DIGITS: usize = 4;

pub(super) fn is_year(word: &str) -> bool {
    word.len() == YEAR_DIGITS && word.parse().is_ok_and(|y: u32| MARKED_YEARS.contains(&y))
}

/// A letter marker (a release's `r` revised / `p` preliminary, a note's `a`)
/// holds at most this many lower-case letters: a longer raised group is an
/// abbreviation's tail (`M` + `me`), not a note.
const MAX_LETTER_MARK_CHARS: usize = 1;

fn is_mark_text(t: &str) -> bool {
    let n = t.chars().count();
    let symbols = (1..=MAX_MARK_CHARS).contains(&n) && t.chars().all(|c| c.is_ascii_digit() || MARK_SYMBOLS.contains(&c));
    let letters = (1..=MAX_LETTER_MARK_CHARS).contains(&n) && t.chars().all(|c| c.is_ascii_lowercase());
    symbols || letters || is_mark_list(t)
}

/// Is `t` a list of note numbers (`2,4`): at least two, each non-empty and
/// all digits, within [`MAX_MARK_LIST_CHARS`]?
fn is_mark_list(t: &str) -> bool {
    let parts: Vec<&str> = t.split(MARK_LIST_SEPARATOR).collect();
    t.chars().count() <= MAX_MARK_LIST_CHARS
        && parts.len() >= 2
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// `t` trimmed, with the spaces around its list separators dropped
/// (`15, 16` -> `15,16`): a note list is rendered compact whatever the
/// spacing it was set with.
fn compact_mark(t: &str) -> String {
    t.split(MARK_LIST_SEPARATOR).map(str::trim).collect::<Vec<&str>>().join(&MARK_LIST_SEPARATOR.to_string())
}

/// The note list a mark at `line[i]` opens when more raised runs follow it as
/// separate runs (`15 `, `, `, `16`): each separator and note number abuts
/// the run before it and sits at the mark's own baseline and size (see
/// [`MAX_LIST_RUN_OFFSET_EM`]), and the whole stays a list of notes (see
/// [`is_mark_list`]). Returns the compact mark text, `mark` itself when no
/// list run follows, and `None` when the runs list more notes than a mark
/// list holds: no prefix of such a list is read as the mark.
fn with_list_runs(line: &[Span], i: usize, mark: String, label_size: f64) -> Option<String> {
    let first = &line[i];
    let tol = MAX_LIST_RUN_OFFSET_EM * label_size;
    let on_mark = |s: &Span| (s.y - first.y).abs() <= tol && (s.size - first.size).abs() <= tol;
    let abuts = |prev: &Span, next: &Span| gap(prev, next) <= MAX_ABUT_GAP_EM * label_size;
    let mut text = mark;
    let mut j = i + 1;
    while let (Some(sep), Some(num)) = (line.get(j), line.get(j + 1)) {
        let digits = num.text.trim();
        let listed = sep.text.trim() == MARK_LIST_SEPARATOR.to_string()
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && on_mark(sep)
            && on_mark(num)
            && abuts(&line[j - 1], sep)
            && abuts(sep, num);
        if !listed {
            break;
        }
        text = format!("{text}{MARK_LIST_SEPARATOR}{digits}");
        if !is_mark_list(&text) {
            return None;
        }
        j += 2;
    }
    Some(text)
}

/// Left edges of the footnote marks raised over a word in `line` that
/// [`mark_cell_footnotes`] cannot set as marks (`19/09¹`: not a word it
/// reads): in a cell such a mark reads as one more digit.
pub(super) fn unset_marks_x(line: &[Span]) -> impl Iterator<Item = f64> + '_ {
    line.iter().enumerate().skip(1).filter(|(i, s)| {
        let word = &line[i - 1];
        is_mark_text(&compact_mark(&s.text)) && raised_as_mark(s.size, word.size, s.y - word.y) && base_word(line, *i, word.size.max(0.1)).is_none()
    }).map(|(_, s)| s.x)
}

/// Is a run of `mark_size` whose baseline sits `rise` above a label of
/// `label_size` set as a marker: smaller and raised by [`MIN_RISE_EM`], or
/// at the label's own size and raised by [`MIN_FULL_SIZE_RISE_EM`]; never
/// above [`MAX_RISE_EM`].
fn raised_as_mark(mark_size: f64, label_size: f64, rise: f64) -> bool {
    let label_size = label_size.max(0.1);
    let min_rise = if mark_size <= MAX_MARK_SIZE_RATIO * label_size {
        MIN_RISE_EM
    } else if mark_size <= MAX_FULL_SIZE_MARK_RATIO * label_size {
        MIN_FULL_SIZE_RISE_EM
    } else {
        return false;
    };
    (min_rise * label_size..=MAX_RISE_EM * label_size).contains(&rise)
}

/// Is `word` a label of letters and digits ending in a digit (`Q2`, `H1`)?
/// A raised letter on it is a note (`Q2` + `r`); a raised digit stays an
/// exponent or a formula's count (`CO2`).
fn is_alphanumeric_label(word: &str) -> bool {
    word.chars().any(char::is_alphabetic) && word.chars().last().is_some_and(|c| c.is_ascii_digit())
}

/// Does `word` end like a label a marker annotates: a letter or `)`, or an
/// abbreviation's full stop after a letter (`Sept.`, `Oct.`)?
fn ends_as_label(word: &str) -> bool {
    let mut tail = word.chars().rev();
    match tail.next() {
        Some('.') => tail.next().is_some_and(char::is_alphabetic),
        Some(c) => c.is_alphabetic() || c == ')',
        None => false,
    }
}

/// A marker may start this far (em of the label's font) inside the end of the
/// word it annotates (word boxes are measured from advances, not ink).
const MAX_ABUT_OVERLAP_EM: f64 = 0.3;

/// A run of text placed on its own visual line: its text, start and end `x`,
/// baseline and font size.
pub(super) struct PlacedWord<'a> {
    pub text: &'a str,
    pub x0: f64,
    pub x1: f64,
    pub y: f64,
    pub size: f64,
}

/// Is `mark` a footnote marker raised on `base`: marker text, set smaller,
/// its baseline raised by a fraction of an em, starting where `base` ends?
/// The same geometry [`line_marks`] reads on one visual line, for a marker the
/// line builder put on its own line (a header label wrapped over lines).
pub(super) fn is_raised_mark(mark: &PlacedWord, base: &PlacedWord) -> bool {
    is_mark_text(mark.text.trim()) && is_raised_on(mark, base)
}

/// Is `script` set raised on `base` as a marker is, whatever its text: set
/// smaller (or barely larger) and raised by a fraction of an em, starting
/// where `base` ends? An ordinal's suffix (`1` + `er`) sits so.
pub(super) fn is_raised_on(script: &PlacedWord, base: &PlacedWord) -> bool {
    let size = base.size.max(0.1);
    let rise = script.y - base.y;
    let gap = script.x0 - base.x1;
    raised_as_mark(script.size, size, rise) && (-MAX_ABUT_OVERLAP_EM * size..=MAX_ABUT_GAP_EM * size).contains(&gap)
}

/// `word` followed by its footnote marker: `word$^{n}$` when inline math is
/// on, else glued (`wordn`) as the cell builders emit it.
pub(super) fn with_mark(word: &str, mark: &str, math: bool) -> String {
    if math {
        format!("{word}{}", LatexExpr::superscript(LatexExpr::text(""), LatexExpr::text(mark.trim())).render_inline())
    } else {
        format!("{word}{}", mark.trim())
    }
}

/// Gap between the end of `prev` and the start of `next`.
fn gap(prev: &Span, next: &Span) -> f64 {
    next.x - (prev.x + prev.advance)
}

/// The word a marker at `line[i]` annotates: the abutting run of non-blank
/// text before it, back to the previous word space. `None` when the run
/// before it is not a label (see [`ends_as_label`]; a run ending in a digit
/// takes an exponent, not a note), unless the run is a year (see
/// [`MARKED_YEARS`]) or the marker is a letter on a label ending in a digit
/// (see [`is_alphanumeric_label`]).
fn base_word(line: &[Span], i: usize, label_size: f64) -> Option<String> {
    let letter_mark = line[i].text.trim().chars().all(|c| c.is_ascii_lowercase());
    let mut word = String::new();
    let mut j = i;
    while j > 0 {
        let prev = &line[j - 1];
        if gap(prev, &line[j]) > MAX_ABUT_GAP_EM * label_size {
            break;
        }
        let text = prev.text.as_str();
        if j == i && text.ends_with(char::is_whitespace) {
            return None;
        }
        let tail = text.rsplit(char::is_whitespace).next().unwrap_or("");
        word.insert_str(0, tail);
        if tail.len() < text.len() {
            break;
        }
        j -= 1;
    }
    (ends_as_label(&word) || is_year(&word) || (letter_mark && is_alphanumeric_label(&word))).then_some(word)
}

/// Ink on either side of a blank closer than this many em leaves no room for a
/// word space. When the blank also stands off the baseline of one of them, it
/// lies under the glyphs: padding of another run, no word break. (On one
/// baseline the font's widths may simply be wrong.)
const MAX_COVERED_BLANK_GAP_EM: f64 = 0.1;

/// `line` without the blanks that lie under touching glyphs
/// ([`MAX_COVERED_BLANK_GAP_EM`]).
pub(super) fn without_covered_blanks(line: &[Span]) -> Vec<Span> {
    let blank = |s: &Span| s.text.trim().is_empty();
    let covered = |i: usize| {
        let before = line[..i].iter().rev().find(|s| !blank(s));
        let after = line[i + 1..].iter().find(|s| !blank(s));
        let off = |s: &Span| (s.y - line[i].y).abs() >= MIN_RISE_EM * s.size;
        matches!((before, after), (Some(a), Some(b)) if gap(a, b) < MAX_COVERED_BLANK_GAP_EM * a.size && (off(a) || off(b)))
    };
    (0..line.len()).filter(|&i| !blank(&line[i]) || !covered(i)).map(|i| line[i].clone()).collect()
}

/// `(glued, rendered)` for every footnote marker on `line`: the token the cell
/// builder produced (`loans1`) and its rendering (`loans$^{1}$`).
fn line_marks(line: &[Span]) -> Vec<(String, String)> {
    let line = &without_covered_blanks(line);
    let mut out = Vec::new();
    for (i, s) in line.iter().enumerate().skip(1) {
        let mark = compact_mark(&s.text);
        let label = &line[i - 1];
        let label_size = label.size.max(0.1);
        if !is_mark_text(&mark) || !raised_as_mark(s.size, label_size, s.y - label.y) {
            continue;
        }
        let Some(word) = base_word(line, i, label_size) else { continue };
        let Some(mark) = with_list_runs(line, i, mark, label_size) else { continue };
        let script = LatexExpr::superscript(LatexExpr::text(""), LatexExpr::text(&mark)).render_inline();
        out.push((format!("{word}{mark}"), format!("{word}{script}")));
    }
    out
}

/// Is byte `at` of `cell` a token boundary (start/end, a space or an in-cell
/// break)?
fn boundary_before(cell: &str, at: usize) -> bool {
    cell[..at].chars().last().is_none_or(|c| c.is_whitespace() || c == CELL_LINE_BREAK_PENDING || c == '>')
}

fn boundary_after(cell: &str, at: usize) -> bool {
    cell[at..].chars().next().is_none_or(|c| c.is_whitespace() || c == CELL_LINE_BREAK_PENDING || c == '<')
}

/// End (byte offset) of `glued` read in `cell` from byte `at`, where the
/// cell may have kept spaces around a list separator (`loans15 , 16` for
/// `loans15,16`).
fn spaced_match_end(cell: &str, at: usize, glued: &str) -> Option<usize> {
    let mut rest = &cell[at..];
    for (k, part) in glued.split(MARK_LIST_SEPARATOR).enumerate() {
        if k > 0 {
            rest = rest.trim_start_matches(' ').strip_prefix(MARK_LIST_SEPARATOR)?.trim_start_matches(' ');
        }
        rest = rest.strip_prefix(part)?;
    }
    Some(cell.len() - rest.len())
}

/// Byte range of the first whole-token occurrence of `glued` in `cell` (see
/// [`spaced_match_end`] for the spacing a list may keep).
fn token_at(cell: &str, glued: &str) -> Option<(usize, usize)> {
    let head = glued.split(MARK_LIST_SEPARATOR).next().unwrap_or(glued);
    cell.match_indices(head).map(|(at, _)| at).filter(|&at| boundary_before(cell, at)).find_map(|at| {
        let end = spaced_match_end(cell, at, glued)?;
        boundary_after(cell, end).then_some((at, end))
    })
}

/// How many cells of `row` other than `skip` read as words of the marker's
/// visual line: the evidence that `row` is the line's row.
fn row_agreement(row: &[String], skip: usize, line_words: &HashSet<&str>) -> usize {
    let on_line = |c: &String| c.split_whitespace().all(|w| line_words.contains(w));
    row.iter().enumerate().filter(|&(k, c)| k != skip && !c.trim().is_empty() && on_line(c)).count()
}

/// Rewrite one whole-token occurrence of `glued`: the one in the row whose
/// other cells best agree with the marker's `line` (first such row on a
/// tie). A glued year (`19999`) can equal a value cell elsewhere in the
/// table; the row's other cells tell the stub apart.
fn rewrite(rows: &mut [Vec<String>], glued: &str, rendered: &str, line: &[Span]) {
    let line_words: HashSet<&str> = line.iter().flat_map(|s| s.text.split_whitespace()).collect();
    let mut best: Option<(usize, usize, usize, (usize, usize))> = None;
    for (r, row) in rows.iter().enumerate() {
        for (k, cell) in row.iter().enumerate() {
            let Some(span) = token_at(cell, glued) else { continue };
            let score = row_agreement(row, k, &line_words);
            if best.is_none_or(|(b, ..)| score > b) {
                best = Some((score, r, k, span));
            }
        }
    }
    if let Some((_, r, k, (at, end))) = best {
        rows[r][k].replace_range(at..end, rendered);
    }
}

/// Is `line` nothing but marker text: a row of raised marks the line builder
/// put on a visual line of its own?
pub(super) fn is_mark_only_line(line: &[Span]) -> bool {
    line.iter().any(|s| !s.text.trim().is_empty()) && line.iter().all(|s| s.text.trim().is_empty() || is_mark_text(s.text.trim()))
}

/// `labels` with the marks of the line above them merged in, left to right:
/// one visual line again, read by [`line_marks`]. Marks are read on a line of
/// their own, or on that of a cell set higher in the row; only the marks are
/// taken from it.
fn with_marks_above(above: &[Span], labels: &[Span]) -> Vec<Span> {
    let marks = above.iter().filter(|s| is_mark_text(s.text.trim()));
    let mut merged: Vec<Span> = labels.iter().chain(marks).cloned().collect();
    merged.sort_by(|a, b| a.x.total_cmp(&b.x));
    merged
}

/// Render the footnote markers on every table's cells as `word$^{n}$`: those
/// on a label's own visual line, and those read on the line right above the
/// labels they annotate.
pub fn mark_cell_footnotes(lines: &[Vec<Span>], mut hits: Vec<TableHit>) -> Vec<TableHit> {
    for hit in &mut hits {
        let end = hit.end.min(lines.len().saturating_sub(1));
        for (i, line) in lines.iter().enumerate().take(end + 1).skip(hit.start) {
            for (glued, rendered) in line_marks(line) {
                rewrite(&mut hit.rows, &glued, &rendered, line);
            }
            let Some(below) = lines.get(i + 1).filter(|_| i < end) else { continue };
            // The marks standing on the line below itself are read in its turn.
            let own = line_marks(below);
            for (glued, rendered) in line_marks(&with_marks_above(line, below)).iter().filter(|mark| !own.contains(mark)) {
                rewrite(&mut hit.rows, glued, rendered, below);
            }
        }
    }
    hits
}

#[cfg(test)]
#[path = "footnote_marks_tests.rs"]
mod tests;
