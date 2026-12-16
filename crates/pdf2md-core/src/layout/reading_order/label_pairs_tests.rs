// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labels and far values against real text columns. Invented text only.

use super::super::render_human_order;
use super::*;

const SIZE: f64 = 10.0;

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

fn flush(text: &str, right: f64, y: f64) -> Span {
    span(text, right - 0.5 * SIZE * text.chars().count() as f64, y)
}

/// Rows `step` apart: the left text at 50, the right one ending at 500.
fn far_values(pairs: &[(&str, &str)], step: f64) -> Vec<Vec<Span>> {
    pairs
        .iter()
        .enumerate()
        .map(|(i, (l, v))| {
            let y = 700.0 - step * i as f64;
            vec![span(l, 50.0, y), flush(v, 500.0, y)]
        })
        .collect()
}

fn read(lines: &[Vec<Span>]) -> String {
    render_human_order(lines, 842.0, false, None)
}

/// Every label is followed by its own value.
fn keeps_pairs(pairs: &[(&str, &str)], text: &str) -> bool {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    pairs.iter().all(|(l, v)| words.contains(&format!("{l} {v}")))
}

#[test]
fn totals_under_a_table_keep_their_amounts() {
    let pairs = [("Subtotal", "$139.50"), ("Tax", "$0.00"), ("Total", "$139.50")];
    let mut lines = far_values(&pairs, 29.0);
    lines.push(vec![span("Please pay within thirty days of the date of this invoice, thank you.", 50.0, 560.0)]);
    let text = read(&lines);
    assert!(keeps_pairs(&pairs, &text), "{text}");
}

#[test]
fn a_box_of_numbers_and_dates_keeps_its_rows() {
    let pairs = [
        ("Invoice number:", "73114902"),
        ("Invoice date:", "14 March 2031"),
        ("Total due on 14 March 2031", "$86.20"),
        ("Customer:", "K-20417"),
        ("Order:", "BX-5531"),
    ];
    let text = read(&far_values(&pairs, 18.0));
    assert!(keeps_pairs(&pairs, &text), "{text}");
}

#[test]
fn values_behind_colons_may_start_at_one_edge() {
    let left = vec![vec![span("Name:", 50.0, 700.0)], vec![span("Town:", 50.0, 680.0)], vec![span("Contact:", 50.0, 660.0)]];
    let right = vec![vec![span("Ida Moss", 300.0, 700.0)], vec![span("Lower Field", 300.0, 680.0)], vec![span("Bo Lind", 300.0, 660.0)]];
    assert!(are_label_pairs(&left, &right));
}

#[test]
fn two_lists_on_shared_baselines_stay_columns() {
    let left = vec![vec![span("Ida Moss", 50.0, 700.0)], vec![span("Bo Lind", 50.0, 680.0)], vec![span("Ana Reed", 50.0, 660.0)]];
    let right = vec![vec![span("12 Mill Lane", 300.0, 700.0)], vec![span("Lower Field", 300.0, 680.0)], vec![span("Northern Isle", 300.0, 660.0)]];
    assert!(!are_label_pairs(&left, &right));
}

#[test]
fn justified_prose_on_shared_baselines_stays_columns() {
    let side = |x: f64| -> Vec<Vec<Span>> {
        (0..4).map(|i| vec![span("the river rose over its banks in 2031 and", x, 700.0 - 12.0 * i as f64)]).collect()
    };
    assert!(!are_label_pairs(&side(50.0), &side(300.0)));
}

#[test]
fn values_beside_no_label_are_no_pairs() {
    let left = vec![vec![span("First part", 50.0, 700.0)], vec![span("Second part", 50.0, 664.0)]];
    let right: Vec<Vec<Span>> = ["12.50", "7.25", "110.00", "3.75"].iter().enumerate().map(|(i, v)| vec![flush(v, 500.0, 700.0 - 12.0 * i as f64)]).collect();
    assert!(!are_label_pairs(&left, &right));
}

#[test]
fn rejoined_rows_hold_every_span_once() {
    let left = vec![vec![span("Net", 50.0, 700.0)], vec![span("Tax", 50.0, 680.0)]];
    let right = vec![vec![flush("9.00", 500.0, 700.5)], vec![flush("Page 2", 500.0, 690.0)], vec![flush("1.00", 500.0, 680.0)]];
    let rows: Vec<Vec<String>> = rejoin_rows(left, right).iter().map(|r| r.iter().map(|s| s.text.clone()).collect()).collect();
    assert_eq!(rows, [vec!["Net", "9.00"], vec!["Page 2"], vec!["Tax", "1.00"]]);
}

#[test]
fn rows_of_short_cells_are_no_values() {
    let row = |cell: &str, x: f64, y: f64| (0..4).map(|k| span(&format!("{cell}{k}"), x + 24.0 * k as f64, y)).collect::<Vec<_>>();
    let side = |cell: &str, x: f64| (0..4).map(|i| row(cell, x, 700.0 - 12.0 * i as f64)).collect::<Vec<_>>();
    assert!(!are_label_pairs(&side("c", 50.0), &side("v", 350.0)));
}

