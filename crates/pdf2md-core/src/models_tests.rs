// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the table and result models. Synthetic text only.

use super::*;

fn table(rows: Vec<Vec<&str>>) -> CanvasTable {
    CanvasTable::new(
        rows.into_iter()
            .map(|r| r.into_iter().map(|s| s.to_string()).collect())
            .collect(),
        BoundingBox::new(0.0, 0.0, 0.0, 0.0),
    )
}

/// Invoice totals block: every row is a label/value pair, so row 0 is data,
/// not a header. Regression for the `Total HT` row being swallowed by the
/// synthesized GFM header.
#[test]
fn headerless_label_value_grid_keeps_first_row_as_data() {
    let t = table(vec![
        vec!["Total HT", "1250,00 €"],
        vec!["Total TVA", "0,00 €"],
        vec!["Total TTC", "1250,00 €"],
    ]);
    let md = t.to_markdown();
    let first = md.lines().next().unwrap();
    assert!(
        first.chars().all(|c| c == '|' || c == ' '),
        "expected an empty header, got {first:?} in\n{md}"
    );
    assert!(md.contains("| Total HT | 1250,00 € |"), "Totals row lost:\n{md}");
    assert!(md.contains("| Total TVA | 0,00 € |"), "{md}");
    assert!(md.contains("| Total TTC | 1250,00 € |"), "{md}");
}

/// A conventional header (no value cell in row 0) is still emitted as the
/// header, so ordinary tables are untouched.
#[test]
fn real_header_row_is_preserved() {
    let t = table(vec![
        vec!["Désignation", "Qté", "PU HT", "TVA", "Total HT"],
        vec!["Prestation de conseil", "1", "800,00 €", "-", "800,00 €"],
    ]);
    let md = t.to_markdown();
    assert!(
        md.starts_with("| Désignation | Qté | PU HT | TVA | Total HT |\n"),
        "{md}"
    );
}

/// All-numeric first rows keep the existing row-0-as-header contract that
/// the structural benchmark's `table_borderless_numbers` scores against.
#[test]
fn all_numeric_first_row_keeps_header_contract() {
    let t = table(vec![
        vec!["1200.00", "45.50", "7.20"],
        vec!["443.10", "12.00", "9.90"],
    ]);
    let md = t.to_markdown();
    assert!(md.starts_with("| 1200.00 | 45.50 | 7.20 |\n"), "{md}");
}

/// A statistical annex grid: a label stub and value columns where every
/// column has a ".." no-data cell and a footnote-marked value. Row 0 is a
/// data row (a header is attached above it later), not the header.
#[test]
fn annex_rows_with_no_data_marks_keep_first_row_as_data() {
    let t = table(vec![
        vec!["Jamaika", "3 317", "18 763^c", "709"],
        vec!["Saint Kitto", "..", "1 709^b", ".."],
        vec!["Arubo", "1 161", "..", "675"],
    ]);
    assert!(!CanvasTable::first_row_is_header(&t.rows), "{:?}", t.rows);
    assert!(t.to_markdown().contains("| Jamaika | 3 317 | 18 763^c | 709 |"), "{}", t.to_markdown());
}

/// INSEE TEF 2020 p24: a header row whose only figure is a footnote call
/// ("2") over a column that holds nothing but a no-data mark ("…") further
/// down. No-data marks alone do not make a value column: the row stays the
/// header.
#[test]
fn no_data_marks_alone_do_not_make_a_value_column() {
    let t = table(vec![
        vec!["", "Population Naissances", "Décès", "2"],
        vec!["1985", "56 444,7 796,1", "560,4", ""],
        vec!["2020", "67 063,7", "\u{2026}", "\u{2026}"],
    ]);
    assert!(CanvasTable::first_row_is_header(&t.rows), "{:?}", t.rows);
}

/// A statistical release's grid whose every value column also carries a
/// margin of error (`± 3.6`) row: those cells are values, so the first data
/// row ("January | 260 | ...") stays data under a synthesized header.
#[test]
fn margin_of_error_rows_keep_first_row_as_data() {
    let t = table(vec![
        vec!["January", "260", "144"],
        vec!["February", "268", "147"],
        vec!["90 percent confidence interval", "\u{b1} 3.6", "\u{b1} 3.0"],
    ]);
    assert!(!CanvasTable::first_row_is_header(&t.rows), "{:?}", t.rows);
}

/// `budget_exhausted` is an additive JSON field: omitted when false so an
/// ordinary conversion's JSON is unchanged, present when true.
#[test]
fn budget_exhausted_is_serialised_only_when_true() {
    let mut r = ConversionResult {
        markdown: String::new(),
        total_pages: 1,
        total_words: 0,
        pages_below_word_floor: 0,
        tables_detected: 0,
        undecodable_glyphs: 0,
        decoded_glyphs: 0,
        duration_us: 0,
        budget_exhausted: false,
        media: Vec::new(),
        blocks: Vec::new(),
        needs_vision_rescue: false,
        rescue_reason: None,
    };
    let v = serde_json::to_value(&r).expect("serialise");
    assert!(
        v.get("budget_exhausted").is_none(),
        "false must be skipped: {v}"
    );
    r.budget_exhausted = true;
    let v = serde_json::to_value(&r).expect("serialise");
    assert_eq!(v.get("budget_exhausted"), Some(&serde_json::Value::Bool(true)));
}

/// A header row of year labels over columns of measured values is the
/// header, even though a bare year reads like a value and a column with no
/// per-column label below it stays numeric all the way down.
#[test]
fn year_labels_over_measured_columns_are_the_header() {
    let t = table(vec![
        vec!["Line", "", "2021", "2022", "2023", "2024", ""],
        vec!["", "", "", "", "", "Q1", ""],
        vec!["1", "Gross output", "6.1", "-2.5", "2.9", "4.4", "1"],
        vec!["2", "Net output", "8.8", "3.0", "-0.6", "5.8", "2"],
    ]);
    let md = t.to_markdown();
    let header: Vec<&str> = md.lines().next().unwrap_or("").split('|').map(str::trim).collect();
    assert_eq!(header, ["", "Line", "", "2021", "2022", "2023", "2024", "", ""], "{md}");
}

/// Guard: a key/value grid whose first value happens to be a year is still
/// headerless (a single year cell is not a header row).
#[test]
fn single_year_value_in_a_key_value_grid_stays_data() {
    let t = table(vec![vec!["Fiscal year", "2024"], vec!["Revenue", "1,234.5"], vec!["Margin", "12.5%"]]);
    let md = t.to_markdown();
    assert!(md.contains("| Fiscal year | 2024 |"), "first row lost into the header:\n{md}");
}
