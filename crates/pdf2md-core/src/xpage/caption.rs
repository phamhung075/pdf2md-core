// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Table captions above a page's tables, read as table identifiers.
//!
//! A statistical report prints one captioned table per page, all under the
//! same period header; a caption naming another table above the next page's
//! first table means a new table starts there. A continuation page, though,
//! usually shortens its caption ("Table 4 (continued)", "Table 4—Continued"),
//! so captions are compared by the identifier after "Table" ("4", "3c",
//! "a-4"), never by their full text.

use super::continuation::is_cue_word;

/// The word a table caption opens with.
const CAPTION_WORD: &str = "table";
/// The word a figure caption opens with (a chart read as a table sits under
/// it).
const FIGURE_WORD: &str = "figure";
/// The word an exhibit caption opens with: a statistical release numbering
/// its tables as exhibits ("Exhibit 2. U.S. Trade ..."). Its identifier keeps
/// the word, so "Exhibit 2" never reads as the same table as "Table 2".
const EXHIBIT_WORD: &str = "exhibit";
/// Words that may qualify the caption word ("Appendix Table A.").
const CAPTION_QUALIFIERS: [&str; 4] = ["appendix", "annex", "supplementary", "supplemental"];
/// Punctuation that may follow the identifier ("Table 3c.", "Table A-4:").
const ID_TRAILING_PUNCT: [char; 4] = ['.', ':', ',', ';'];
/// Dashes that glue a continuation marker to the identifier ("4—Continued").
const ID_DASHES: [char; 2] = ['\u{2014}', '\u{2013}'];
/// The one continuation cue that marks a caption unbracketed ("Table 4
/// continued"); any other cue word marks it only in brackets ("Table 4
/// (Concluded)"), since an unbracketed verb reads as prose ("Table 4
/// continues ...").
const BARE_CONTINUED: &str = "continued";
/// Brackets around a continuation cue after the identifier, and the
/// abbreviation point inside them ("(cont.)").
const CUE_BRACKETS: (char, char) = ('(', ')');
const ABBREVIATION_POINT: char = '.';
/// Markdown emphasis and heading characters around a caption line.
const MARKUP: [char; 4] = ['#', '*', '_', ' '];

/// Table identifier named by `line` when it is a table caption, lower-cased.
///
/// A heading or bold line opening with "Table <id>" is a caption. A plain line
/// is one only when the identifier stands alone, ends in caption punctuation
/// ("Table 3c. World ..."), or is followed by a continuation marker, so a
/// sentence such as "Table 4 shows ..." is not read as a caption. The caption
/// word may follow a qualifier ("Appendix Table A."), and an identifier is a
/// number or a single letter ("A").
pub(crate) fn caption_id(line: &str) -> Option<String> {
    word_caption_id(line, CAPTION_WORD)
}

/// Figure identifier named by `line` when it is a figure caption ("Figure
/// 4."), read like a table caption's.
pub(super) fn figure_id(line: &str) -> Option<String> {
    word_caption_id(line, FIGURE_WORD)
}

/// Identifier named by `line` when it is a caption opening with `word`.
fn word_caption_id(line: &str, word: &str) -> Option<String> {
    let trimmed = line.trim();
    let styled = trimmed.starts_with('#') || trimmed.starts_with("**") || trimmed.starts_with("__");
    let t = trimmed.trim_matches(MARKUP).to_lowercase();
    let mut words = t.split_whitespace().peekable();
    if words.peek().is_some_and(|w| CAPTION_QUALIFIERS.contains(w)) {
        words.next();
    }
    if words.next()? != word {
        return None;
    }
    let raw = words.next()?;
    let (token, dashed) = match raw.split_once(ID_DASHES) {
        Some((head, _)) => (head, true),
        None => (raw, false),
    };
    let id = token.trim_end_matches(ID_TRAILING_PUNCT);
    let letter = id.len() == 1 && id.chars().all(|c| c.is_ascii_alphabetic());
    if id.is_empty() || !(letter || id.chars().any(|c| c.is_ascii_digit())) {
        return None;
    }
    let punctuated = id.len() < token.len() || dashed;
    let next = words.next();
    let marked = next.is_none_or(is_continuation_marker);
    (styled || punctuated || marked).then(|| id.to_string())
}

/// Whether the word after a caption's identifier marks a continuation: the
/// bare word [`BARE_CONTINUED`], or any cue of the shared list (see
/// [`super::continuation`]) in brackets, abbreviated or not ("(cont.)").
fn is_continuation_marker(word: &str) -> bool {
    let bracketed = word.strip_prefix(CUE_BRACKETS.0).and_then(|w| w.strip_suffix(CUE_BRACKETS.1));
    word == BARE_CONTINUED || bracketed.is_some_and(|w| is_cue_word(w.trim_end_matches(ABBREVIATION_POINT)))
}

/// The last table caption identifier among `lines`, an exhibit caption
/// included.
pub(super) fn last_caption(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| table_caption_id(l))
}

/// Identifier named by `line` when it is a table caption or an exhibit
/// caption (see [`exhibit_id`]).
pub(crate) fn table_caption_id(line: &str) -> Option<String> {
    caption_id(line).or_else(|| exhibit_id(line))
}

/// Exhibit identifier named by `line` when it is an exhibit caption, read
/// like a table caption's and prefixed with [`EXHIBIT_WORD`].
fn exhibit_id(line: &str) -> Option<String> {
    word_caption_id(line, EXHIBIT_WORD).map(|id| format!("{EXHIBIT_WORD} {id}"))
}

/// The last figure caption identifier among `lines`.
pub(super) fn last_figure(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| figure_id(l))
}

/// Whether two tables' captions show they are different tables: both carry a
/// caption and the identifiers differ. A missing caption on either side never
/// separates them.
pub(super) fn captions_differ(open: Option<&String>, next: Option<&String>) -> bool {
    matches!((open, next), (Some(a), Some(b)) if a != b)
}

/// Whether two tables' captions name the same table: both carry a caption
/// and the identifiers are equal.
pub(super) fn captions_same(open: Option<&String>, next: Option<&String>) -> bool {
    matches!((open, next), (Some(a), Some(b)) if a == b)
}
