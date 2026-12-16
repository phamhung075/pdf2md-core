// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column-sized word spacing (`Tw`).
//!
//! A run is one span placed at its first glyph, which is right while the
//! glyphs inside it stand where their widths put them. A `Tw` of several ems
//! moves everything after a space a column to the right: a statistics producer
//! draws a bold row's cell as `4.9951 Tw ( 589.2) Tj` starting left of the
//! previous cell's value, so the value read ahead of that cell
//! (`5891,281.7`). Such a run is cut after each space, so every word gets its
//! own position. Justification `Tw` stays well under an em and keeps its runs
//! whole.
//!
//! The cut is only needed where reading the run at its start puts it on top
//! of a cell drawn before it on the line. A survey table draws `( 13.1)` with
//! a column-sized `Tw` from the blank after the previous cell: read at its
//! start the cell already lands in its own column, and its glyph position
//! instead put the values under a title's unit, so the title became the
//! table's header row and its wide first cell merged two value columns. Such
//! a run stays whole. A run drawn at the pen where the text before it ends (a
//! contents line's page number after its leader, ` 9` with a wide `Tw`) is
//! cut: read at its start it is glued to the leader, at its glyph it lines
//! up with the other page numbers.
//!
//! That choice is about the blank a run *starts* with. A stretched space with
//! ink on both sides (`(3.3 2.3) Tj`, as troff sets a row) is the gap between
//! two cells and is cut where the run ends in values; a label spread over its
//! column and a widely justified line of text (`opened in 1931 by`) stay
//! whole. Between plain values the gap may be narrower:
//! a dense index table sets its columns 0.3 em apart.

use super::*;

/// Word spacing, in ems of the font, at or above which the words of a run
/// stand apart by a column: cut the run after its spaces.
const COLUMN_WORD_SPACING_EM: f64 = 1.0;

/// The same limit inside a row of plain values, which is no justified line.
const VALUE_WORD_SPACING_EM: f64 = 0.25;

/// Byte lengths of the pieces of a run whose `Tw` is column-sized: each piece
/// ends after a space that is followed by a non-space code. `None` for an
/// ordinary `Tw` or a run with no such space. `font_em` is the font size in
/// text space units (`Tf` size times the font's em scale), `hz` the `Tz`
/// factor.
///
/// Between two values the spacing may be as small as [`VALUE_WORD_SPACING_EM`].
pub(super) fn wide_word_spaced_pieces(
    codec: &Codec,
    bytes: &[u8],
    tw: f64,
    hz: f64,
    font_em: f64,
) -> Option<Vec<usize>> {
    if font_em <= 0.0 || tw * hz < VALUE_WORD_SPACING_EM * font_em {
        return None;
    }
    if !is_column_spacing(tw, hz, font_em) && !is_row_of_values(codec, bytes) {
        return None;
    }
    let codes = codec.code_spaces(bytes);
    let mut pieces = Vec::new();
    let mut cur = 0usize;
    for (i, &(len, is_space)) in codes.iter().enumerate() {
        cur += len;
        let next_ink = codes.get(i + 1).is_some_and(|&(_, s)| !s);
        if is_space && next_ink {
            pieces.push(cur);
            cur = 0;
        }
    }
    if pieces.is_empty() {
        return None;
    }
    if cur > 0 {
        pieces.push(cur);
    }
    Some(pieces)
}

/// Whether the spacing alone is column-sized.
pub(super) fn is_column_spacing(tw: f64, hz: f64, font_em: f64) -> bool {
    tw * hz >= COLUMN_WORD_SPACING_EM * font_em
}

/// A baseline rising or falling by at most this much per unit is level.
pub(super) const LEVEL_SLOPE: f64 = 0.02;

/// Whether a run is a row of plain values: at least two words, all numbers, one
/// or more with a decimal mark (`2031 130.8 -1.2`). Runs of whole numbers stay
/// out: phone and account numbers are grouped by spaces. Two times or two
/// coordinates (`12.30 14.45`) read the same and are cut.
fn is_row_of_values(codec: &Codec, bytes: &[u8]) -> bool {
    let text = decoded(codec, bytes);
    let mut words = text.split_whitespace().map(unsigned);
    words.clone().count() > 1 && words.clone().any(|w| w.contains(['.', ','])) && words.all(is_number)
}

/// Digits with at most one decimal mark after correct thousands groups: a date
/// or a section number (`12.05.2031`, `3.1.2`) is none, nor is a number that
/// ends a clause (`2030,`).
fn is_number(word: &str) -> bool {
    let groups: Vec<&str> = word.split(['.', ',']).collect();
    let digits = |g: &&str| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit());
    let inner = groups.len().saturating_sub(1).max(1);
    let opens_with_mark = groups.len() == 2 && groups[0].is_empty() && digits(&groups[1]);
    opens_with_mark || (groups.iter().all(digits) && groups[1..inner].iter().all(|g| g.len() == 3))
}

fn decoded(codec: &Codec, bytes: &[u8]) -> String {
    let mut text = String::new();
    codec.decode_raw(bytes, &mut text);
    text
}

fn unsigned(word: &str) -> &str {
    word.trim_start_matches(['-', '+', '\u{2212}', '\u{2013}'])
}

/// Whether the space between two words may separate thousands (`12 345,6`): up
/// to three digits, then a group of exactly three.
fn is_thousands_space(before: &str, after: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let before = unsigned(before.trim());
    let group = after.trim().split(['.', ',']).next().unwrap_or("");
    digits(before) && before.len() <= 3 && digits(group) && group.len() == 3
}

