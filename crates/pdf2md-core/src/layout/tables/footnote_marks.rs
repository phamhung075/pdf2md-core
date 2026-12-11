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
/// A marker and the glyph run before it are at most this far apart (em of the
/// label's font): the marker abuts the word it annotates.
const MAX_ABUT_GAP_EM: f64 = 0.3;
/// Non-digit footnote symbols.
const MARK_SYMBOLS: [char; 6] = ['*', '†', '‡', '§', '¶', '#'];
/// A stub year may carry a footnote marker (a series break noted on the year):
/// four digits within this range. Any other number before a raised digit
/// keeps the glued reading (an exponent or a value, not a note).
const MARKED_YEARS: std::ops::RangeInclusive<u32> = 1800..=2099;
const YEAR_DIGITS: usize = 4;

fn is_year(word: &str) -> bool {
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
    symbols || letters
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
    let size = base.size.max(0.1);
    let rise = mark.y - base.y;
    let gap = mark.x0 - base.x1;
    is_mark_text(mark.text.trim())
        && mark.size <= MAX_MARK_SIZE_RATIO * size
        && (MIN_RISE_EM * size..=MAX_RISE_EM * size).contains(&rise)
        && (-MAX_ABUT_OVERLAP_EM * size..=MAX_ABUT_GAP_EM * size).contains(&gap)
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

/// `(glued, rendered)` for every footnote marker on `line`: the token the cell
/// builder produced (`loans1`) and its rendering (`loans$^{1}$`).
fn line_marks(line: &[Span]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, s) in line.iter().enumerate().skip(1) {
        let mark = s.text.trim();
        let label = &line[i - 1];
        let label_size = label.size.max(0.1);
        let rise = s.y - label.y;
        let raised = (MIN_RISE_EM * label_size..=MAX_RISE_EM * label_size).contains(&rise);
        if !is_mark_text(mark) || s.size > MAX_MARK_SIZE_RATIO * label_size || !raised {
            continue;
        }
        let Some(word) = base_word(line, i, label_size) else { continue };
        let script = LatexExpr::superscript(LatexExpr::text(""), LatexExpr::text(mark)).render_inline();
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

/// Byte offset of the first whole-token occurrence of `glued` in `cell`.
fn token_at(cell: &str, glued: &str) -> Option<usize> {
    cell.match_indices(glued)
        .map(|(at, _)| at)
        .find(|&at| boundary_before(cell, at) && boundary_after(cell, at + glued.len()))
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
    let mut best: Option<(usize, usize, usize, usize)> = None;
    for (r, row) in rows.iter().enumerate() {
        for (k, cell) in row.iter().enumerate() {
            let Some(at) = token_at(cell, glued) else { continue };
            let score = row_agreement(row, k, &line_words);
            if best.is_none_or(|(b, ..)| score > b) {
                best = Some((score, r, k, at));
            }
        }
    }
    if let Some((_, r, k, at)) = best {
        rows[r][k].replace_range(at..at + glued.len(), rendered);
    }
}

/// Render the footnote markers on every table's cells as `word$^{n}$`.
pub fn mark_cell_footnotes(lines: &[Vec<Span>], mut hits: Vec<TableHit>) -> Vec<TableHit> {
    for hit in &mut hits {
        let end = hit.end.min(lines.len().saturating_sub(1));
        for line in lines.iter().take(end + 1).skip(hit.start) {
            for (glued, rendered) in line_marks(line) {
                rewrite(&mut hit.rows, &glued, &rendered, line);
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(text: &str, x: f64, y: f64, size: f64) -> Span {
        let advance = 0.5 * size * text.chars().count() as f64;
        Span {
            text: text.to_string(),
            x,
            y,
            size,
            advance,
            word_advance: advance,
            is_bold: false,
            is_italic: false,
            is_underline: false,
            is_vertical: false,
        }
    }

    fn hit(rows: Vec<Vec<&str>>) -> TableHit {
        TableHit {
            start: 0,
            end: 0,
            rows: rows.into_iter().map(|r| r.into_iter().map(String::from).collect()).collect(),
            bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0),
        }
    }

    #[test]
    fn raised_small_digit_after_a_label_is_a_footnote() {
        let line = vec![sp("Placeholder loan", 100.0, 500.0, 8.0), sp("s", 164.0, 500.0, 8.0), sp("1", 168.0, 503.2, 6.0), sp("1,392", 300.0, 500.0, 8.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Placeholder loans1", "1,392"]])]);
        assert_eq!(out[0].rows[0], vec!["Placeholder loans$^{1}$", "1,392"]);
    }

    #[test]
    fn raised_digits_after_a_year_are_a_footnote() {
        let line = vec![sp("1995", 100.0, 500.0, 7.0), sp("10", 114.2, 502.6, 4.5), sp("16,240", 300.0, 500.0, 7.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["199510", "16,240"]])]);
        assert_eq!(out[0].rows[0], vec!["1995$^{10}$", "16,240"]);
    }

    #[test]
    fn marker_picks_the_row_its_line_reads_not_empty_cells() {
        let line = vec![sp("1999", 100.0, 500.0, 7.0), sp("9", 114.0, 502.6, 4.5), sp("1,000", 200.0, 500.0, 7.0), sp("4.5", 250.0, 500.0, 7.0)];
        let rows = vec![vec!["2021", "19999", "", "", ""], vec!["19999", "1,000", "4.5"]];
        let out = mark_cell_footnotes(&[line], vec![hit(rows)]);
        assert_eq!(out[0].rows[0][1], "19999");
        assert_eq!(out[0].rows[1][0], "1999$^{9}$");
    }

    #[test]
    fn marker_without_row_evidence_rewrites_the_first_occurrence() {
        let line = vec![sp("Placeholder loan", 100.0, 500.0, 8.0), sp("s", 164.0, 500.0, 8.0), sp("1", 168.0, 503.2, 6.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Placeholder loans1", "5"], vec!["Placeholder loans1", "6"]])]);
        assert_eq!(out[0].rows[0][0], "Placeholder loans$^{1}$");
        assert_eq!(out[0].rows[1][0], "Placeholder loans1");
    }

    #[test]
    fn raised_digit_after_a_non_year_number_is_not_a_footnote() {
        for base in ["1234", "2,500", "1799", "2100", "19950", "01995"] {
            let x1 = 100.0 + 3.5 * base.len() as f64;
            let line = vec![sp(base, 100.0, 500.0, 7.0), sp("2", x1, 502.6, 4.5)];
            let glued = format!("{base}2");
            let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
            assert_eq!(out[0].rows[0][0], glued, "rewrote {base}");
        }
    }

    #[test]
    fn baseline_digit_or_value_is_not_a_footnote() {
        for line in [
            vec![sp("Class", 100.0, 500.0, 8.0), sp("1", 120.0, 500.0, 8.0)],
            vec![sp("10", 100.0, 500.0, 8.0), sp("2", 108.0, 503.2, 6.0)],
            vec![sp("Class", 100.0, 500.0, 8.0), sp("1", 140.0, 503.2, 6.0)],
        ] {
            let glued: String = line.iter().map(|s| s.text.as_str()).collect();
            let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
            assert_eq!(out[0].rows[0][0], glued, "rewrote a non-marker");
        }
    }

    /// A release's revision letters (`r` revised, `p` preliminary) set small
    /// and raised on a month label, as on a statistical release's header row
    /// (label 8.97pt, letter 4.98pt, raised 3.81pt).
    fn month_with_letter(month: &str, letter: &str) -> Vec<Span> {
        let x1 = 100.0 + 4.485 * month.chars().count() as f64;
        vec![sp(month, 100.0, 500.0, 8.97), sp(letter, x1, 503.81, 4.98), sp("103.4", 200.0, 500.0, 8.97)]
    }

    #[test]
    fn raised_small_letter_after_a_label_is_a_mark() {
        for (month, letter) in [("May", "r"), ("June", "r"), ("Sept.", "r"), ("Oct.", "p")] {
            let glued = format!("{month}{letter}");
            let out = mark_cell_footnotes(&[month_with_letter(month, letter)], vec![hit(vec![vec![glued.as_str(), "103.4"]])]);
            assert_eq!(out[0].rows[0][0], format!("{month}$^{{{letter}}}$"), "{glued}");
        }
    }

    #[test]
    fn raised_small_letter_after_a_quarter_label_is_a_mark() {
        let out = mark_cell_footnotes(&[month_with_letter("Q2", "r")], vec![hit(vec![vec!["Q2r", "103.4"]])]);
        assert_eq!(out[0].rows[0][0], "Q2$^{r}$");
        // A raised digit on a label ending in a digit stays an exponent.
        let line = vec![sp("CO2", 100.0, 500.0, 8.0), sp("1", 112.0, 503.2, 6.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["CO21", "5"]])]);
        assert_eq!(out[0].rows[0][0], "CO21");
    }

    #[test]
    fn raised_small_letter_in_a_header_cell_is_a_mark() {
        let base = PlacedWord { text: "Aug.", x0: 100.0, x1: 117.9, y: 500.0, size: 8.97 };
        let mark = PlacedWord { text: "r", x0: 117.9, x1: 119.6, y: 503.81, size: 4.98 };
        assert!(is_raised_mark(&mark, &base));
        let upper = PlacedWord { text: "R", ..mark };
        assert!(!is_raised_mark(&upper, &base), "an upper-case letter is a word, not a mark");
    }

    #[test]
    fn letter_on_the_baseline_or_a_raised_letter_group_is_not_a_mark() {
        for line in [
            // Same size, same baseline: part of the word.
            vec![sp("Total", 100.0, 500.0, 8.0), sp("s", 120.0, 500.0, 8.0)],
            // A raised group of letters (an abbreviation's superscript tail).
            vec![sp("M", 100.0, 500.0, 8.0), sp("me", 104.0, 503.2, 5.0)],
            // An ordinal suffix on a number.
            vec![sp("1", 100.0, 500.0, 8.0), sp("st", 104.0, 503.2, 5.0)],
            vec![sp("21", 100.0, 500.0, 8.0), sp("r", 108.0, 503.2, 5.0)],
        ] {
            let glued: String = line.iter().map(|s| s.text.as_str()).collect();
            let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
            assert_eq!(out[0].rows[0][0], glued, "rewrote a non-marker");
        }
    }

    #[test]
    fn raised_digit_after_a_letter_abbreviation_is_a_footnote() {
        let line = vec![sp("Sept.", 100.0, 500.0, 8.0), sp("2", 120.0, 503.2, 6.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Sept.2", "5"]])]);
        assert_eq!(out[0].rows[0][0], "Sept.$^{2}$");
        let line = vec![sp("2.", 100.0, 500.0, 8.0), sp("5", 108.0, 503.2, 6.0)];
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["2.5", "5"]])]);
        assert_eq!(out[0].rows[0][0], "2.5", "a decimal is not a marked abbreviation");
    }
}
