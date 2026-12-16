// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Row and column model for dot-leader statistical tables.
//!
//! A statistical table in a government or financial report runs each row
//! label out in a dot leader ("World total .........") up to the first of many
//! right-aligned value columns. The leader ends a word space before the first
//! value, far closer than any column gutter, so the generic ruler scan reads
//! label, leader and first value as one cell. Here a row is read the way the
//! layout means it: the leader is the separator, never content — the label is
//! everything before it, the values everything after it.
//!
//! Columns are recovered from the values' own extents: right-aligned values of
//! one column overlap horizontally on every row while two columns never do, so
//! the union of overlapping value intervals is exactly one column. A `-`
//! placeholder lies inside its column's extent and lands in place.

use super::leader_dates::{is_text_cell, join_date_cells, TextColumn};
use super::rulers::{line_words, WordTok};
use crate::layout::glyph_stream::Span;

/// A leader is a run of at least this many dot glyphs.
pub(super) const MIN_LEADER_DOTS: usize = 4;
/// An ellipsis glyph counts as this many dots.
const ELLIPSIS_DOTS: usize = 3;
/// Cell texts that stand for a missing value.
const PLACEHOLDERS: [&str; 10] = ["-", "\u{2013}", "\u{2014}", "--", "NA", "N/A", "n/a", "(NA)", "(s)", "W"];
/// Statistical-agency cell symbols standing in for a value: `S` does not meet
/// publication standards, `X` not applicable, `Z` rounds to zero, `D` withheld
/// (U.S. Census Bureau releases), bare or in parentheses, and `(*)` an
/// estimate not available for the row (advance retail-trade releases). Only after a dot
/// leader and in a row with no second dotted run: a capital letter ending a
/// line elsewhere is a word ("Appendix D"), and a second dotted run after a
/// value starts the row of a table beside it ("1947 .... 15.1 X 1986 ....").
const STAT_SYMBOLS: [&str; 9] = ["S", "X", "Z", "D", "(S)", "(X)", "(Z)", "(D)", "(*)"];
/// Currency signs a producer may draw as their own token before a value.
const CURRENCY_SIGNS: [&str; 3] = ["$", "\u{20ac}", "\u{a3}"];
/// Characters a numeric value may carry besides its digits (`*` marks a
/// suppressed or combined figure, "**761").
const VALUE_PUNCT: &str = ".,%()+-\u{2212}\u{2013}$\u{20ac}\u{a3}* \u{b1}";
/// The plus-minus sign of a margin of error ("± 3.6"), which a producer may
/// draw as its own token before the value, like a currency sign.
const MARGIN_SIGN: &str = "\u{b1}";
/// A footnote mark is raised at least this many em above the row's baseline.
const RAISED_MARK_EM: f64 = 0.25;
/// A dotted placeholder filling a value cell holds at least this many dots.
const MIN_FILL_DOTS: usize = 2;
/// A line number (the row's reference number before its label) has at most
/// this many digits.
const MAX_LINE_NUMBER_DIGITS: usize = 4;
/// A leading value column of a dense table is a column only when at least
/// this share of its anchor rows put a value in it; below that it is a
/// footnote mark or a number inside a few labels.
const MIN_LEAD_COLUMN_SUPPORT: f64 = 0.5;
/// A raised footnote mark (or a list of them, "2,3") set on a line of its
/// own holds at most this many characters.
const MAX_MARK_CHARS: usize = 5;
/// A lettered mark ("r", "p") holds at most this many characters; longer
/// letter runs are words.
const MAX_LETTER_MARK_CHARS: usize = 2;
/// Characters a footnote mark list may hold besides letters and digits.
const MARK_SEPARATORS: &str = ",*";
/// A raised footnote mark is set smaller than this fraction of the row text
/// around it.
const MARK_SIZE_FRAC: f64 = 0.85;
/// A line number is set off from its label by at least this many em: wider
/// than a word space, so a label that merely starts with a number ("2023
/// revenue") keeps it.
const LINE_NUMBER_GAP_EM: f64 = 0.45;
/// A classification code (NAICS, SIC, HS) holds at most this many digits.
const MAX_CODE_DIGITS: usize = 6;
/// Separator between the codes of a code list ("4411, 4412"); a comma
/// without the space is a thousands separator.
const CODE_LIST_SEP: &str = ", ";
/// The ellipsis glyph: three leader dots in one character.
const ELLIPSIS: char = '\u{2026}';

