//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Line-numbered dense statistical tables (national-accounts style): every
//! table must come out as one GFM table — `number | label | values | number`
//! rows, the two-level header inside the table, section rows label-only, a
//! wrapped label joined, dotted placeholder cells empty and every value
//! (negatives included) kept exactly. All content is synthetic.

use super::*;
use super::regression_tests_grid::gfm_tables;
use super::regression_tests_leader_grid::stat_pages_pdf;
use super::regression_tests_numbered_grid::*;

const QUARTERS: [&str; 4] = ["Q1", "Q2", "Q3", "Q4"];

fn values(r: usize, n: usize) -> Vec<String> {
    (0..n).map(|c| num_value(r, c)).collect()
}

/// Three single-column years, then a one-quarter group, `full` four-quarter
/// groups and a three-quarter group.
fn header(full: usize) -> (Vec<&'static str>, Vec<(&'static str, Vec<&'static str>)>) {
    const YEARS: [&str; 6] = ["2019", "2020", "2021", "2022", "2023", "2024"];
    let mut groups = vec![(YEARS[0], vec![QUARTERS[3]])];
    for y in &YEARS[1..=full] {
        groups.push((*y, QUARTERS.to_vec()));
    }
    groups.push((YEARS[full + 1], QUARTERS[..3].to_vec()));
    (vec!["2020", "2021", "2022"], groups)
}

/// A release-style table body: bold aggregate rows, indented components,
/// a dotted-placeholder row, a wrapped label and two section rows.
fn body(n: usize, wrapped: bool) -> Vec<NumRow> {
    let data = |r: usize, level: usize, label: &'static str, bold: bool| NumRow::Data { level, label, values: values(r, n), bold };
    let mut rows = vec![
        data(0, 0, "Synthetic gross output", true),
        data(1, 0, "Household outlays", true),
        data(2, 1, "Durable items", false),
        data(3, 2, "Long-lived tools", false),
        data(4, 1, "Services", false),
        NumRow::Filled { level: 1, label: "Change in stock holdings" },
        data(5, 0, "Outside trade balance", true),
        data(6, 1, "Shipments out", false),
        data(7, 1, "Shipments in", false),
    ];
    if wrapped {
        rows.push(NumRow::Wrapped { level: 0, first: "Public outlays on synthetic", rest: "services and works", values: values(8, n) });
    }
    rows.extend([
        NumRow::Section("Addenda:"),
        data(9, 1, "Average of output measures", false),
        data(10, 1, "Final sales of output", false),
        NumRow::Section("Nominal measures:"),
        data(11, 1, "Gross output", false),
        data(12, 1, "Net output", false),
    ]);
    rows
}

fn spec(full_groups: usize, font_size: f64, col_em: f64, zebra: bool, numbered: bool) -> NumSpec {
    let (annual, groups) = header(full_groups);
    let n = annual.len() + groups.iter().map(|(_, q)| q.len()).sum::<usize>();
    NumSpec { annual, groups, rows: body(n, numbered), font_size, col_em, zebra, numbered }
}

fn convert(spec: &NumSpec) -> String {
    convert_pdf_bytes_to_markdown(&stat_pages_pdf(&[num_page_content(spec)]), &ConversionOptions::default())
        .expect("synthetic numbered table pdf must convert")
        .markdown
}

/// Assert `md` carries exactly the expected grid of `spec` as one table.
fn assert_num_table(spec: &NumSpec, md: &str) {
    let tables = gfm_tables(md);
    assert_eq!(tables.len(), 1, "expected exactly one table:\n{md}");
    let got = &tables[0];
    assert!(!md.contains("<br>"), "two lines fused into one cell:\n{md}");
    assert!(!got.iter().flatten().any(|c| c.contains("...")), "placeholder dots left in a cell:\n{md}");
    let expected = spec.expected_rows();
    let widths: Vec<usize> = got.iter().map(Vec::len).collect();
    assert!(widths.iter().all(|&w| w == expected[0].len()), "column count {widths:?}, want {}:\n{md}", expected[0].len());
    assert_eq!(*got, expected, "table differs from the drawn grid:\n{md}");
}

/// The release layout itself: 19 value columns at 6.5pt with ~4.5pt gaps,
/// zebra shading, numbers on both edges.
#[test]
fn numbered_dense_table_nineteen_columns_zebra() {
    let spec = spec(3, 6.5, 3.0, true, true);
    assert_eq!(spec.value_cols(), 19);
    assert_num_table(&spec, &convert(&spec));
}

/// Other sizes, pitches and column counts, with and without shading.
#[test]
fn numbered_dense_table_varied_sizes_and_pitches() {
    for (full, size, col_em, zebra) in [(2, 7.0, 2.9, false), (1, 6.0, 3.2, true), (4, 5.5, 3.0, true)] {
        let spec = spec(full, size, col_em, zebra, true);
        assert_num_table(&spec, &convert(&spec));
    }
}

/// The same dense grid without line numbers keeps the label as its first
/// column: no number column is invented.
#[test]
fn unnumbered_dense_table_has_no_number_columns() {
    for (full, size) in [(3, 6.5), (2, 7.5)] {
        let spec = spec(full, size, 3.0, true, false);
        assert_num_table(&spec, &convert(&spec));
    }
}
