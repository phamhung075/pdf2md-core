//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Separate header rows: a table whose bold header row sits on its own line
//! (ruled with boxed header cells, or borderless) must render that row as the
//! GFM header row — not fused into the first body row with `<br>`, not pulled
//! out of the table as bold lines above an empty header, and a merged
//! (colspan) group header must stay inside the table. All content is
//! synthetic placeholder text.

use super::*;
use super::regression_tests_common::*;
use super::regression_tests_grid::*;

fn convert_grid(g: &GridSpec) -> String {
    convert_pdf_bytes_to_markdown(&page_pdf(single_grid_content(g)), &ConversionOptions::default())
        .expect("synthetic table pdf must convert")
        .markdown
}

/// The one GFM table in `md`, emphasis stripped.
fn only_table(md: &str) -> Vec<Vec<String>> {
    let mut tables = gfm_tables(md);
    assert_eq!(tables.len(), 1, "expected exactly one table:\n{md}");
    tables.remove(0)
}

/// Assert the header is the table's own GFM header row: row 0 equals the
/// first drawn header row, every drawn row is its own table row (label column
/// in order), and no header label is left outside the table as a loose line.
fn assert_header_row_kept(g: &GridSpec, md: &str) {
    let got = only_table(md);
    let drawn: Vec<&Vec<&str>> = g.header.iter().chain(g.body.iter()).collect();
    assert_eq!(got[0], g.header[0], "GFM header row is not the drawn header row:\n{md}");
    assert_eq!(got.len(), drawn.len(), "a drawn row was fused or dropped:\n{md}");
    for (r, row) in drawn.iter().enumerate() {
        assert_eq!(got[r][0], row[0], "label column out of order at row {r}:\n{md}");
    }
    let outside: Vec<&str> = md.lines().filter(|l| !l.trim_start().starts_with('|')).collect();
    for cell in g.header.iter().flatten().filter(|c| !c.is_empty()) {
        assert!(
            !outside.iter().any(|l| strip_emphasis(l).trim() == *cell),
            "header cell {cell:?} pulled out of the table:\n{md}"
        );
    }
}

/// [`assert_header_row_kept`], plus every cell of the drawn grid in place and
/// no `<br>`-fused cell.
fn assert_header_is_own_row(g: &GridSpec, md: &str) {
    assert_header_row_kept(g, md);
    assert!(!md.contains("<br>"), "header fused into a body row:\n{md}");
    assert_eq!(only_table(md), g.drawn_rows(), "table rows differ from the drawn grid:\n{md}");
}

fn text_grid(ruled: bool, cols: usize, font_size: f64, row_height: f64) -> GridSpec {
    const HEADER: [&str; 5] = ["Fabric Cotton", "Vector Fossil", "Stream", "Border", "Signal Mark"];
    const BODY: [[&str; 5]; 4] = [
        ["Garden", "Frame", "Forest", "Walnut Portal", "Ember"],
        ["Season", "Active Sample", "Compass", "Orbit", "Delta"],
        ["Timber", "Spiral", "Ribbon", "Effort", "Quarry"],
        ["Relay Balance", "Launch Event", "Default", "Period Vector", "Harbor"],
    ];
    GridSpec {
        header: vec![HEADER[..cols].to_vec()],
        body: BODY.iter().map(|r| r[..cols].to_vec()).collect(),
        spans: Vec::new(),
        col_widths: vec![116.0 * font_size / 10.0; cols],
        align: vec![Align::Left; cols],
        ruled,
        font_size,
        row_height,
    }
}

fn numeric_grid(ruled: bool, value_cols: usize) -> GridSpec {
    const HEADER: [&str; 5] = ["Export", "Direct", "Signal", "Balance", "Margin"];
    const BODY: [[&str; 5]; 5] = [
        ["Salmon Orbit", "785.24", "158.94", "742,302.94", "12.50"],
        ["Socket Violet", "156,000.08", "620.08", "-10,000.40", "3.75"],
        ["Simple Figure", "99,000.45", "22,008.54", "368.68", "-41.20"],
        ["Ocean Needle", "-278,000.63", "282,000.06", "-1,024.74", "9.99"],
        ["Filter Period", "620,000.25", "698.30", "633.95", "100.01"],
    ];
    let cols = value_cols + 1;
    let mut col_widths = vec![130.0];
    col_widths.extend(std::iter::repeat(82.0).take(value_cols));
    let mut align = vec![Align::Left];
    align.extend(std::iter::repeat(Align::Right).take(value_cols));
    GridSpec {
        header: vec![HEADER[..cols].to_vec()],
        body: BODY.iter().map(|r| r[..cols].to_vec()).collect(),
        spans: Vec::new(),
        col_widths,
        align,
        ruled,
        font_size: 10.0,
        row_height: 17.0,
    }
}