/// One visual line read as a statistical-table row.
#[derive(Debug, Clone)]
pub(super) struct LeaderRow {
    /// Label text with the leader removed (empty when the line has none).
    pub(super) label: String,
    /// Left edge of the label (`INFINITY` without a label).
    pub(super) label_x0: f64,
    /// Right edge of the label (`NEG_INFINITY` without a label).
    pub(super) label_x1: f64,
    /// Whether a dot leader separates the label from the values.
    pub(super) leader: bool,
    /// Value tokens, left to right.
    pub(super) values: Vec<WordTok>,
    /// Word count of the line, leader excluded.
    pub(super) words: usize,
    /// Dotted placeholders standing in value cells after the leader.
    pub(super) fills: usize,
    /// The label's leading line number, when it is set off from the rest.
    pub(super) number: Option<LineNumber>,
    /// The label's leading classification code, when it is set off from the
    /// rest ([`LeaderRow::reference`] prefers a line number).
    pub(super) code: Option<LineNumber>,
}

/// A row's leading reference number, still part of [`LeaderRow::label`].
#[derive(Debug, Clone)]
pub(super) struct LineNumber {
    pub(super) text: String,
    /// Centre of the number.
    pub(super) center: f64,
    /// Left edge of the label text after the number.
    pub(super) rest_x0: f64,
}

/// One value column: the union of its values' horizontal extents.
#[derive(Debug, Clone, Copy)]
pub(super) struct ValueColumn {
    pub(super) x0: f64,
    pub(super) x1: f64,
}

impl LeaderRow {
    /// The row's reference set off before its label: a line number, else a
    /// classification code.
    pub(super) fn reference(&self) -> Option<&LineNumber> {
        self.number.as_ref().or(self.code.as_ref())
    }
}

impl ValueColumn {
    pub(super) fn center(&self) -> f64 {
        0.5 * (self.x0 + self.x1)
    }
}

pub(crate) fn is_dot(c: char) -> bool {
    matches!(c, '.' | '\u{b7}' | '\u{2026}' | '\u{2219}')
}

/// Byte range of the first dot leader in `text`: a run of dots (spaces
/// between them allowed) holding at least [`MIN_LEADER_DOTS`] dots. A decimal
/// point or an abbreviation's period never qualifies.
pub(crate) fn leader_run(text: &str) -> Option<(usize, usize)> {
    let mut run: Option<(usize, usize, usize)> = None; // (start, end, dots)
    for (i, c) in text.char_indices() {
        if is_dot(c) {
            let weight = if c == ELLIPSIS { ELLIPSIS_DOTS } else { 1 };
            let (start, _, dots) = run.unwrap_or((i, i, 0));
            run = Some((start, i + c.len_utf8(), dots + weight));
        } else if c != ' ' || run.is_none() {
            match run.take() {
                Some((s, e, dots)) if dots >= MIN_LEADER_DOTS => return Some((s, e)),
                _ => {}
            }
        }
    }
    run.filter(|r| r.2 >= MIN_LEADER_DOTS).map(|(s, e, _)| (s, e))
}

/// Whether `text` is a value cell: a number (digits with numeric
/// punctuation, sign, currency or percent) or a missing-value placeholder.
pub(super) fn is_value_text(text: &str) -> bool {
    let t = text.trim();
    PLACEHOLDERS.contains(&t)
        || (t.chars().any(|c| c.is_ascii_digit())
            && t.chars().all(|c| c.is_ascii_digit() || VALUE_PUNCT.contains(c)))
}

/// Relative advance of a narrow glyph (dot, comma, space) against a digit or
/// letter: in proportional and tabular-figure fonts alike a period is about
/// half a digit wide.
const NARROW_GLYPH_WEIGHT: f64 = 0.5;

/// Estimated relative advance of `c`.
fn glyph_weight(c: char) -> f64 {
    if is_dot(c) || matches!(c, ',' | ' ' | '\'') {
        NARROW_GLYPH_WEIGHT
    } else {
        1.0
    }
}

/// Share of token `text`'s width taken by `part`, by estimated advances.
fn width_share(part: &str, text: &str) -> f64 {
    let total: f64 = text.chars().map(glyph_weight).sum();
    if total <= 0.0 {
        return 0.0;
    }
    part.chars().map(glyph_weight).sum::<f64>() / total
}

