//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A year in a table stub with a raised footnote marker (a series break noted
//! on the year it happened) keeps its value: the marker renders as a
//! superscript (`1995$^{10}$`) instead of being glued into another number
//! (`199510`). Guards: a 6-digit value set at the baseline stays whole, a
//! raised digit after a non-year number keeps the glued reading, and a year
//! in prose keeps its rendering. All content is synthetic.

use super::regression_tests_charts::{convert, Page, BODY};
use super::regression_tests_common::*;
use super::regression_tests_footnoted_years::footnoted_years_page;

const SIZE: f64 = 7.0;
const MARK_SIZE: f64 = 4.5;
const MARK_RISE: f64 = 2.6;
const PITCH: f64 = 12.0;
const STUB_X: f64 = 72.0;
const COL_RULES: [f64; 3] = [130.0, 200.0, 270.0];
const RIGHT: f64 = 340.0;

/// First non-empty cell (the stub) of every table row.
fn stub_cells(md: &str) -> Vec<String> {
    parse_gfm_tables(md).iter().flatten().flat_map(|r| r.iter().find(|c| !c.is_empty()).cloned()).collect()
}

#[test]
fn raised_marker_on_a_stub_year_is_a_superscript() {
    let md = convert(&footnoted_years_page());
    let stubs = stub_cells(&md);
    for want in ["1999$^{9}$", "1995$^{10}$", "1994$^{11}$", "1993$^{12}$", "1992$^{13}$", "1998", "1991"] {
        assert!(stubs.iter().any(|c| c == want), "stub {want} missing in {stubs:?}:\n{md}");
    }
    for glued in ["19999", "199510", "199411", "199312", "199213"] {
        assert!(!md.contains(glued), "marker glued into {glued}:\n{md}");
    }
}

/// A column-ruled table whose stub cells are drawn as `(stub, raised mark)`.
fn stub_table(rows: &[(&str, &str, &str)]) -> Page {
    let mut p = Page::default();
    p.text(false, 10.0, STUB_X, 700.0, "Table 4. Placeholder sample counts by row label");
    let top = 680.0;
    let bottom = top - PITCH * (rows.len() as f64 + 1.0);
    p.line(STUB_X - 2.0, top, RIGHT, top);
    for &x in &COL_RULES {
        p.line(x, top, x, bottom);
    }
    p.centred(SIZE, 0.5 * (COL_RULES[0] + COL_RULES[1]), top - 9.0, "Count");
    p.centred(SIZE, 0.5 * (COL_RULES[1] + COL_RULES[2]), top - 9.0, "Share");
    p.centred(SIZE, 0.5 * (COL_RULES[2] + RIGHT), top - 9.0, "Total");
    let mut y = top - 9.0 - PITCH;
    for &(stub, mark, value) in rows {
        p.runs(STUB_X, y, &[(SIZE, 0.0, stub), (MARK_SIZE, MARK_RISE, mark)]);
        p.right(SIZE, COL_RULES[1] - 4.0, y, value);
        p.right(SIZE, COL_RULES[2] - 4.0, y, "4.5");
        p.right(SIZE, RIGHT - 4.0, y, "100");
        y -= PITCH;
    }
    p.line(STUB_X - 2.0, bottom, RIGHT, bottom);
    p
}

#[test]
fn year_marker_in_a_column_ruled_stub_is_a_superscript() {
    let md = convert(&stub_table(&[("2021", "", "1,200"), ("2020", "1", "1,150"), ("2019", "", "1,100"), ("1987", "14", "900")]));
    let stubs = stub_cells(&md);
    assert!(stubs.iter().any(|c| c == "2020$^{1}$"), "2020 marker: {stubs:?}\n{md}");
    assert!(stubs.iter().any(|c| c == "1987$^{14}$"), "1987 marker: {stubs:?}\n{md}");
    assert!(!md.contains("20201") && !md.contains("198714"), "marker glued:\n{md}");
}

#[test]
fn baseline_six_digit_value_and_non_year_numbers_keep_their_reading() {
    let rows = [("199510", "", "1,200"), ("2,500", "1", "1,150"), ("1234", "5", "1,100"), ("2100", "2", "900"), ("1799", "3", "800")];
    let md = convert(&stub_table(&rows));
    let stubs = stub_cells(&md);
    for want in ["199510", "2,5001", "12345", "21002", "17993"] {
        assert!(stubs.iter().any(|c| c == want), "stub {want} changed: {stubs:?}\n{md}");
    }
    assert!(!md.contains("^{"), "a non-year number got a superscript:\n{md}");
}

#[test]
fn year_with_a_marker_in_prose_keeps_its_rendering() {
    let mut p = Page::default();
    let y = 700.0;
    p.runs(72.0, y, &[(BODY, 0.0, "Income rose between 2022 and 2023."), (BODY * 0.6, BODY * 0.35, "10"), (BODY, 0.0, " The series broke in")]);
    p.text(false, BODY, 72.0, y - 12.0, "the sample year and was restated for every later release of the report.");
    let md = convert(&p);
    assert!(md.contains("2023.$^{10}$"), "prose marker:\n{md}");
}

/// A data value equal to a glued stub year (`19999`) sits above the marked
/// stub: the marker rewrites its own row's stub, not the first equal token.
#[test]
fn year_marker_rewrites_its_own_row_not_an_equal_value_above() {
    let md = convert(&stub_table(&[("2021", "", "19999"), ("1999", "9", "1,000")]));
    let rows: Vec<Vec<String>> = parse_gfm_tables(&md).into_iter().flatten().collect();
    let row = |stub: &str| rows.iter().find(|r| r.first().is_some_and(|c| c == stub)).cloned();
    let first = row("2021").unwrap_or_else(|| panic!("row 2021 missing:\n{md}"));
    assert!(first.iter().any(|c| c == "19999"), "value above rewritten: {first:?}\n{md}");
    let second = row("1999$^{9}$").unwrap_or_else(|| panic!("row 1999 not marked:\n{md}"));
    assert!(second.iter().any(|c| c == "1,000"), "row 1999 lost its value: {second:?}\n{md}");
}
