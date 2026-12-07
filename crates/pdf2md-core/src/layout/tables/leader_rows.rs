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

use super::rulers::{line_words, WordTok};
use crate::layout::glyph_stream::Span;

/// A leader is a run of at least this many dot glyphs.
pub(super) const MIN_LEADER_DOTS: usize = 4;
/// An ellipsis glyph counts as this many dots.
const ELLIPSIS_DOTS: usize = 3;
/// Cell texts that stand for a missing value.
const PLACEHOLDERS: [&str; 10] = ["-", "\u{2013}", "\u{2014}", "--", "NA", "N/A", "n/a", "(NA)", "(s)", "W"];
/// Currency signs a producer may draw as their own token before a value.
const CURRENCY_SIGNS: [&str; 3] = ["$", "\u{20ac}", "\u{a3}"];
/// Characters a numeric value may carry besides its digits.
const VALUE_PUNCT: &str = ".,%()+-\u{2212}\u{2013}$\u{20ac}\u{a3} ";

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
}

/// One value column: the union of its values' horizontal extents.
#[derive(Debug, Clone, Copy)]
pub(super) struct ValueColumn {
    pub(super) x0: f64,
    pub(super) x1: f64,
}

impl ValueColumn {
    pub(super) fn center(&self) -> f64 {
        0.5 * (self.x0 + self.x1)
    }
}

fn is_dot(c: char) -> bool {
    matches!(c, '.' | '\u{b7}' | '\u{2026}' | '\u{2219}')
}

/// Byte range of the first dot leader in `text`: a run of dots (spaces
/// between them allowed) holding at least [`MIN_LEADER_DOTS`] dots. A decimal
/// point or an abbreviation's period never qualifies.
pub(super) fn leader_run(text: &str) -> Option<(usize, usize)> {
    let mut run: Option<(usize, usize, usize)> = None; // (start, end, dots)
    for (i, c) in text.char_indices() {
        if is_dot(c) {
            let weight = if c == '\u{2026}' { ELLIPSIS_DOTS } else { 1 };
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
            Some(prev) if CURRENCY_SIGNS.contains(&prev.text.trim()) && is_value_text(&w.text) => {
                prev.text = format!("{} {}", prev.text.trim(), w.text.trim());
                prev.x1 = w.x1;
            }
            _ => out.push(w),
        }
    }
    out
}

/// Read `line` as a statistical-table row. With a dot leader, the label is
/// what precedes it and every token after it must be a value; without one,
/// the values are the line's trailing run of value tokens. `None` for an
/// empty line or a leader followed by anything but values.
pub(super) fn parse_leader_row(line: &[Span]) -> Option<LeaderRow> {
    let words = join_currency_signs(line_words(line));
    if words.is_empty() {
        return None;
    }
    let leader_at = words.iter().position(|w| leader_run(&w.text).is_some());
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
            (label, values, true)
        }
        None => {
            let split = words.iter().rposition(|w| !is_value_text(&w.text)).map_or(0, |i| i + 1);
            (words[..split].to_vec(), words[split..].to_vec(), false)
        }
    };
    if !values.iter().all(|v| is_value_text(&v.text)) {
        return None;
    }
    label_words.retain(|w| !w.text.trim().is_empty());
    // A leader too short to count as one ("Cost of coal ." before the values)
    // is a standalone run of dots: never label text.
    while label_words.len() > 1 && label_words.last().is_some_and(|w| w.text.chars().all(is_dot)) {
        label_words.pop();
    }
    let label = label_words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let label_x0 = label_words.iter().map(|w| w.x0).fold(f64::INFINITY, f64::min);
    let label_x1 = label_words.iter().map(|w| w.x1).fold(f64::NEG_INFINITY, f64::max);
    let words = label_words.len() + values.len();
    Some(LeaderRow { label, label_x0, label_x1, leader, values, words })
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
