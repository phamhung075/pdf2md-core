// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A table split by a page break whose continuation repeats neither caption
//! nor header. A central bank's projections table ends one page under its
//! period header, and the next page opens straight on more body rows (a stub
//! label and the same value cells, in the same column positions), with the
//! table's sources line under them. Its first body row was read as a header,
//! so the two halves were emitted as two tables. The continuation is merged
//! only when nothing stands between the two halves and the columns line up;
//! a caption, heading or paragraph between them, a table that does not end
//! its page, another column count or shifted columns keep two tables. All
//! content is synthetic.

use super::regression_tests_common::*;
use super::regression_tests_common2::convert_synth;

/// Body size of the table text.
const SIZE: f64 = 9.0;
/// Helvetica advance of a digit and of a period, 1/1000 em.
const DIGIT_W: f64 = 556.0;
const POINT_W: f64 = 278.0;
/// Left edge of the stub column.
const STUB_X: f64 = 60.0;
/// Right edge of the first value column, and the value column pitch.
const FIRST_RIGHT: f64 = 300.0;
const PITCH: f64 = 70.0;
/// Value columns of the table.
const VALUE_COLS: usize = 4;
/// Baselines: the caption, the header row, the first body row of each page,
/// and the row pitch.
const CAPTION_Y: f64 = 780.0;
const HEADER_Y: f64 = 750.0;
const FIRST_ROW_Y: f64 = 725.0;
const ROW_PITCH: f64 = 18.0;
/// A shift of the continuation's columns that no page layout aligns.
const MISALIGN_SHIFT: f64 = 90.0;
/// Rows on the first and the second page.
const FIRST_ROWS: usize = 8;
const SECOND_ROWS: usize = 6;

const CAPTION: &str = "Table 1.D: Synthetic projections of the model";
const HEADERS: [&str; 4] = ["2023", "2024", "2025", "2026"];
const SOURCES: &str = "Sources: Synthetic statistics office and model calculations.";

/// Width of a value string in points.
fn width(v: &str) -> f64 {
    v.chars().map(|c| if c.is_ascii_digit() { DIGIT_W } else { POINT_W }).sum::<f64>() / 1000.0 * SIZE
}

fn text(x: f64, y: f64, s: &str) -> String {
    format!("BT /F1 1 Tf {SIZE} 0 0 {SIZE} {x:.2} {y:.2} Tm ({}) Tj ET", pdf_string(s))
}

/// A right-aligned value in column `c` (0-based value column), the whole
/// table shifted right by `shift`.
fn value(c: usize, y: f64, v: &str, shift: f64) -> String {
    text(FIRST_RIGHT + PITCH * c as f64 - width(v) + shift, y, v)
}

/// Value of row `r`, column `c`: a distinct one-decimal number.
fn cell(r: usize, c: usize) -> String {
    format!("{}.{}", 1 + r + c, (3 * r + c) % 10)
}

/// Body row `r` at baseline `y` with `cols` value columns.
fn body_row(r: usize, y: f64, cols: usize, shift: f64) -> Vec<String> {
    let mut ops = vec![text(STUB_X + shift, y, &format!("Synthetic indicator {r}"))];
    ops.extend((0..cols).map(|c| value(c, y, &cell(r, c), shift)));
    ops
}

/// The first page: caption, period header and the first rows, then
/// optionally a paragraph under the table.
fn first_page(paragraph_after: bool) -> String {
    let mut ops = vec![text(STUB_X, CAPTION_Y, CAPTION)];
    ops.extend(HEADERS.iter().enumerate().map(|(c, h)| value(c, HEADER_Y, h, 0.0)));
    for r in 0..FIRST_ROWS {
        ops.extend(body_row(r, FIRST_ROW_Y - ROW_PITCH * r as f64, VALUE_COLS, 0.0));
    }
    if paragraph_after {
        let y = FIRST_ROW_Y - ROW_PITCH * (FIRST_ROWS + 2) as f64;
        ops.push(text(STUB_X, y, "The projections above assume a synthetic path for the policy rate."));
    }
    ops.join("\n")
}

