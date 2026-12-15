// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Footnote letters on table values.
//!
//! Statistical annexes qualify a value with a small raised letter set right
//! after its digits (`1 990` + raised `b` for "asset/liability basis"). The
//! letter is part of the cell, but it is not part of the value's column edge:
//! a right-aligned value column ends on its digits, and the letter hangs past
//! that edge. Read as part of the word, every marked value ends a letter's
//! width right of its unmarked neighbours, the column has two right edges,
//! and the grid scanner splits it.
//!
//! [`is_value_mark`] recognises the letter so the word reader keeps the
//! value's end on its digits, and [`mark_value_footnotes`] renders it in the
//! cell as a plain marker (`1 990^b`) instead of glued to the digits.

use super::footnote_marks::{is_year, PlacedWord};
use super::rulers::TableHit;
use crate::layout::glyph_stream::Span;

/// A value marker is set at most this fraction of the value's font size.
const MAX_MARK_SIZE_RATIO: f64 = 0.85;
/// A marker's baseline sits between these multiples of the value's font size
/// above the value's baseline.
const MIN_RISE_EM: f64 = 0.12;
const MAX_RISE_EM: f64 = 0.8;
/// A marker starts within this many em (of the value's font) of the value's
/// end, either side: it abuts the digits it qualifies.
const MAX_ABUT_EM: f64 = 0.3;
/// The plain marker joining a value and its footnote letter in a cell.
pub(crate) const VALUE_MARK_JOIN: char = '^';

/// Is `mark` a footnote letter raised on the value `base`: one lowercase
/// letter, set smaller, its baseline raised by a fraction of an em, starting
/// where the value's last digit ends?
pub(super) fn is_value_mark(mark: &PlacedWord, base: &PlacedWord) -> bool {
    let size = base.size.max(0.1);
    let mut letters = mark.text.trim().chars();
    let one_letter = matches!((letters.next(), letters.next()), (Some(c), None) if c.is_ascii_lowercase());
    let after_digit = base.text.trim_end().chars().last().is_some_and(|c| c.is_ascii_digit());
    let rise = mark.y - base.y;
    let gap = mark.x0 - base.x1;
    one_letter
        && after_digit
        && mark.size <= MAX_MARK_SIZE_RATIO * size
        && (MIN_RISE_EM * size..=MAX_RISE_EM * size).contains(&rise)
        && (-MAX_ABUT_EM * size..=MAX_ABUT_EM * size).contains(&gap)
}

fn placed(s: &Span) -> PlacedWord<'_> {
    PlacedWord { text: s.text.as_str(), x0: s.x, x1: s.x + s.advance, y: s.y, size: s.size }
}

/// Is span `next` a footnote letter raised on span `prev`?
pub(crate) fn is_value_mark_span(prev: &Span, next: &Span) -> bool {
    is_value_mark(&placed(next), &placed(prev))
}

/// What keeps the number `next` off the digits of `prev` it abuts when it sits
/// on another baseline: the marker join when it is small and raised (a note
/// number on a value, `4` + `13`; an exponent, `10` + `-6`), a space otherwise
/// (a number of its own, set over the value). Read as part of the value it
/// would change the figure. `None` when the two are one number, and for a
/// year, whose note number [`super::footnote_marks`] renders.
pub(super) fn number_join(prev: &Span, next: &Span) -> Option<char> {
    let number = next.text.trim().trim_start_matches(['-', '\u{2212}', '\u{2013}']);
    let base = prev.text.trim_end().rsplit(char::is_whitespace).next().unwrap_or("");
    let size = prev.size.max(0.1);
    let (rise, gap) = (next.y - prev.y, next.x - prev.x - prev.advance);
    let figures = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) && base.chars().last().is_some_and(|c| c.is_ascii_digit());
    if !figures || is_year(base) || rise.abs() < MIN_RISE_EM * size || gap > MAX_ABUT_EM * size {
        return None;
    }
    let raised = next.size <= MAX_MARK_SIZE_RATIO * size && (0.0..=MAX_RISE_EM * size).contains(&rise) && gap >= -MAX_ABUT_EM * size;
    Some(if raised { VALUE_MARK_JOIN } else { ' ' })
}

/// `(glued, rendered)` for every value footnote letter on `line`: the token
/// the cell builder produced (`990b`) and its plain marking (`990^b`).
fn line_value_marks(line: &[Span]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, s) in line.iter().enumerate().skip(1) {
        if !is_value_mark_span(&line[i - 1], s) {
            continue;
        }
        let digits = line[i - 1].text.trim_end().rsplit(char::is_whitespace).next().unwrap_or("");
        let mark = s.text.trim();
        out.push((format!("{digits}{mark}"), format!("{digits}{VALUE_MARK_JOIN}{mark}")));
    }
    out
}

/// Is every word of `cell` a figure, its only letter a footnote mark (joined,
/// or still glued to the last digit)? A cell with a word in it is a label.
fn is_figures_only(cell: &str) -> bool {
    cell.split_whitespace().all(|w| {
        let w = w.split(VALUE_MARK_JOIN).next().unwrap_or("");
        let mut chars: Vec<char> = w.chars().collect();
        if chars.len() >= 2 && chars[chars.len() - 1].is_ascii_lowercase() && chars[chars.len() - 2].is_ascii_digit() {
            chars.pop();
        }
        !chars.into_iter().any(char::is_alphabetic)
    })
}

/// Rewrite the first whole-token occurrence of `glued` in a cell of figures.
/// A raised letter after a number in a label is an ordinal ("3e quartile",
/// "2e Chambre"), not a footnote on a value: such cells are left.
fn rewrite(rows: &mut [Vec<String>], glued: &str, rendered: &str) {
    for cell in rows.iter_mut().flatten() {
        let mut words: Vec<String> = cell.split(' ').map(str::to_string).collect();
        if let Some(w) = words.iter_mut().find(|w| w.as_str() == glued) {
            *w = rendered.to_string();
            let marked = words.join(" ");
            if is_figures_only(&marked) {
                *cell = marked;
                return;
            }
        }
    }
}

/// Mark the footnote letters on every table's values as `value^letter`.
pub fn mark_value_footnotes(lines: &[Vec<Span>], mut hits: Vec<TableHit>) -> Vec<TableHit> {
    for hit in &mut hits {
        let end = hit.end.min(lines.len().saturating_sub(1));
        for line in lines.iter().take(end + 1).skip(hit.start) {
            for (glued, rendered) in line_value_marks(line) {
                rewrite(&mut hit.rows, &glued, &rendered);
            }
        }
    }
    hits
}

#[cfg(test)]
#[path = "value_marks_tests.rs"]
mod tests;
