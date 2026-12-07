//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Dot-leader statistical tables (government / financial outlook reports): the
//! label column must come out without its leader dots, every value — including
//! the first one, which sits a word space after the last dot — in its own
//! column, the two-level header inside the table (group row as the GFM header
//! row, per-column labels as the next row) and `-` placeholders in place. On a
//! multi-page report the per-column header labels must survive on every page.
//! All content is synthetic placeholder text.

use super::*;
use super::regression_tests_common::*;
use super::regression_tests_grid::gfm_tables;
use super::regression_tests_leader_grid::*;

/// Number of trailing value columns a member row leaves as `-`.
const MEMBER_DASH_COLS: usize = 5;
/// Among the trailing placeholders, the column this far from the end keeps a value.
const DASH_KEPT_FROM_END: usize = 3;
/// Pages of the multi-page report.
const REPORT_PAGES: usize = 4;

fn quarters(groups: &[(&'static str, usize)], year_labels: &[&'static str]) -> Vec<&'static str> {
    const Q: [&str; 4] = ["Q1", "Q2", "Q3", "Q4"];
    let mut sub = Vec::new();
    for (label, n) in groups {
        if *label == "Year" {
            sub.extend(year_labels.iter().take(*n));
        } else {
            sub.extend(Q.iter().take(*n));
        }
    }
    sub
}

fn values(r: usize, cols: usize, digits: u32, dashes: usize) -> Vec<String> {
    (0..cols)
        .map(|c| {
            // Trailing placeholders with one real value among them (an annual
            // figure between missing quarterly forecasts).
            if dashes > 0 && c + dashes >= cols && c + DASH_KEPT_FROM_END != cols {
                "-".to_string()
            } else {
                synth_value(r, c, digits)
            }
        })
        .collect()
}

fn row(level: usize, label: &'static str, values: Vec<String>, leader: bool, bold: bool, gap: bool) -> StatRow {
    StatRow { level, label, values, leader, bold, gap_before: gap }
}