/// The second page: an optional line above the rows, then the rows of the
/// continuation (`cols` value columns, shifted by `shift`) and the sources.
fn second_page(lead: Option<&str>, cols: usize, shift: f64) -> String {
    let mut ops = Vec::new();
    if let Some(line) = lead {
        ops.push(text(STUB_X, CAPTION_Y, line));
    }
    for k in 0..SECOND_ROWS {
        let r = FIRST_ROWS + k;
        ops.extend(body_row(r, FIRST_ROW_Y - ROW_PITCH * k as f64, cols, shift));
    }
    let y = FIRST_ROW_Y - ROW_PITCH * (SECOND_ROWS + 1) as f64;
    ops.push(text(STUB_X, y, SOURCES));
    ops.join("\n")
}

/// Count of GFM separator rows: one per emitted table.
fn tables(md: &str) -> usize {
    md.lines().filter(|l| l.starts_with("| ---")).count()
}

/// Every value of every row survives, whatever the merge did.
fn assert_all_values(md: &str, cols: usize) {
    for r in 0..FIRST_ROWS + SECOND_ROWS {
        let n = if r < FIRST_ROWS { VALUE_COLS } else { cols };
        for c in 0..n {
            assert!(md.contains(&cell(r, c)), "value {} of row {r} kept:\n{md}", cell(r, c));
        }
    }
}

#[test]
fn a_headerless_continuation_joins_the_table_it_continues() {
    let md = convert_synth(&[first_page(false), second_page(None, VALUE_COLS, 0.0)]);
    assert_eq!(tables(&md), 1, "one table across the page break:\n{md}");
    assert_all_values(&md, VALUE_COLS);
    let header = md.find("| 2023 | 2024 | 2025 | 2026 |").expect("header");
    let last_first = md.find(&format!("Synthetic indicator {}", FIRST_ROWS - 1)).expect("last row of page 1");
    let first_second = md.find(&format!("Synthetic indicator {FIRST_ROWS} |")).expect("first row of page 2");
    assert!(header < last_first && last_first < first_second, "rows stay in order under the header:\n{md}");
    let continued = md.lines().find(|l| l.contains(&format!("Synthetic indicator {FIRST_ROWS} |"))).unwrap_or_default();
    let line_after = md.lines().skip_while(|l| *l != continued).nth(1).unwrap_or_default();
    assert!(!line_after.starts_with("| ---"), "the continuation's first row is a body row:\n{md}");
    assert!(md.find(SOURCES).is_some_and(|s| s > first_second), "the sources line stays after the table:\n{md}");
}

#[test]
fn a_continuation_with_another_column_count_stays_apart() {
    let md = convert_synth(&[first_page(false), second_page(None, VALUE_COLS - 1, 0.0)]);
    assert_eq!(tables(&md), 2, "different column counts are two tables:\n{md}");
    assert_all_values(&md, VALUE_COLS - 1);
}