#[test]
fn a_column_of_values_joins_the_labels_beside_it_in_a_stack() {
    let address = vec![vec![span("Larch Tools", 50.0, 706.0)], vec![span("18 Mill Lane", 50.0, 688.0)]];
    let labels = vec![vec![span("Net:", 300.0, 700.0)], vec![span("Tax:", 300.0, 671.0)], vec![span("Total:", 300.0, 642.0)]];
    let values = vec![vec![flush("$127.50", 500.0, 700.0)], vec![flush("$0.00", 500.0, 671.0)], vec![flush("$127.50", 500.0, 642.0)]];
    let ColumnBand::Stacks(columns) = keep_label_pairs(ColumnBand::Stacks(vec![address.clone(), labels.clone(), values.clone()])) else {
        panic!("two columns stay");
    };
    assert_eq!(columns.len(), 2);
    assert!(columns[1].iter().all(|row| row.len() == 2), "{columns:?}");
    assert!(matches!(keep_label_pairs(ColumnBand::Stacks(vec![labels, values])), ColumnBand::Full(rows) if rows.len() == 3));
}

/// Some producers draw every letter by itself.
#[test]
fn letters_drawn_one_by_one_count_as_words() {
    let letters = |text: &str, x: f64, y: f64| -> Vec<Span> {
        text.chars().enumerate().filter(|(_, c)| *c != ' ').map(|(i, c)| span(&c.to_string(), x + 0.5 * SIZE * i as f64, y)).collect()
    };
    let left = vec![letters("Subtotal of all items:", 50.0, 700.0), letters("Tax (0%):", 50.0, 671.0), letters("Total:", 50.0, 642.0)];
    let right = vec![letters("$127.50", 465.0, 700.0), letters("$0.00", 475.0, 671.0), letters("$127.50", 465.0, 642.0)];
    assert!(are_label_pairs(&left, &right));
    let prose = |x: f64| (0..4).map(|i| letters("the river rose over its banks in 2031 and", x, 700.0 - 12.0 * i as f64)).collect::<Vec<_>>();
    assert!(!are_label_pairs(&prose(50.0), &prose(300.0)));
}

#[test]
fn an_address_set_flush_right_is_no_column_of_values() {
    let side = |rows: [&str; 4], x: f64, right: bool| -> Vec<Vec<Span>> {
        rows.iter().enumerate().map(|(i, t)| { let y = 700.0 - 12.0 * i as f64; vec![if right { flush(t, x, y) } else { span(t, x, y) }] }).collect()
    };
    let left = side(["Office of Maps", "Survey Division", "Second floor", "maps@example.org"], 50.0, false);
    let right = side(["Roads", "Press Desk North", "555-0178", "roads-press@example.org"], 500.0, true);
    assert!(!are_label_pairs(&left, &right));
}

/// `left` at 50 beside `right` ending at 500; an empty text is no row.
fn beside(left: &[&str], right: &[&str]) -> bool {
    let rows = |texts: &[&str], place: &dyn Fn(&str, f64) -> Span| -> Vec<Vec<Span>> {
        let placed = texts.iter().enumerate().filter(|(_, t)| !t.is_empty());
        placed.map(|(i, t)| vec![place(t, 700.0 - 14.0 * i as f64)]).collect()
    };
    are_label_pairs(&rows(left, &|t, y| span(t, 50.0, y)), &rows(right, &|t, y| flush(t, 500.0, y)))
}

#[test]
fn numbered_lines_of_prose_are_no_labels() {
    let prose = ["the river rose over its banks", "and left fine sand on every", "field before it fell back in", "the second week of the thaw"];
    assert!(!beside(&prose, &["9", "10", "11", "12"]));
    assert!(!beside(&prose, &["Lamb 326", "Goat 9", "Horse 14", "Mule 120"]));
}

#[test]
fn values_beside_a_few_lines_only_are_references() {
    let lines = ["Sand and silt", "Gravel beds", "Old river arms", "Mill weirs", "Ferry landings", "Lock gates", "Dry docks"];
    assert!(!beside(&lines, &["Fig. 3", "", "", "Fig. 12", "", "", "Fig. 4"]));
    assert!(beside(&lines, &["3", "12", "", "17", "21", "22", "105"]));
}

#[test]
fn two_lists_of_one_kind_stay_columns() {
    assert!(!beside(&["1. Ida Moss", "2. Bo Lind", "3. Ana Reed"], &["4. Max Holloway", "5. Eva Stone", "6. Tim Frost"]));
    assert!(!beside(&["K-3249", "C-0314", "A-3952"], &["C-1323", "A-7475", "C-9868"]));
}