/// The part of token `w` after byte `from` as its own token. Its right edge is
/// the token's; its start is estimated from its share of the token's advance
/// (a leader's dots are narrower than the value's digits).
fn tail_token(w: &WordTok, from: usize) -> WordTok {
    let tail = w.text[from..].trim();
    let share = width_share(&w.text[from..], &w.text);
    WordTok { text: tail.to_string(), x0: w.x1 - share * (w.x1 - w.x0), x1: w.x1 }
}

/// Right edge of the head of token `w` ending at byte `to`, estimated from its
/// share of the token's advance.
fn head_right(w: &WordTok, to: usize) -> f64 {
    w.x0 + width_share(&w.text[..to], &w.text) * (w.x1 - w.x0)
}

/// `words` with every lone currency sign joined to the value token after it
/// ("$" "1,234" -> "$ 1,234"), so a statement's first and total rows read as
/// values like the rows between them.
fn join_currency_signs(words: Vec<WordTok>) -> Vec<WordTok> {
    let mut out: Vec<WordTok> = Vec::with_capacity(words.len());
    for w in words {
        match out.last_mut() {
            Some(prev)
                if (CURRENCY_SIGNS.contains(&prev.text.trim()) || prev.text.trim() == MARGIN_SIGN)
                    && is_value_text(&w.text) =>
            {
                prev.text = format!("{} {}", prev.text.trim(), w.text.trim());
                prev.x1 = w.x1;
            }
            _ => out.push(w),
        }
    }
    out
}

/// Whether `line` holds nothing but a raised footnote mark set smaller than
/// row text of size `row_size` (a superscript the line builder left on a
/// visual line of its own between two rows).
pub(super) fn is_mark_line(line: &[Span], row_size: f64) -> bool {
    let text: String = line.iter().map(|s| s.text.as_str()).collect::<String>();
    let marks: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let size = line.iter().map(|s| s.size).fold(0.0, f64::max);
    let mark_chars = marks.iter().all(|&c| c.is_alphanumeric() || MARK_SEPARATORS.contains(c));
    let max_chars = if marks.iter().any(|c| c.is_alphabetic()) { MAX_LETTER_MARK_CHARS } else { MAX_MARK_CHARS };
    !marks.is_empty() && marks.len() <= max_chars && mark_chars && size < MARK_SIZE_FRAC * row_size
}

/// Whether `text` is a dotted placeholder (a run of dots and nothing else).
pub(super) fn is_fill(text: &str) -> bool {
    let t = text.trim();
    t.chars().filter(|&c| is_dot(c)).count() >= MIN_FILL_DOTS && t.chars().all(|c| is_dot(c) || c == ' ')
}

/// Whether `text` reads as a line number: a short run of digits.
pub(super) fn is_line_number_text(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && t.len() <= MAX_LINE_NUMBER_DIGITS && t.chars().all(|c| c.is_ascii_digit())
}

/// The leading line number of label words `label`: a short integer set off
/// from the next word by more than a word space.
fn line_number(label: &[WordTok], size: f64) -> Option<LineNumber> {
    let (first, next) = (label.first()?, label.get(1)?);
    let t = first.text.trim();
    (is_line_number_text(t) && next.x0 - first.x1 >= LINE_NUMBER_GAP_EM * size).then(|| LineNumber {
        text: t.to_string(),
        center: 0.5 * (first.x0 + first.x1),
        rest_x0: next.x0,
    })
}

/// Whether `text` reads as a classification code or a list of them: groups
/// of at most [`MAX_CODE_DIGITS`] digits, joined by [`CODE_LIST_SEP`].
fn is_code_text(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && t.split(CODE_LIST_SEP).all(|g| !g.is_empty() && g.len() <= MAX_CODE_DIGITS && g.chars().all(|c| c.is_ascii_digit()))
}

/// The leading classification code of label words `label`: one or more
/// words of digits that read as a code (list), set off from the next word
/// by more than a word space. At most one run length reads as a code: a
/// single code is one word without a comma, a list ends every word but the
/// last in one.
fn row_code(label: &[WordTok], size: f64) -> Option<LineNumber> {
    let code_chars = |w: &WordTok| w.text.chars().all(|c| c.is_ascii_digit() || c == ',' || c == ' ');
    let run = label.iter().take_while(|w| code_chars(w)).count().min(label.len().saturating_sub(1));
    (1..=run).find_map(|n| {
        let text = label[..n].iter().map(|w| w.text.trim()).collect::<Vec<_>>().join(" ");
        let (first, last, next) = (&label[0], &label[n - 1], &label[n]);
        (is_code_text(&text) && next.x0 - last.x1 >= LINE_NUMBER_GAP_EM * size)
            .then(|| LineNumber { text, center: 0.5 * (first.x0 + last.x1), rest_x0: next.x0 })
    })
}