/// An outlook-style table over `groups`, with a bold world total, two group
/// totals (the second drawn without a leader), a member block with `-`
/// placeholders in its trailing columns, and a second group block.
fn stat_spec(groups: Vec<(&'static str, usize)>, font_size: f64, leader: Leader, leader_gap: f64) -> StatSpec {
    let sub = quarters(&groups, &["2025", "2026", "2027"]);
    let n = sub.len();
    let dashes = MEMBER_DASH_COLS.min(n - 2);
    StatSpec {
        groups,
        sub,
        section: Some("Synthetic fuel output (a)"),
        rows: vec![
            row(1, "World total", values(0, n, 3, 0), true, true, false),
            row(2, "Alliance total (b)", values(1, n, 2, 0), true, false, false),
            row(2, "Harbor excluding Delta", values(2, n, 2, 0), true, false, false),
            row(2, "Union total (c)", values(3, n, 2, 0), false, true, true),
            row(3, "Amber", values(4, n, 1, dashes), true, false, false),
            row(3, "Basin (North)", values(5, n, 1, dashes), true, false, false),
            row(3, "Cedar Field", values(6, n, 2, dashes), true, false, false),
            row(2, "Alliance other members total", values(7, n, 2, 0), true, true, true),
            row(3, "Orchid", values(8, n, 1, 0), true, false, false),
            row(3, "South Meadow", values(9, n, 1, 0), true, false, false),
        ],
        font_size,
        leader,
        leader_gap,
        header_gap_rows: 0.0,
    }
}

fn convert_pages(contents: &[String]) -> String {
    convert_pdf_bytes_to_markdown(&stat_pages_pdf(contents), &ConversionOptions::default())
        .expect("synthetic statistical table pdf must convert")
        .markdown
}

/// Assert `md` carries exactly the expected statistical grid of `spec`.
fn assert_stat_table(spec: &StatSpec, md: &str) {
    let tables = gfm_tables(md);
    assert_eq!(tables.len(), 1, "expected exactly one table:\n{md}");
    let got = &tables[0];
    assert!(!md.contains("<br>"), "two values fused into one cell:\n{md}");
    assert!(
        !got.iter().flatten().any(|c| c.contains("....")),
        "leader dots left in a cell:\n{md}"
    );
    let outside: Vec<&str> = md.lines().filter(|l| !l.trim_start().starts_with('|')).collect();
    for label in spec.sub.iter().chain(spec.groups.iter().map(|(g, _)| g)) {
        assert!(
            !outside.iter().any(|l| strip_emphasis(l).split_whitespace().any(|w| w == *label)),
            "header label {label:?} left outside the table:\n{md}"
        );
    }
    assert_eq!(*got, spec.expected_rows(), "table differs from the drawn grid:\n{md}");
}

#[test]
fn leader_table_fifteen_columns_small_font_tight_leader() {
    // The outlook shape: 3 quarterly groups + 3 year columns, 5pt, leader
    // ending one word space before the widest first value.
    let groups = vec![("2025", 4), ("2026", 4), ("2027", 4), ("Year", 3)];
    let spec = stat_spec(groups, 5.0, Leader::Full, 1.0);
    assert_stat_table(&spec, &convert_pages(&[stat_page_content(&spec)]));
}

#[test]
fn leader_table_per_glyph_dots_varied_columns_and_sizes() {
    for (groups, size, gap) in [
        (vec![("2025", 4), ("2026", 4), ("Year", 2)], 6.5, 2.5),
        (vec![("2026", 3), ("2027", 3)], 8.0, 1.5),
    ] {
        let spec = stat_spec(groups, size, Leader::PerGlyph, gap);
        assert_stat_table(&spec, &convert_pages(&[stat_page_content(&spec)]));
    }
}

#[test]
fn leader_table_short_leaders_varied_lengths() {
    for (dots, size) in [(6usize, 5.5), (14, 7.0)] {
        let groups = vec![("2025", 4), ("2026", 4), ("Year", 2)];
        let spec = stat_spec(groups, size, Leader::Short(dots), 2.0);
        assert_stat_table(&spec, &convert_pages(&[stat_page_content(&spec)]));
    }
}

/// The header set off from the body by a blank row, with no section label
/// between them, is still the table's header.
#[test]
fn leader_table_header_above_a_blank_row() {
    for (groups, size) in [(vec![("2025", 4), ("2026", 4), ("Year", 2)], 6.6), (vec![("2026", 3), ("2027", 3)], 9.0)] {
        let mut spec = stat_spec(groups, size, Leader::Full, 2.0);
        spec.section = None;
        spec.header_gap_rows = 1.0;
        assert_stat_table(&spec, &convert_pages(&[stat_page_content(&spec)]));
    }
}

/// A report repeats the same per-column labels ("Q1", ...) at the top of every
/// page's table (each page covering different years, so the tables are not one
/// continued table). Those labels must stay in each page's table, never be
/// dropped as running page furniture on the later pages.
#[test]
fn leader_table_header_survives_on_every_page_of_a_report() {
    const YEARS: [&str; REPORT_PAGES + 2] = ["2021", "2022", "2023", "2024", "2025", "2026"];
    let specs: Vec<StatSpec> = (0..REPORT_PAGES)
        .map(|p| {
            let groups = vec![(YEARS[p], 4), (YEARS[p + 1], 4), (YEARS[p + 2], 4), ("Year", 3)];
            let mut spec = stat_spec(groups, 5.0, Leader::PerGlyph, 1.0);
            spec.sub = quarters(&spec.groups, &YEARS[p..p + 3]);
            spec
        })
        .collect();
    let pages: Vec<String> = specs.iter().map(stat_page_content).collect();
    let md = convert_pages(&pages);
    let tables = gfm_tables(&md);
    assert_eq!(tables.len(), REPORT_PAGES, "one table per page expected:\n{md}");
    for (p, (t, spec)) in tables.iter().zip(&specs).enumerate() {
        assert_eq!(t[..2], spec.expected_rows()[..2], "page {} lost a header label:\n{md}", p + 1);
    }
}

/// Guard: a table of contents (one page number after each leader) is not a
/// statistical table and must stay prose.
#[test]
fn toc_with_dot_leaders_is_not_a_table() {
    let size = 10.0;
    let entries = [("1  Overview", "3"), ("2  Methods", "7"), ("3  Results", "12"), ("4  Outlook", "19")];
    let mut content = String::new();
    content.push_str("BT /F2 14 Tf 1 0 0 1 72 740 Tm (Contents) Tj ET\n");
    for (i, (title, page)) in entries.iter().enumerate() {
        let y = 710.0 - 16.0 * i as f64;
        let start = 72.0 + text_width(title, size) + 4.0;
        let end = 500.0;
        let n = ((end - start) / (0.278 * size)).floor() as usize;
        content.push_str(&format!("BT /F1 {size} Tf 1 0 0 1 72 {y} Tm ({title}) Tj ET\n"));
        content.push_str(&format!("BT /F1 {size} Tf 1 0 0 1 {start:.2} {y} Tm ({}) Tj ET\n", ".".repeat(n)));
        content.push_str(&format!("BT /F1 {size} Tf 1 0 0 1 510 {y} Tm ({page}) Tj ET\n"));
    }
    let md = convert_pages(&[content]);
    assert!(gfm_tables(&md).is_empty(), "a table of contents was tabled:\n{md}");
    assert!(md.contains("Overview") && md.contains("Outlook"), "TOC text lost:\n{md}");
}
