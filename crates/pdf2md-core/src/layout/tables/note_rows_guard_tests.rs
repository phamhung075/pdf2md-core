// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What does *not* end a table at a note: numbered data rows, numbered text
//! rows, section labels with data below, and the rows printed after the notes.
//! Each test pins one guard of `note_rows`.

use super::note_rows_tests::{hit_of, page, pipe_text, prose_text, span};
use super::render_with_tables;
use super::TableHit;
use crate::models::BoundingBox;

fn render(rows: &[&[&str]]) -> String {
    render_with_tables(&page(rows), &[hit_of(rows)], 792.0, None)
}

/// A numbered last row whose cells are money, unit, signed, percent or
/// placeholder values is a data row (`$334`, `12 M€`, `– 0,7`, `12 %`, `n.d.`),
/// not a footnote.
#[test]
fn numbered_row_with_unit_or_placeholder_values_stays_in_the_table() {
    let cells = [
        "$334", "334 $", "€12", "£5", "12 M€", "3 Md€", "5 k€", "2 M$", "1 Md$", "4 bn", "0,5 pts", "n.d.", "nd", "n.s.", "ns",
        "n.c.", "nc", "///", "–", "-", "\u{2212}", "…", "– 0,7", "\u{2212} 0,7", "- 0,7", "12 %",
    ];
    for cell in cells {
        let rows: &[&[&str]] = &[
            &["Item", "2023", "2024"],
            &["Revenue", "1 234", "1 456"],
            &["Costs", "900", "950"],
            &["1. Total net income", cell, cell],
        ];
        let md = render(rows);
        assert!(pipe_text(&md).contains("1. Total net income"), "row with `{cell}` left the table:\n{md}");
    }
}

/// Numbered rows of a text table (short label cells next to the number) are
/// table rows, under a header or on their own.
#[test]
fn numbered_text_rows_with_short_cells_stay_in_the_table() {
    let with_header: &[&[&str]] = &[
        &["Mesure", "Objectif", "Statut"],
        &["Plan A global", "Réduire", "En cours"],
        &["1. Réduire les émissions", "Climat", "Adopté"],
        &["2. Protéger la biodiversité", "Nature", "Adopté"],
    ];
    let alone: &[&[&str]] = &[&["1. Réduire les émissions", "Climat", "Adopté"], &["2. Protéger la biodiversité", "Nature", "Adopté"]];
    for rows in [with_header, alone] {
        let md = render(rows);
        let table = pipe_text(&md);
        assert!(table.contains("1. Réduire") && table.contains("2. Protéger"), "text rows left the table:\n{md}");
    }
}

/// A numbered row without values followed by data rows is a section label of
/// the table, not a note: the table keeps every row.
#[test]
fn numbered_label_with_data_below_stays_in_the_table() {
    let rows: &[&[&str]] = &[
        &["Poste", "2017", "2018"],
        &["Total", "100,0", "100,0"],
        &["1. Biens alimentaires et boissons", "", ""],
        &["Pain", "12,0", "13,0"],
        &["Viande", "8,0", "9,0"],
    ];
    let md = render(rows);
    let table = pipe_text(&md);
    assert!(table.contains("1. Biens alimentaires") && table.contains("Viande"), "section split off:\n{md}");
}

/// Rows printed after the notes (the next table's title and header) are not
/// notes: they stay a table, whether data rows precede the notes or not.
#[test]
fn rows_after_the_notes_keep_their_table() {
    let tail: &[&[&str]] = &[
        &["1. Corrigée des variations climatiques.", "", ""],
        &["Source : SDES.", "", ""],
        &["Production nette d’électricité", "", ""],
        &["Totale", "dont nucléaire", "intérieure"],
        &["", "en TWh", "en TWh"],
    ];
    let data: &[&[&str]] = &[&["", "2017", "2018"], &["Charbon", "12,0", "13,0"], &["Gaz", "8,0", "9,0"]];
    for rows in [tail.to_vec(), [data, tail].concat()] {
        let md = render(&rows);
        let table = pipe_text(&md);
        assert!(table.contains("| Totale | dont nucléaire | intérieure |"), "header after the notes left its table:\n{md}");
        for note in ["Corrigée", "Source : SDES."] {
            assert!(!table.contains(note), "note `{note}` inside a table:\n{md}");
            assert!(prose_text(&md).contains(note), "note `{note}` lost:\n{md}");
        }
    }
}

/// A single line after the notes is no table: it renders as prose.
#[test]
fn single_row_after_the_notes_renders_as_prose() {
    let rows: &[&[&str]] = &[
        &["", "2017", "2018"],
        &["Charbon", "12,0", "13,0"],
        &["Gaz", "8,0", "9,0"],
        &["Source : SDES.", "", ""],
        &["Production nette d’électricité", "", ""],
    ];
    let md = render(rows);
    assert!(!pipe_text(&md).contains("Production nette"), "lone title rendered as a table:\n{md}");
    assert!(prose_text(&md).contains("Production nette"), "title lost:\n{md}");
}

/// Cutting under a single row would leave a one-row table: the note stays.
#[test]
fn note_under_a_single_row_is_left_in_place() {
    let rows: &[&[&str]] = &[&["Total", "12,5", "13,0"], &["Champ : France entière.", "", ""]];
    let md = render(rows);
    assert!(pipe_text(&md).contains("Total") && pipe_text(&md).contains("Champ"), "{md}");
}