/// `label` without leader residue at its end: a dot run too short for a
/// leader set off by a space ("dealers .") or holding an ellipsis glyph
/// ("parts\u{2026}"). A closing abbreviation period ("Expend.") stays, and so
/// does a label of residue only.
fn without_dot_tail(label: &str) -> &str {
    let stem = label.trim_end_matches(|c: char| is_dot(c) || c == ' ');
    let tail = &label[stem.len()..];
    let residue = tail.starts_with(' ') || tail.contains(ELLIPSIS);
    if residue && !stem.is_empty() { stem } else { label }
}

/// Whether word `w` of `line` is set above the line's baseline (the median
/// glyph baseline) by a footnote mark's raise.
fn is_raised(line: &[Span], w: &WordTok) -> bool {
    let mut ys: Vec<f64> = line.iter().filter(|s| !s.text.trim().is_empty()).map(|s| s.y).collect();
    if ys.is_empty() {
        return false;
    }
    ys.sort_by(|a, b| a.total_cmp(b));
    let baseline = ys[ys.len() / 2];
    let size = line.iter().map(|s| s.size).fold(0.0, f64::max);
    let mut glyphs = line.iter().filter(|s| !s.text.trim().is_empty() && s.x >= w.x0 && s.x < w.x1).peekable();
    glyphs.peek().is_some() && glyphs.all(|s| s.y - baseline >= RAISED_MARK_EM * size)
}

/// Read `line` as a statistical-table row. With a dot leader, the label is
/// what precedes it and every token after it must be a value; without one,
/// the values are the line's trailing run of value tokens. `None` for an
/// empty line or a leader followed by anything but values.
pub(super) fn parse_leader_row(line: &[Span]) -> Option<LeaderRow> {
    parse_leader_row_in(line, &[])
}

/// [`parse_leader_row`] in a table with text columns `texts`: short
/// text standing in one of them is a cell like a value.
pub(super) fn parse_leader_row_in(line: &[Span], texts: &[TextColumn]) -> Option<LeaderRow> {
    let words = join_currency_signs(line_words(line));
    if words.is_empty() {
        return None;
    }
    // A run of dots after a value (other placeholders between them allowed)
    // fills an empty value cell, not a leader: a leader follows label text,
    // a raised footnote mark on the label included ("Average RSE (%)¹ . . .").
    let after_value = |k: usize| {
        words[..k]
            .iter()
            .rev()
            .find(|w| !is_fill(&w.text))
            .is_some_and(|w| is_value_text(&w.text) && !is_raised(line, w))
    };
    let leader_at = (0..words.len()).find(|&k| leader_run(&words[k].text).is_some() && !(is_fill(&words[k].text) && after_value(k)));
    let fills;
    let (mut label_words, values, leader) = match leader_at {
        Some(k) => {
            let w = &words[k];
            let (s, e) = leader_run(&w.text)?;
            let mut label: Vec<WordTok> = words[..k].to_vec();
            let head = w.text[..s].trim();
            if !head.is_empty() {
                label.push(WordTok { text: head.to_string(), x0: w.x0, x1: head_right(w, s) });
            }
            let mut values = Vec::new();
            if !w.text[e..].trim().is_empty() {
                values.push(tail_token(w, e));
            }
            values.extend(words[k + 1..].iter().cloned());
            // Dotted placeholders in later value cells are empty cells.
            let before = values.len();
            values.retain(|v| !is_fill(&v.text));
            fills = before - values.len();
            (label, join_date_cells(values, texts), true)
        }
        None => {
            let split = words.iter().rposition(|w| !is_value_text(&w.text) && !is_fill(&w.text) && !is_text_cell(w, texts)).map_or(0, |i| i + 1);
            let values: Vec<WordTok> = words[split..].iter().filter(|w| !is_fill(&w.text)).cloned().collect();
            fills = words.len() - split - values.len();
            (words[..split].to_vec(), join_date_cells(values, texts), false)
        }
    };
    // A second dotted run among the values, bare or after a number, starts the
    // row of a table set beside this one; a symbol there is not this row's.
    let single_leader = fills == 0 && values.iter().all(|v| leader_run(&v.text).is_none());
    // Without a leader the values are a trailing run of value tokens, so a
    // symbol is only ever read here after a leader.
    let symbol = |v: &WordTok| single_leader && STAT_SYMBOLS.contains(&v.text.trim());
    // (Without a leader, a dotted run before the figures is this row's own.)
    let text = |v: &WordTok| (single_leader || !leader) && is_text_cell(v, texts);
    if !values.iter().all(|v| is_value_text(&v.text) || symbol(v) || text(v)) {
        return None;
    }
    label_words.retain(|w| !w.text.trim().is_empty());
    // A leader too short to count as one ("Cost of coal ." before the values)
    // is a standalone run of dots: never label text.
    while label_words.len() > 1 && label_words.last().is_some_and(|w| w.text.chars().all(is_dot)) {
        label_words.pop();
    }
    let label = label_words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let label = without_dot_tail(&label).to_string();
    let label_x0 = label_words.iter().map(|w| w.x0).fold(f64::INFINITY, f64::min);
    let label_x1 = label_words.iter().map(|w| w.x1).fold(f64::NEG_INFINITY, f64::max);
    let words = label_words.len() + values.len();
    let size = line.iter().map(|s| s.size).fold(0.0, f64::max);
    let number = line_number(&label_words, size);
    let code = row_code(&label_words, size);
    Some(LeaderRow { label, label_x0, label_x1, leader, values, words, fills, number, code })
}