#[test]
fn a_continuation_with_shifted_columns_stays_apart() {
    let md = convert_synth(&[first_page(false), second_page(None, VALUE_COLS, MISALIGN_SHIFT)]);
    assert_eq!(tables(&md), 2, "columns that do not line up are two tables:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

#[test]
fn a_caption_or_heading_above_the_next_rows_keeps_two_tables() {
    for lead in ["Table 1.E: Synthetic risks to the projections", "Annex: synthetic supplementary indicators"] {
        let md = convert_synth(&[first_page(false), second_page(Some(lead), VALUE_COLS, 0.0)]);
        assert_eq!(tables(&md), 2, "{lead:?} opens another table:\n{md}");
        assert_all_values(&md, VALUE_COLS);
    }
}

#[test]
fn a_paragraph_above_the_next_rows_keeps_two_tables() {
    let lead = "The second set of synthetic indicators is shown in the table below for comparison.";
    let md = convert_synth(&[first_page(false), second_page(Some(lead), VALUE_COLS, 0.0)]);
    assert_eq!(tables(&md), 2, "a paragraph between the halves keeps two tables:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

#[test]
fn a_table_that_does_not_end_its_page_is_not_continued() {
    let md = convert_synth(&[first_page(true), second_page(None, VALUE_COLS, 0.0)]);
    assert_eq!(tables(&md), 2, "a paragraph under the first table ends it:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

/// A second page that opens on a new table without a caption: a header row of
/// `stub` and `labels`, then body rows in the first table's columns.
fn new_table_page(stub: &str, labels: [&str; VALUE_COLS]) -> String {
    let mut ops = vec![text(STUB_X, HEADER_Y, stub)];
    ops.extend(labels.iter().enumerate().map(|(c, l)| value(c, HEADER_Y, l, 0.0)));
    for k in 0..SECOND_ROWS {
        ops.extend(body_row(FIRST_ROWS + k, FIRST_ROW_Y - ROW_PITCH * k as f64, VALUE_COLS, 0.0));
    }
    ops.join("\n")
}

#[test]
fn a_header_row_of_numbers_opens_a_new_table() {
    for stub in ["Region", "Industry sector"] {
        for labels in [
            ["2019", "2020", "2021", "2022"],
            ["2023", "2024", "2025", "2026"],
            ["2018-19", "2019-20", "2020-21", "2021-22"],
            ["(1)", "(2)", "(3)", "(4)"],
            ["18-24", "25-34", "35-44", "45-54"],
            ["10%", "25%", "50%", "90%"],
        ] {
            let md = convert_synth(&[first_page(false), new_table_page(stub, labels)]);
            assert_eq!(tables(&md), 2, "{stub:?} {labels:?} heads a table of its own:\n{md}");
            assert_all_values(&md, VALUE_COLS);
        }
    }
}

/// A filled rectangle between the baselines `y0` and `y1`.
fn figure(y0: f64, y1: f64) -> String {
    format!("0.8 g {STUB_X} {y0} 450 {} re f 0 g", y1 - y0)
}

/// The continuation rows alone, the first one at baseline `y`.
fn rows_from(y: f64) -> String {
    (0..SECOND_ROWS).flat_map(|k| body_row(FIRST_ROWS + k, y - ROW_PITCH * k as f64, VALUE_COLS, 0.0)).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_figure_without_text_above_the_next_rows_keeps_two_tables() {
    // A tall figure, and a small one that leaves the rows near the page top.
    for (bottom, rows_y) in [(420.0, 380.0), (735.0, 715.0)] {
        let page = format!("{}\n{}", figure(bottom, 780.0), rows_from(rows_y));
        let md = convert_synth(&[first_page(false), page]);
        assert_eq!(tables(&md), 2, "a figure down to {bottom} separates the tables:\n{md}");
        assert_all_values(&md, VALUE_COLS);
    }
}

#[test]
fn rows_that_start_far_down_the_page_are_not_a_continuation() {
    let md = convert_synth(&[first_page(false), rows_from(380.0)]);
    assert_eq!(tables(&md), 2, "a continuation opens its page:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

#[test]
fn a_figure_without_text_under_the_first_table_ends_it() {
    let page1 = format!("{}\n{}", first_page(false), figure(200.0, 540.0));
    let md = convert_synth(&[page1, second_page(None, VALUE_COLS, 0.0)]);
    assert_eq!(tables(&md), 2, "a figure under the first table ends it:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

#[test]
fn rules_and_row_shading_do_not_separate_the_halves() {
    let head_rule = "60 800 450 1.5 re f";
    let shading = format!("0.9 g {STUB_X} {} 450 {ROW_PITCH} re f 0 g", FIRST_ROW_Y - 5.0);
    let last_y = FIRST_ROW_Y - ROW_PITCH * (FIRST_ROWS - 1) as f64;
    let page1 = format!("60 {} 450 1.5 re f\n{}", last_y - 8.0, first_page(false));
    let page2 = format!("{head_rule}\n{shading}\n{}", second_page(None, VALUE_COLS, 0.0));
    let md = convert_synth(&[page1, page2]);
    assert_eq!(tables(&md), 1, "rules and shading belong to the table and the page head:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}

#[test]
fn a_running_head_band_over_the_tables_top_rule_is_not_a_figure() {
    // A 21 pt band, then 14 pt lower the thin rule on the table's top edge.
    let page2 = format!("0.9 g 60 756 450 21.5 re f 0 g\n60 741 450 0.7 re f\n{}", second_page(None, VALUE_COLS, 0.0));
    let md = convert_synth(&[first_page(false), page2]);
    assert_eq!(tables(&md), 1, "the band is page furniture, the rule the table's edge:\n{md}");
    assert_all_values(&md, VALUE_COLS);
}
