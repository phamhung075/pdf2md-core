// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Asterisk notes under a table. Synthetic lines after the Federal Reserve
//! Supervision and Regulation Report (Nov 2024) table 2 notes.

use super::*;
use crate::models::BoundingBox;

fn span(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: 7.0,
        advance: 4.0 * text.chars().count() as f64,
        word_advance: 4.0 * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// A note line: its mark as a span of its own, then the note's text.
fn note(mark: &str, text: &str, y: f64) -> Vec<Span> {
    vec![span(mark, 97.0, y + 2.0), span(text, 104.0, y)]
}

fn table(count: &str) -> TableHit {
    TableHit {
        start: 0,
        end: 1,
        rows: vec![
            vec!["Portfolio".into(), "Number".into()],
            vec!["Regional banking organizations".into(), count.into()],
        ],
        bbox: BoundingBox::new(97.0, 400.0, 490.0, 470.0),
    }
}

fn lines(notes: Vec<Vec<Span>>) -> Vec<Vec<Span>> {
    let mut out = vec![vec![span("Portfolio", 97.0, 460.0)], vec![span("Regional", 97.0, 450.0)]];
    out.extend(notes);
    out
}

fn mark_of(line: &[Span]) -> &str {
    line[0].text.as_str()
}

/// `105*` in the table, `* Includes…` and `** Includes…` under it: the lone
/// mark is escaped (no list bullet), the double mark is left as it is.
#[test]
fn star_note_under_a_starred_value_keeps_its_mark() {
    let mut ls = lines(vec![note("*", "Includes 104 holding companies", 380.0), note("**", "Includes 3,382 holding companies", 370.0)]);
    escape_star_notes(&mut ls, &[table("105*")]);
    assert_eq!(mark_of(&ls[2]), "\\*");
    assert_eq!(mark_of(&ls[3]), "**");
}

/// The double-mark note first: the run of notes goes on past it to the lone
/// mark, and a mark before the value (`*4.3`) ties a note just the same.
#[test]
fn star_note_after_another_note_and_before_a_value() {
    let mut ls = lines(vec![note("**", "Includes 3,382", 380.0), note("*", "An asterisk preceding an estimate", 370.0)]);
    escape_star_notes(&mut ls, &[table("*4.3")]);
    assert_eq!(mark_of(&ls[3]), "\\*");
}

/// A table with no starred value: a `*` line under it is a real list bullet.
#[test]
fn star_line_under_an_unmarked_table_stays_a_bullet() {
    let mut ls = lines(vec![note("*", "First point", 380.0)]);
    escape_star_notes(&mut ls, &[table("105")]);
    assert_eq!(mark_of(&ls[2]), "*");
}

/// Only the run of note lines right under the table: a `*` bullet after a
/// paragraph that follows the table is a list item.
#[test]
fn star_line_after_prose_under_the_table_stays_a_bullet() {
    let mut ls = lines(vec![vec![span("The Federal Reserve continues", 97.0, 380.0)], note("*", "First point", 370.0)]);
    escape_star_notes(&mut ls, &[table("105*")]);
    assert_eq!(mark_of(&ls[3]), "*");
}

/// `**` alone in the table ties the double-mark note only: a lone `*` line
/// under it is not one of its notes.
#[test]
fn double_starred_value_does_not_tie_a_lone_star() {
    let mut ls = lines(vec![note("*", "First point", 380.0)]);
    escape_star_notes(&mut ls, &[table("3,430**")]);
    assert_eq!(mark_of(&ls[2]), "*");
}

/// A star glued to the note's first word (`*Excludes…`) is no list bullet in
/// Markdown: the line is left as it is.
#[test]
fn star_glued_to_the_note_text_is_left_alone() {
    let mut ls = lines(vec![vec![span("*Excludes transfers", 97.0, 380.0)]]);
    escape_star_notes(&mut ls, &[table("105*")]);
    assert_eq!(mark_of(&ls[2]), "*Excludes transfers");
}