/// Value columns of `rows`: overlapping value extents merged left to right.
pub(super) fn value_columns<'a>(rows: impl Iterator<Item = &'a LeaderRow>) -> Vec<ValueColumn> {
    let mut spans: Vec<(f64, f64)> = rows.flat_map(|r| r.values.iter().map(|v| (v.x0, v.x1))).collect();
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut cols: Vec<ValueColumn> = Vec::new();
    for (x0, x1) in spans {
        match cols.last_mut() {
            Some(c) if x0 <= c.x1 => c.x1 = c.x1.max(x1),
            _ => cols.push(ValueColumn { x0, x1 }),
        }
    }
    cols
}

/// `row` with its first `k` values read as label text: a number inside a
/// label (a footnote mark, a year in a caption) is not a data cell.
pub(super) fn absorb_values(row: &LeaderRow, k: usize) -> LeaderRow {
    let k = k.min(row.values.len());
    let mut label = row.label.clone();
    for v in &row.values[..k] {
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(v.text.trim());
    }
    let label_x0 = row.values[..k].iter().map(|v| v.x0).fold(row.label_x0, f64::min);
    let label_x1 = row.values[..k].iter().map(|v| v.x1).fold(row.label_x1, f64::max);
    LeaderRow { label, label_x0, label_x1, values: row.values[k..].to_vec(), ..row.clone() }
}

/// Number of leading values of `row` lying wholly left of `value_left`.
pub(super) fn values_left_of(row: &LeaderRow, value_left: f64) -> usize {
    row.values.iter().take_while(|v| v.x1 < value_left).count()
}

/// Value columns of dense rows `rows`, without leading columns too few of the
/// rows fill ([`MIN_LEAD_COLUMN_SUPPORT`]).
pub(super) fn supported_columns(rows: &[&LeaderRow]) -> Vec<ValueColumn> {
    let mut cols = value_columns(rows.iter().copied());
    let need = MIN_LEAD_COLUMN_SUPPORT * rows.len() as f64;
    let support = |c: &ValueColumn| rows.iter().filter(|r| r.values.iter().any(|v| v.x1 > c.x0 && v.x0 < c.x1)).count() as f64;
    let lead = cols.iter().take_while(|c| support(c) < need).count();
    cols.drain(..lead);
    cols
}

/// Column of every value of `row`: the column its extent overlaps most.
/// `None` when a value overlaps no column or two values share one.
pub(super) fn assign_values(row: &LeaderRow, cols: &[ValueColumn]) -> Option<Vec<usize>> {
    let mut out: Vec<usize> = Vec::with_capacity(row.values.len());
    for v in &row.values {
        let (best, overlap) = cols
            .iter()
            .enumerate()
            .map(|(i, c)| (i, v.x1.min(c.x1) - v.x0.max(c.x0)))
            .fold((0, f64::NEG_INFINITY), |a, b| if b.1 > a.1 { b } else { a });
        if overlap <= 0.0 || out.contains(&best) {
            return None;
        }
        out.push(best);
    }
    Some(out)
}

#[cfg(test)]
#[path = "leader_rows_tests.rs"]
mod tests;
