// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Asterisk notes under a table.
//!
//! A table marks a value with an asterisk (`105*`, `*4.3`) and explains the
//! mark in a note printed right under it: `* Includes 104 holding companies…`.
//! In Markdown a line opening with `* ` is a list item, so the note became a
//! bullet (`- Includes…`) and the mark that ties it to its value was lost,
//! while the `** Includes…` note beside it kept its marks. A note line whose
//! lone `*` mark is one the table's own cells carry keeps that mark, escaped
//! (`\*`) so it renders as the character rather than as a list bullet.

use super::TableHit;
use crate::layout::glyph_stream::Span;

/// The note mark a Markdown list would swallow.
const STAR: char = '*';
/// The escaped mark written in its place.
const ESCAPED_STAR: &str = "\\*";
/// Other note marks: a line opening with a run of these continues the block
/// of notes under the table (`** Includes…`, `† Excludes…`).
const NOTE_MARKS: &[char] = &['*', '†', '‡', '§'];

/// Escape the lone `*` mark opening each note line in the run of note lines
/// right under a table whose cells carry that mark.
pub fn escape_star_notes(lines: &mut [Vec<Span>], hits: &[TableHit]) {
    for hit in hits.iter().filter(|h| cells_carry_star(h)) {
        let mut i = hit.end + 1;
        while let Some((si, mark)) = lines.get(i).and_then(|l| leading_mark(l)) {
            if mark == STAR.to_string() {
                let span = &mut lines[i][si];
                let at = span.text.find(STAR).unwrap_or(0);
                span.text.replace_range(at..at + STAR.len_utf8(), ESCAPED_STAR);
            }
            i += 1;
        }
    }
}

/// Does a cell of `hit` hold a value marked with one asterisk, before it
/// (`*4.3`) or after it (`105*`)?
fn cells_carry_star(hit: &TableHit) -> bool {
    hit.rows.iter().flatten().flat_map(|c| c.split_whitespace()).any(|tok| {
        let lone = |rest: &str| !rest.is_empty() && !rest.starts_with(STAR) && !rest.ends_with(STAR);
        tok.strip_suffix(STAR).is_some_and(lone) || tok.strip_prefix(STAR).is_some_and(lone)
    })
}

/// The index of the span opening `line` and the run of note marks it opens
/// with, when that run stands apart from the note's text (a space or the end
/// of its span follows it).
fn leading_mark(line: &[Span]) -> Option<(usize, String)> {
    let si = line.iter().position(|s| !s.text.trim().is_empty())?;
    let text = line[si].text.trim_start();
    let mark: String = text.chars().take_while(|c| NOTE_MARKS.contains(c)).collect();
    let rest = &text[mark.len()..];
    let apart = rest.is_empty() || rest.starts_with(char::is_whitespace);
    (!mark.is_empty() && apart).then_some((si, mark))
}

#[cfg(test)]
#[path = "star_notes_tests.rs"]
mod tests;
