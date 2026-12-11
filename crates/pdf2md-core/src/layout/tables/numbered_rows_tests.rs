// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the line-number column. Synthetic text only.

use super::*;

fn cells(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// A parsed row whose label opens with line number `no` (when given).
fn leader_row(label: &str, no: Option<&str>) -> Option<LeaderRow> {
    Some(LeaderRow {
        label: label.to_string(),
        label_x0: 40.0,
        // A bare number sits in the number column, left of the labels.
        label_x1: if label.chars().all(|c| c.is_ascii_digit()) { 48.0 } else { 120.0 },
        leader: false,
        values: Vec::new(),
        words: label.split_whitespace().count(),
        fills: 0,
        number: no.map(|t| LineNumber { text: t.to_string(), center: 44.0, rest_x0: 55.0 }),
        code: None,
    })
}

#[test]
fn numbered_body_gets_a_number_column_and_wrapped_labels_join() {
    let rows = vec![
        leader_row("1 Gross output", Some("1")),
        leader_row("2 Public outlays on", Some("2")),
        leader_row("works and services", None),
        leader_row("Addenda:", None),
        leader_row("3 Net output", Some("3")),
        leader_row("4 Final sales", Some("4")),
    ];
    let body = vec![
        (0, cells(&["1 Gross output", "1.0", "-2.5", "1"])),
        (1, cells(&["2 Public outlays on", "", "", ""])),
        (2, cells(&["works and services", "3.0", "-", "2"])),
        (3, cells(&["Addenda:", "", "", ""])),
        (4, cells(&["3 Net output", "0.4", "11.2", "3"])),
        (5, cells(&["4 Final sales", "-0.6", "7.7", "4"])),
    ];
    let lines: Vec<Vec<Span>> = vec![Vec::new(); rows.len()];
    let (_, got) = apply_line_numbers(&lines, &rows, Vec::new(), body, 150.0);
    let got: Vec<Vec<String>> = got.into_iter().map(|(_, c)| c).collect();
    assert_eq!(
        got,
        vec![
            cells(&["1", "Gross output", "1.0", "-2.5", "1"]),
            cells(&["2", "Public outlays on works and services", "3.0", "-", "2"]),
            cells(&["", "Addenda:", "", "", ""]),
            cells(&["3", "Net output", "0.4", "11.2", "3"]),
            cells(&["4", "Final sales", "-0.6", "7.7", "4"]),
        ]
    );
}

/// Guard: a table where only a few labels open with a number keeps them in
/// the label, and nothing is joined.
#[test]
fn sparse_leading_numbers_stay_in_the_label() {
    let rows = vec![
        leader_row("12 month change", Some("12")),
        leader_row("Prior year", None),
        leader_row("Current year", None),
        leader_row("Outlook", None),
    ];
    let body: Vec<Row> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (i, cells(&[r.as_ref().expect("row").label.as_str(), "1.0", "2.0"])))
        .collect();
    let lines: Vec<Vec<Span>> = vec![Vec::new(); rows.len()];
    let (_, got) = apply_line_numbers(&lines, &rows, Vec::new(), body.clone(), 150.0);
    assert_eq!(got, body);
}

/// A wrapped label whose values sit on a line of their own, vertically
/// centred between the label's first and last lines, joins into one row.
#[test]
fn values_centred_between_wrapped_label_lines_join() {
    let rows = vec![
        leader_row("1 Gross output", Some("1")),
        leader_row("2 Professional, scientific,", Some("2")),
        None,
        leader_row("and technical services", None),
        leader_row("3 Net output", Some("3")),
        leader_row("4 Final sales", Some("4")),
    ];
    let body = vec![
        (0, cells(&["1 Gross output", "1.0", "-2.5", "1"])),
        (1, cells(&["2 Professional, scientific,", "", "", ""])),
        (2, cells(&["", "0.8", "2.7", "2"])),
        (3, cells(&["and technical services", "", "", ""])),
        (4, cells(&["3 Net output", "0.4", "11.2", "3"])),
        (5, cells(&["4 Final sales", "-0.6", "7.7", "4"])),
    ];
    let lines: Vec<Vec<Span>> = vec![Vec::new(); rows.len()];
    let (_, got) = apply_line_numbers(&lines, &rows, Vec::new(), body, 150.0);
    let got: Vec<Vec<String>> = got.into_iter().map(|(_, c)| c).collect();
    assert_eq!(got[1], cells(&["2", "Professional, scientific, and technical services", "0.8", "2.7", "2"]));
    assert_eq!(got.len(), 4, "{got:?}");
}

/// Number and values centred between the two lines of a wrapped label: the
/// lines above and below are the row's label.
#[test]
fn centred_number_takes_the_label_lines_around_it() {
    let rows = vec![
        leader_row("1 Gross output", Some("1")),
        leader_row("Final sales to private", None),
        leader_row("2", None),
        leader_row("purchasers", None),
        leader_row("3 Net output", Some("3")),
        leader_row("4 Final sales", Some("4")),
    ];
    let body = vec![
        (0, cells(&["1 Gross output", "1.0", "-2.5", "1"])),
        (1, cells(&["Final sales to private", "", "", ""])),
        (2, cells(&["2", "0.8", "2.7", "2"])),
        (3, cells(&["purchasers", "", "", ""])),
        (4, cells(&["3 Net output", "0.4", "11.2", "3"])),
        (5, cells(&["4 Final sales", "-0.6", "7.7", "4"])),
    ];
    let lines: Vec<Vec<Span>> = vec![Vec::new(); rows.len()];
    let (_, got) = apply_line_numbers(&lines, &rows, Vec::new(), body, 150.0);
    let got: Vec<Vec<String>> = got.into_iter().map(|(_, c)| c).collect();
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(got[1], cells(&["2", "Final sales to private purchasers", "0.8", "2.7", "2"]));
}
