// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What the content of one side of a side-by-side band reads as: table
//! values, or running prose.

use super::*;
use super::side_by_side::line_inks;

/// A side whose lines are at least this share bare numbers is the value
/// columns of a table whose labels sit on the other side.
const VALUE_SIDE_SHARE: f64 = 0.6;
/// A parenthesised flag of at most this many characters (`(p)`, `(e)`,
/// `(r)`) counts as part of a number.
const MAX_FLAG_CHARS: usize = 4;
/// A prose side averages at least this many alphabetic words per line ...
const PROSE_WORDS_PER_LINE: f64 = 4.0;
/// ... and at least this share of its lines are (nearly) full measure ...
const PROSE_FULL_LINE_SHARE: f64 = 0.6;
/// ... where "full" means at least this fraction of the side's width.
const PROSE_FULL_LINE_FRACTION: f64 = 0.75;

/// Whether a token is (part of) a statistical value: digits with separators
/// and signs, a missing-value mark (`…`, `///`, `-`, `n/a`), or a short flag.
pub(crate) fn is_value_token(t: &str) -> bool {
    let short = t.chars().count() <= MAX_FLAG_CHARS;
    let flag = short && t.starts_with('(') && t.ends_with(')');
    let missing = short && t.contains('/') && t.chars().all(|c| c.is_alphabetic() || c == '/');
    flag || missing
        || t.chars().all(|c| c.is_ascii_digit() || ",.%+-–−/…*()".contains(c) || c.is_whitespace())
}

/// Whether most of a side's lines hold nothing but values: the side is the
/// value columns of one table (its labels are on the other side), however its
/// wrapped labels shift the rows' baselines.
pub(super) fn is_value_side(rows: &[Vec<Span>]) -> bool {
    let numeric = rows
        .iter()
        .filter(|r| {
            let text: String = r.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
            text.split_whitespace().all(is_value_token)
        })
        .count();
    numeric as f64 >= VALUE_SIDE_SHARE * rows.len() as f64
}

/// Whether a side reads as running prose: wordy lines, most of them filling
/// the side's measure (a column of text cells is short and ragged).
pub(crate) fn is_prose(rows: &[Vec<Span>]) -> bool {
    let extents: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|r| {
            let e = line_inks(r);
            let a = e.iter().map(|v| v.0).fold(f64::INFINITY, f64::min);
            let b = e.iter().map(|v| v.1).fold(f64::NEG_INFINITY, f64::max);
            (b > a).then_some((a, b))
        })
        .collect();
    if extents.is_empty() {
        return false;
    }
    let lo = extents.iter().map(|e| e.0).fold(f64::INFINITY, f64::min);
    let hi = extents.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
    let full = extents.iter().filter(|e| e.1 - e.0 >= PROSE_FULL_LINE_FRACTION * (hi - lo)).count();
    // Words of each line counted run by run and across the line's word gaps,
    // whichever reads more: a line cut into runs at kerning points mid-word
    // keeps the run count it always had, and a line drawn glyph by glyph
    // (single letters, no word in any run) is counted by its word gaps.
    let words: usize = rows.iter().map(|r| prose_words(&run_text(r)).max(prose_words(&line_words(r)))).sum();
    words as f64 / rows.len() as f64 >= PROSE_WORDS_PER_LINE
        && full as f64 >= PROSE_FULL_LINE_SHARE * extents.len() as f64
}

/// Words of at least two letters.
fn prose_words(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 2).count()
}

/// A line's runs, each read as its own words.
fn run_text(line: &[Span]) -> String {
    line.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// A line's text with a space only where its runs leave a word gap: a
/// producer that kerns a justified line glyph by glyph draws each glyph as a
/// run of its own, and a space between every run would read each word as a
/// string of letters (no word of prose at all).
fn line_words(line: &[Span]) -> String {
    let mut order: Vec<&Span> = line.iter().collect();
    order.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = String::new();
    let mut end: Option<f64> = None;
    for s in order {
        if end.is_some_and(|e| s.x - e > WORD_GAP_EM * s.size) {
            out.push(' ');
        }
        out.push_str(&s.text);
        end = Some(s.x + s.word_advance);
    }
    out
}
