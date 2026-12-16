// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Code columns in statistical tables. Synthetic text only.

use super::super::leader_table::apply_leader_table_model;
use crate::layout::glyph_stream::Span;

const SIZE: f64 = 8.0;

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Rows of `label 07 <code> 1.5 0.3 ...` with `values` figures.
fn table(label_end: &str, codes: &[&str], values: usize) -> Vec<Vec<Span>> {
    codes
        .iter()
        .enumerate()
        .map(|(i, code)| {
            let y = 700.0 - 12.0 * i as f64;
            let mut line = vec![span(&format!("Item{i}{label_end}"), 30.0, y), span("07", 160.0, y), span(code, 190.0, y)];
            line.extend((0..values).map(|k| span(&format!("{k}.{i}"), 230.0 + 30.0 * k as f64, y)));
            line
        })
        .collect()
}

fn rebuilt(lines: &[Vec<Span>]) -> Vec<Vec<String>> {
    apply_leader_table_model(lines, Vec::new()).into_iter().flat_map(|h| h.rows).collect()
}

#[test]
fn a_code_with_a_letter_is_a_cell_of_its_column() {
    let rows = rebuilt(&table("", &["11", "1102", "2A", "26", "3"], 6));
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[2], ["Item2", "07", "2A", "0.2", "1.2", "2.2", "3.2", "4.2", "5.2"]);
}

#[test]
fn roman_numerals_after_the_leader_are_a_column() {
    let lines: Vec<Vec<Span>> = ["I", "II", "IV", "XII"]
        .iter()
        .enumerate()
        .map(|(i, code)| {
            let y = 700.0 - 12.0 * i as f64;
            vec![span(&format!("Item{i}............"), 30.0, y), span(code, 190.0, y), span("1.5", 230.0, y), span("0.3", 260.0, y)]
        })
        .collect();
    let rows = rebuilt(&lines);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows[2], ["Item2", "IV", "1.5", "0.3"]);
}

#[test]
fn a_capital_word_ending_a_label_stays_in_the_label() {
    let mut lines = table("", &["11", "12", "13", "14", "15"], 6);
    lines[2][0] = span("Output GDP", 30.0, lines[2][0].y);
    lines[3][0] = span("Output USA", 30.0, lines[3][0].y);
    let rows = rebuilt(&lines);
    assert_eq!(rows[2][..3], ["Output GDP", "07", "13"], "{rows:?}");
}

/// Figures with decimals at the same place: the letter is no code there.
#[test]
fn a_column_of_figures_is_no_code_column() {
    let rows = rebuilt(&table("............", &["1.5", "2.5", "AB", "3.5"], 3));
    assert!(!rows.iter().flatten().any(|c| c == "AB"), "{rows:?}");
}

#[test]
fn two_codes_are_no_column() {
    let rows = rebuilt(&table("............", &["AB", "AC"], 3));
    assert!(rows.is_empty(), "{rows:?}");
}

/// A long label runs on over the code cell its row leaves empty.
#[test]
fn a_label_over_an_empty_code_cell_keeps_its_figures() {
    let mut lines = table("", &["KG", "KG", "L", "H", "KG"], 6);
    for line in &mut lines {
        line.remove(1);
    }
    let y = lines[2][0].y;
    lines[2].splice(0..2, [span("Transport and other handling charges in all", 30.0, y)]);
    let rows = rebuilt(&lines);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[2][1..], ["", "0.2", "1.2", "2.2", "3.2", "4.2", "5.2"], "{rows:?}");
}

/// Countries as row labels are labels, no code column.
#[test]
fn codes_as_row_labels_are_no_column() {
    let mut lines = table("", &["11", "12", "13", "14"], 6);
    for (line, country) in lines.iter_mut().zip(["US", "DE", "FR", "UK"]) {
        let y = line[0].y;
        line.splice(0..3, [span(country, 30.0, y)]);
    }
    let with_codes = rebuilt(&lines);
    assert!(with_codes.iter().all(|r| !r[0].is_empty()), "{with_codes:?}");
}