fn colspan_grid(ruled: bool) -> GridSpec {
    GridSpec {
        header: vec![
            vec!["Jacket", "Relay 2024", "", "Circle 2025", ""],
            vec!["", "Palace", "Simple", "Palace", "Simple"],
        ],
        body: vec![
            vec!["Status Motion", "-422.56", "997.98", "76,000.51", "-1,302.19"],
            vec!["Season Ocean", "854.40", "514,000.03", "811.14", "-445.78"],
            vec!["Fossil Bridge", "217,000.24", "414.36", "611,000.85", "725,313.43"],
            vec!["Balance Custom", "-891,000.60", "673,820.20", "763,020.92", "374,000.43"],
        ],
        spans: vec![(0, 1, 2), (0, 3, 2)],
        col_widths: vec![130.0, 82.0, 82.0, 82.0, 82.0],
        align: vec![Align::Left, Align::Right, Align::Right, Align::Right, Align::Right],
        ruled,
        font_size: 10.0,
        row_height: 17.0,
    }
}

#[test]
fn ruled_text_table_header_row_is_not_fused_into_first_body_row() {
    let g = text_grid(true, 4, 10.0, 17.0);
    assert_header_is_own_row(&g, &convert_grid(&g));
}

#[test]
fn borderless_text_table_header_row_is_not_fused_into_first_body_row() {
    let g = text_grid(false, 3, 10.0, 17.0);
    assert_header_is_own_row(&g, &convert_grid(&g));
}

#[test]
fn text_table_header_row_varied_columns_font_and_pitch() {
    // Different column count, font size and row pitch than the cases above.
    for (ruled, cols, size, pitch) in [(true, 5, 9.0, 15.0), (false, 4, 11.0, 19.0), (true, 3, 12.0, 21.0)] {
        let g = text_grid(ruled, cols, size, pitch);
        assert_header_is_own_row(&g, &convert_grid(&g));
    }
}

fn numeric_grid_sized(ruled: bool, value_cols: usize, font_size: f64, row_height: f64) -> GridSpec {
    let mut g = numeric_grid(ruled, value_cols);
    g.col_widths.iter_mut().for_each(|w| *w *= font_size / 10.0);
    g.font_size = font_size;
    g.row_height = row_height;
    g
}

/// Header labels left-aligned over right-aligned value columns share no ruler
/// with the values; in a ruled table the header must be the table's header
/// row and every value must sit in its own drawn column (no two values of
/// different columns folded into one cell).
#[test]
fn ruled_right_numeric_table_keeps_header_and_value_columns() {
    for (value_cols, size, pitch) in [(3, 10.0, 17.0), (4, 10.0, 17.0), (3, 9.0, 15.0), (2, 12.0, 21.0)] {
        let g = numeric_grid_sized(true, value_cols, size, pitch);
        assert_header_is_own_row(&g, &convert_grid(&g));
    }
}

/// Borderless right-aligned numeric table: the header row is kept inside the
/// table. Only the header is asserted here; the value columns are pinned by
/// the ignored test below.
#[test]
fn borderless_right_numeric_table_keeps_bold_header_inside_table() {
    for value_cols in [2, 3] {
        let g = numeric_grid(false, value_cols);
        assert_header_row_kept(&g, &convert_grid(&g));
    }
}

/// KNOWN DEFECT (open): without drawn rules, right-aligned values of varying
/// width are bucketed by their start x against word-gap ruler midpoints, so
/// two values of adjacent columns can fold into one cell
/// (`158.94<br>742,302.94`). The eval's `table_borderless_right_numeric` doc
/// happens to avoid this geometry. Un-ignore once the borderless column model
/// buckets right-aligned values by their right edge.
#[test]
#[ignore = "open defect: borderless right-aligned value columns fold values"]
fn borderless_right_numeric_table_keeps_value_columns() {
    for (value_cols, size, pitch) in [(3, 10.0, 17.0), (2, 11.0, 19.0)] {
        let g = numeric_grid_sized(false, value_cols, size, pitch);
        assert_header_is_own_row(&g, &convert_grid(&g));
    }
}

#[test]
fn colspan_group_header_rows_stay_inside_table() {
    for ruled in [true, false] {
        let g = colspan_grid(ruled);
        assert_header_is_own_row(&g, &convert_grid(&g));
    }
}
