// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! End a table at the notes printed under it.
//!
//! Statistical tables carry their footnotes and labelled notes directly under
//! the last data row (`1. Montant maximal sur un mois « moyen » …`, `Champ :`,
//! `Lecture :`, `Note :`, `Source :`). Their words fall on the table's column
//! grid, so the detectors read them as more rows and the sentences end up cut
//! across cells. The run of note rows leaves the table and renders as prose;
//! the rows above it stay one table, the rows below it (the next table's title
//! and header) another.

use super::value_cells::is_value;
use super::TableHit;
use crate::layout::glyph_stream::Span;

/// Labels that open a note line under a table (French and English sources).
const NOTE_LABELS: &[&str] = &[
    "note de lecture",
    "notes",
    "note",
    "champ",
    "lecture",
    "sources",
    "source",
];
/// Longest footnote number (`12.`) a numbered note starts with.
const MAX_FOOTNOTE_DIGITS: usize = 2;
/// A numbered note is a sentence: at least this many words in its row.
const MIN_NOTE_WORDS: usize = 3;
/// A note sentence spread over the grid fills its other cells with phrases; a
/// single word there is a table cell (`1. Réduire les émissions | Climat`).
const MIN_NOTE_CELL_WORDS: usize = 2;
/// Data rows a table must keep above its first note row.
const MIN_ROWS_BEFORE_NOTE: usize = 2;
/// Rows the lines after the notes need to stay a table of their own.
const MIN_TABLE_ROWS: usize = 2;
/// Leading characters (whitespace removed) of a row used to find its line.
const ROW_KEY_CHARS: usize = 12;
/// A note row ending in this goes no further: the next row is no continuation.
const SENTENCE_END: char = '.';

fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn non_empty(row: &[String]) -> impl Iterator<Item = &str> {
    row.iter().map(|c| c.trim()).filter(|c| !c.is_empty())
}

/// `Champ :`, `Sources:` … at the start of `text`.
fn starts_with_label(text: &str) -> bool {
    let lower = text.to_lowercase();
    NOTE_LABELS.iter().any(|label| {
        lower
            .strip_prefix(label)
            .is_some_and(|rest| rest.trim_start().starts_with(':'))
    })
}

/// `1. Montant …`: a footnote number, then a capitalized word.
fn starts_with_footnote(text: &str) -> bool {
    let digits = text.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > MAX_FOOTNOTE_DIGITS {
        return false;
    }
    let rest = &text[digits..];
    let Some(after_dot) = rest.strip_prefix('.') else { return false };
    after_dot.starts_with(char::is_whitespace)
        && after_dot.trim_start().chars().next().is_some_and(char::is_uppercase)
}

/// The row opens a note: its first cell starts like a note, none of its cells
/// is a value, and a numbered one reads as a sentence across its cells.
fn is_note_row(row: &[String]) -> bool {
    let mut cells = non_empty(row);
    let Some(first) = cells.next() else { return false };
    if row.iter().any(|c| is_value(c)) {
        return false;
    }
    if starts_with_label(first) {
        return true;
    }
    let words: usize = row.iter().map(|c| c.split_whitespace().count()).sum();
    starts_with_footnote(first) && words >= MIN_NOTE_WORDS && cells.all(|c| c.split_whitespace().count() >= MIN_NOTE_CELL_WORDS)
}

/// `row` carries on the note of `prev`: `prev` stops mid-sentence and `row`
/// holds no value.
fn continues_note(prev: &[String], row: &[String]) -> bool {
    let open = non_empty(prev).last().is_some_and(|c| !c.ends_with(SENTENCE_END));
    open && !row.iter().any(|c| is_value(c))
}

fn line_text(line: &[Span]) -> String {
    line.iter().map(|s| s.text.as_str()).collect()
}

/// The first line in `from..=to` holding the start of `row`.
fn line_of(lines: &[Vec<Span>], row: &[String], from: usize, to: usize) -> Option<usize> {
    let first = non_empty(row).next()?;
    let key: String = compact(first).chars().take(ROW_KEY_CHARS).collect();
    let to = to.min(lines.len().checked_sub(1)?);
    (from..=to).find(|&i| compact(&line_text(&lines[i])).contains(&key))
}

/// The hits `hit` becomes once its notes leave it, or `None` to keep it whole.
fn split_at_notes(lines: &[Vec<Span>], hit: &TableHit) -> Option<Vec<TableHit>> {
    let rows = &hit.rows;
    let r = (0..rows.len()).find(|&r| is_note_row(&rows[r]))?;
    let mut e = r + 1;
    while e < rows.len() && (is_note_row(&rows[e]) || continues_note(&rows[e - 1], &rows[e])) {
        e += 1;
    }
    // A value below the notes means the "note" was a section label of the
    // data, not a note.
    if rows[e..].iter().flatten().any(|c| is_value(c)) {
        return None;
    }
    if r > 0 && r < MIN_ROWS_BEFORE_NOTE {
        return None;
    }
    let mut out = Vec::new();
    let mut after_notes = hit.start + 1;
    if r > 0 {
        let note_line = line_of(lines, &rows[r], hit.start + 1, hit.end)?;
        out.push(TableHit { start: hit.start, end: note_line - 1, rows: rows[..r].to_vec(), bbox: hit.bbox.clone() });
        after_notes = note_line + 1;
    }
    if rows.len() - e >= MIN_TABLE_ROWS {
        let start = line_of(lines, &rows[e], after_notes, hit.end)?;
        out.push(TableHit { start, end: hit.end, rows: rows[e..].to_vec(), bbox: hit.bbox.clone() });
    }
    Some(out)
}

/// Every hit with the notes it carries taken out; hits without notes pass
/// unchanged.
pub(super) fn end_tables_at_notes(lines: &[Vec<Span>], tables: &[TableHit]) -> Vec<TableHit> {
    tables
        .iter()
        .flat_map(|h| split_at_notes(lines, h).unwrap_or_else(|| vec![h.clone()]))
        .collect()
}