/// Join neighbouring pieces where `joins(before, after)` holds.
fn join_where(codec: &Codec, bytes: &[u8], pieces: &[usize], joins: impl Fn(&str, &str) -> bool) -> Vec<usize> {
    let mut joined: Vec<usize> = Vec::with_capacity(pieces.len());
    let (mut at, mut previous) = (0usize, String::new());
    for &len in pieces {
        let word = decoded(codec, &bytes[at..at + len]);
        match joined.last_mut() {
            Some(last) if joins(&previous, &word) => *last += len,
            _ => joined.push(len),
        }
        at += len;
        previous = word;
    }
    joined
}

/// The pieces to place one by one, or `None` to keep the run whole.
///
/// A run with column-sized spacing that starts on earlier ink (`on_ink`) is cut
/// at every blank. Any other run is cut only where it reads as a table row:
/// `level` text (drawn left to right on a level baseline) in one-byte codes,
/// the only ones `Tw` applies to, that ends in a row of values. It is cut
/// before each of them; a blank it opens with stays with its first word.
pub(super) fn pieces_to_place(codec: &Codec, bytes: &[u8], pieces: Vec<usize>, on_ink: bool, level: bool, gap_em: f64) -> Option<Vec<usize>> {
    if on_ink {
        return Some(pieces);
    }
    if !level || codec.code_spaces(bytes).iter().any(|&(len, is_space)| is_space && len > 1) {
        return None;
    }
    let joins = |a: &str, b: &str| gap_em <= MAX_THOUSANDS_SPACING_EM && is_thousands_space(a, b);
    let pieces = join_where(codec, bytes, &pieces, joins);
    let mut at = 0;
    let words: Vec<String> = pieces
        .iter()
        .map(|&len| {
            at += len;
            decoded(codec, &bytes[at - len..at]).trim().to_string()
        })
        .collect();
    let first = words.iter().rposition(|w| !is_value(w)).map_or(0, |i| i + 1);
    let values = &words[first..];
    let labelled = words[..first].iter().any(|w| !w.is_empty());
    if values.len() < if labelled { MIN_LABELLED_VALUES } else { MIN_ROW_VALUES } || !values.iter().any(|w| w.contains(['.', ',']) && w.contains(|c: char| c.is_ascii_digit())) {
        return None;
    }
    // The label, or the blank the run opens with, is one piece.
    let label: usize = pieces[..first].iter().sum();
    let mut cut = pieces[first..].to_vec();
    if first > 0 && words[..first].iter().all(|w| w.is_empty()) {
        cut[0] += label;
    } else if first > 0 {
        cut.insert(0, label);
    }
    (cut.len() > 1).then_some(cut)
}

/// A run reads as a table row when it ends in at least this many values, one
/// or more with a decimal mark: "opened in 1931" and "rose to 4.1" do not.
const MIN_ROW_VALUES: usize = 2;
/// After a label it takes one more: running text may quote two figures.
const MIN_LABELLED_VALUES: usize = 3;
/// No thousands space is stretched beyond this many em.
const MAX_THOUSANDS_SPACING_EM: f64 = 2.0;

/// Whether a word is a cell value: a number, its thousands groups and table
/// marks included (`(2.5)`, `2.5a`, `2.5*`, `$2.50`, `2.5%`), or the mark of
/// an empty cell.
fn is_value(word: &str) -> bool {
    if matches!(word, "-" | "\u{2013}" | "\u{2212}" | ".." | "..." | "n/a" | "(NA)") {
        return true;
    }
    let bare = word.strip_prefix('(').and_then(|w| w.strip_suffix(')')).unwrap_or(word);
    let bare = unsigned(unsigned(bare).trim_start_matches(['$', '\u{20ac}', '\u{a3}']));
    let bare = bare.strip_suffix(|c: char| c.is_ascii_lowercase() || matches!(c, '*' | '%')).unwrap_or(bare);
    bare.split(' ').all(is_number)
}

/// How many spans back, in drawing order, to look for a cell the run starts
/// on: a row's earlier cells are drawn just before it.
pub(super) const LOOKBACK_SPANS: usize = 16;
/// Baselines closer than this share a line, in ems of the earlier span.
const SAME_BASELINE_EM: f64 = 0.3;

/// Slack, in ems of the earlier span, for a run that starts at the pen where
/// that span's text ends (rounding of the text matrix).
const PEN_END_SLACK_EM: f64 = 0.05;

/// Whether a run that starts at `start` and whose first word stands at
/// `ink_x` starts within a span drawn shortly before it on the same baseline
/// (on its ink, or at the pen where its text and spacing end), left of where
/// that word lands: read at its start, the run would sort ahead of, into or
/// against that span.
pub(super) fn starts_on_earlier_ink(spans: &[Span], start: (f64, f64), ink_x: f64) -> bool {
    spans.iter().rev().take(LOOKBACK_SPANS).any(|s| {
        (s.y - start.1).abs() <= SAME_BASELINE_EM * s.size
            && !s.text.trim().is_empty()
            && start.0 < s.x + s.advance.max(s.word_advance) + PEN_END_SLACK_EM * s.size
            && s.x < ink_x
    })
}

#[cfg(test)]
#[path = "word_spacing_tests.rs"]
mod word_spacing_tests;

#[cfg(test)]
#[path = "word_gap_tests.rs"]
mod word_gap_tests;
