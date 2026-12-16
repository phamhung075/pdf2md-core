// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Date columns in dot-leader tables. Synthetic text only.

use super::super::leader_table::apply_leader_table_model;
use super::super::rulers::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

const SIZE: f64 = 8.0;
const DATE_X: f64 = 300.0;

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

/// Rows of `label ........ 1.5 0.3 <date> 2.1`, the date's words drawn a
/// word space apart.
fn table(dates: &[&str]) -> Vec<Vec<Span>> {
    dates
        .iter()
        .enumerate()
        .map(|(i, date)| {
            let y = 700.0 - 12.0 * i as f64;
            let mut line = vec![span(&format!("Item{i}............"), 30.0, y), span("1.5", 200.0, y), span("0.3", 240.0, y)];
            let mut x = DATE_X;
            for word in date.split(' ') {
                line.push(span(word, x, y));
                x += 0.5 * SIZE * (word.chars().count() as f64 + 0.6);
            }
            line.push(span("2.1", 380.0, y));
            line
        })
        .collect()
}

fn rebuilt(lines: &[Vec<Span>]) -> Vec<Vec<String>> {
    apply_leader_table_model(lines, Vec::new()).into_iter().flat_map(|h| h.rows).collect()
}

#[test]
fn dates_between_figures_are_a_column() {
    let rows = rebuilt(&table(&["L-Jan.2031", "S-Oct.2030", "L-May 2031", "S-Apr.2029"]));
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows[2], ["Item2", "1.5", "0.3", "L-May 2031", "2.1"]);
}

#[test]
fn other_short_text_in_the_date_column_is_its_cell() {
    let rows = rebuilt(&table(&["L-Jan.2031", "S-Oct.2030", "L-EVER", "-", "S-Apr.2029"]));
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[2], ["Item2", "1.5", "0.3", "L-EVER", "2.1"]);
    assert_eq!(rows[3], ["Item3", "1.5", "0.3", "-", "2.1"]);
}

#[test]
fn two_dates_are_no_column() {
    assert!(rebuilt(&table(&["L-Jan.2031", "S-Oct.2030"])).is_empty());
}

#[test]
fn words_without_a_year_are_no_column() {
    assert!(rebuilt(&table(&["north", "south", "east", "west"])).is_empty());
}

/// A second table set beside the first: its labels hold years and run out
/// in leaders of their own.
#[test]
fn the_labels_of_a_table_beside_are_no_date_column() {
    let lines: Vec<Vec<Span>> = (0..4)
        .map(|i| {
            let y = 700.0 - 12.0 * i as f64;
            vec![
                span(&format!("Item{i}............"), 30.0, y),
                span("1.5", 200.0, y),
                span(&format!("May 203{i}............"), DATE_X, y),
                span("7.4", 420.0, y),
            ]
        })
        .collect();
    let rows = rebuilt(&lines);
    assert!(!rows.iter().flatten().any(|c| c.contains("May")), "{rows:?}");
}

/// A long label leaves room for a few spaced dots only, which make no leader.
#[test]
fn a_row_without_a_leader_keeps_its_date_and_the_rows_after_it() {
    let mut lines = table(&["L-Jan.2031", "S-Oct.2030", "L-May 2031", "S-Apr.2029", "L-Feb.2031"]);
    let y = lines[3][0].y;
    lines[3].splice(0..1, [span("A long item name", 30.0, y), span(".", 98.0, y), span(".", 106.0, y)]);
    let rows = rebuilt(&lines);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[3], ["A long item name", "1.5", "0.3", "S-Apr.2029", "2.1"]);
}

/// The same with a run that ends in two dots drawn together.
#[test]
fn a_short_dot_run_ending_in_a_pair_is_no_second_table() {
    let mut lines = table(&["L-Jan.2031", "S-Oct.2030", "L-May 2031", "S-Apr.2029", "L-Feb.2031"]);
    let y = lines[3][0].y;
    lines[3].splice(0..1, [span("A long item name", 30.0, y), span(".", 98.0, y), span(".", 106.0, y), span("..", 114.0, y)]);
    let rows = rebuilt(&lines);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[3], ["A long item name", "1.5", "0.3", "S-Apr.2029", "2.1"]);
}

/// A note under the table with a year and a figure over the date column.
#[test]
fn a_note_under_the_table_is_no_row() {
    let mut lines = table(&["L-Jan.2031", "S-Oct.2030", "L-May 2031"]);
    lines.push(vec![span("Figures before the revision of", 170.0, 664.0), span("May 2031", DATE_X, 664.0), span("12", 340.0, 664.0)]);
    assert_eq!(rebuilt(&lines).len(), 3);
}

fn generic(start: usize, rows: Vec<Vec<&str>>) -> TableHit {
    let end = start + rows.len() - 1;
    let rows = rows.into_iter().map(|r| r.into_iter().map(str::to_string).collect()).collect();
    TableHit { start, end, rows, bbox: BoundingBox::new(0.0, 0.0, 400.0, 800.0) }
}

/// A grid that holds every row in as many columns is right already: one odd
/// cell elsewhere would tear the rebuilt table apart.
#[test]
fn a_complete_grid_is_not_replaced() {
    let mut lines = table(&["L-Jan.2031", "S-Oct.2030", "L-May.2031", "S-Apr.2029", "L-Feb.2031"]);
    lines[2][2].text = "n.m.".to_string();
    let grid: Vec<Vec<&str>> = (0..5).map(|_| vec!["Item", "1.5", "0.3", "date", "2.1"]).collect();
    let out = apply_leader_table_model(&lines, vec![generic(0, grid)]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[2][3], "date");
}

#[test]
fn a_grid_with_glued_columns_is_replaced() {
    let lines = table(&["L-Jan.2031", "S-Oct.2030", "L-May.2031", "S-Apr.2029"]);
    let grid: Vec<Vec<&str>> = (0..4).map(|_| vec!["Item 1.5", "0.3", "date", "2.1"]).collect();
    let out = apply_leader_table_model(&lines, vec![generic(0, grid)]);
    assert_eq!(out[0].rows[0], ["Item0", "1.5", "0.3", "L-Jan.2031", "2.1"]);
}

/// One long date set close to the figure before it.
#[test]
fn a_figure_close_to_a_date_is_not_joined_to_it() {
    let mut lines = table(&["L-Jan.2031", "S-Oct.2030", "S-September 2029", "S-Apr.2029"]);
    lines[2][3].x = 255.0;
    lines[2][4].x = 303.0;
    let rows = rebuilt(&lines);
    assert_eq!(rows[0], ["Item0", "1.5", "0.3", "L-Jan.2031", "2.1"], "{rows:?}");
    assert_eq!(rows[2], ["Item2", "1.5", "0.3", "S-September 2029", "2.1"], "{rows:?}");
}