/// Numbered rows that are no footnote sentence stay: two words only, a number
/// of three digits, or a lowercase start.
#[test]
fn numbered_rows_that_are_no_footnote_stay_in_the_table() {
    for label in ["8. Justice", "100. Services aux entreprises", "1. y compris les DOM"] {
        let rows: &[&[&str]] = &[&["Poste", "2017", "2018"], &["Total", "100,0", "100,0"], &["Ensemble", "12,0", "13,0"], &[label, "", ""]];
        let md = render(rows);
        assert!(pipe_text(&md).contains(label), "`{label}` left the table:\n{md}");
    }
}

/// Every note label followed by a colon ends the table.
#[test]
fn every_note_label_ends_the_table() {
    for label in ["Note", "Notes", "Note de lecture", "Champ", "Lecture", "Source", "Sources"] {
        let note = format!("{label} : France entière.");
        let rows: &[&[&str]] = &[&["", "2017", "2018"], &["Charbon", "12,0", "13,0"], &["Gaz", "8,0", "9,0"], &[&note, "", ""]];
        let md = render(rows);
        assert!(!pipe_text(&md).contains(&note), "`{label} :` rendered inside the table:\n{md}");
        assert!(prose_text(&md).contains(&note), "`{label} :` lost:\n{md}");
    }
}

/// A label word without its colon is a row label (`Notes de frais`).
#[test]
fn label_word_without_colon_stays_in_the_table() {
    let rows: &[&[&str]] = &[&["", "2017", "2018"], &["Charbon", "12,0", "13,0"], &["Gaz", "8,0", "9,0"], &["Notes de frais", "", ""]];
    let md = render(rows);
    assert!(pipe_text(&md).contains("Notes de frais"), "{md}");
}

/// A note the detector read over two lines (`<br>`) is found by its first
/// characters: the table still ends above it.
#[test]
fn note_read_over_two_lines_still_ends_the_table() {
    let page_rows: &[&[&str]] = &[
        &["", "2017", "2018"],
        &["Charbon", "12,0", "13,0"],
        &["Gaz", "8,0", "9,0"],
        &["Champ : France métropolitaine", "", ""],
        &["hors Mayotte.", "", ""],
    ];
    let mut lines = page(page_rows);
    lines[4] = vec![span("hors Mayotte.", 50.0, 652.0)];
    let hit = TableHit {
        start: 0,
        end: 4,
        rows: [&["", "2017", "2018"][..], &["Charbon", "12,0", "13,0"], &["Gaz", "8,0", "9,0"], &["Champ : France métropolitaine<br>hors Mayotte.", "", ""]]
            .iter()
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect(),
        bbox: BoundingBox::new(50.0, 600.0, 400.0, 710.0),
    };
    let md = render_with_tables(&lines, &[hit], 792.0, None);
    assert!(!pipe_text(&md).contains("Champ"), "note rendered inside the table:\n{md}");
    assert!(prose_text(&md).contains("Champ : France"), "note lost:\n{md}");
}

/// Data rows whose cells are money or missing-value placeholders still count
/// as data below a section label: the label is no note.
#[test]
fn placeholder_and_currency_rows_below_a_label_keep_the_table() {
    for cell in ["12 €", "€12", "£5", "12 £", "n.d.", "N.D.", "nd", "n.s.", "ns", "n.c.", "nc", "///", "–", "-", "\u{2212}", "…"] {
        let rows: &[&[&str]] = &[
            &["Poste", "2017", "2018"],
            &["Total", "100,0", "100,0"],
            &["1. Biens alimentaires et boissons", "", ""],
            &["Pain", cell, cell],
            &["Viande", cell, cell],
        ];
        let md = render(rows);
        assert!(pipe_text(&md).contains("1. Biens alimentaires"), "label over `{cell}` rows left the table:\n{md}");
    }
}

/// The rows after the notes are found below the notes, even when a data row
/// above starts with the same words.
#[test]
fn rows_after_the_notes_are_found_below_them() {
    let rows: &[&[&str]] = &[
        &["", "2017", "2018"],
        &["Production nette", "12,0", "13,0"],
        &["Gaz", "8,0", "9,0"],
        &["Source : SDES.", "", ""],
        &["Production nette d’électricité", "", ""],
        &["Totale", "dont nucléaire", "intérieure"],
    ];
    let md = render(rows);
    let table = pipe_text(&md);
    assert!(table.contains("| Production nette | 12,0 | 13,0 |"), "data row lost:\n{md}");
    assert!(table.contains("| Totale | dont nucléaire | intérieure |"), "header after the notes left its table:\n{md}");
}

/// A note whose text also appears in the table's first line (a title citing
/// its source) is found on its own line below: the table above it stays whole.
#[test]
fn note_text_repeated_in_the_first_line_still_ends_the_table_below() {
    let rows: &[&[&str]] = &[
        &["Électricité (Source : SDES.)", "2017", "2018"],
        &["Charbon", "12,0", "13,0"],
        &["Gaz", "8,0", "9,0"],
        &["Source : SDES.", "", ""],
    ];
    let md = render(rows);
    let table = pipe_text(&md);
    assert!(table.contains("| Charbon | 12,0 | 13,0 |") && table.contains("| Gaz | 8,0 | 9,0 |"), "data rows left the table:\n{md}");
    assert!(!table.contains("| Source : SDES."), "note rendered inside the table:\n{md}");
}
