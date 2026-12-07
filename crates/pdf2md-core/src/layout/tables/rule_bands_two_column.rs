// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two-column row-ruled lists (a report title beside the month it was issued,
//! an item beside its date): the rule bands state the rows exactly, and a
//! wrapped title is one band, so the generic passes, which need three
//! columns or aligned single-line rows, leave such a list as loose lines.
//!
//! Two columns of text between rules are also what ruled prose, a ruled
//! checklist or a form look like, so the shape is accepted only with every
//! sign of a list table: a header band naming both columns (required by the
//! caller), every body row filling both columns, one column of short entries
//! that are not one repeated word, and a header that is not itself a body row.

/// Columns of the list shape.
pub(super) const COLS: usize = 2;
/// An entry of the short column holds at most this many words.
const MAX_SHORT_CELL_WORDS: usize = 3;

/// Whether `rows` (the header row first, then the body rows) read as a
/// two-column list table.
pub(super) fn reads_as_list_table(rows: &[Vec<String>]) -> bool {
    let Some((header, body)) = rows.split_first() else { return false };
    if header.len() != COLS || body.iter().any(|r| r.len() != COLS || r.iter().any(|c| c.trim().is_empty())) {
        return false;
    }
    if body.iter().any(|r| r == header) {
        return false;
    }
    (0..COLS).any(|c| {
        let short = body.iter().all(|r| r[c].split_whitespace().count() <= MAX_SHORT_CELL_WORDS);
        let varied = body.iter().any(|r| r[c] != body[0][c]);
        short && varied
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(v: &[[&str; 2]]) -> Vec<Vec<String>> {
        v.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn titles_beside_months_are_a_list_table() {
        let r = rows(&[["Report", "Month"], ["A placeholder review", "May"], ["Another sample audit", "June"], ["A third note", "June"]]);
        assert!(reads_as_list_table(&r));
    }

    #[test]
    fn one_repeated_status_word_is_a_checklist() {
        let r = rows(&[
            ["Item", "Status"],
            ["Check the first placeholder entry", "Done"],
            ["Check the second placeholder entry", "Done"],
            ["Check the third placeholder entry", "Done"],
        ]);
        assert!(!reads_as_list_table(&r));
    }

    #[test]
    fn two_long_text_columns_are_prose() {
        let long = "words that run on like a sentence of prose";
        let r = rows(&[["Left", "Right"], [long, long], [long, "another run of placeholder prose words"], [long, long]]);
        assert!(!reads_as_list_table(&r));
    }

    #[test]
    fn a_row_missing_a_column_is_not_a_list_row() {
        let r = rows(&[["Report", "Month"], ["A placeholder review", "May"], ["Another sample audit", ""], ["A third note", "June"]]);
        assert!(!reads_as_list_table(&r));
    }
}
