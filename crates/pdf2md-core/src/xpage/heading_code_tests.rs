// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic tests for the coded-heading rule of the cross-page table merge:
//! a statistical release titling each table with a code heading (`# F.101
//! Households ...`, the Fed's Z.1) starts a new table under every new code,
//! even where the unit lines under two titles differ (no parallel title
//! block) and every table repeats the same period header.

use super::heading_code::heading_code;
use super::merge_continuation_tables;

const HEADER: &str = "| | | | 2023 | | 2024 |\n| --- | --- | --- | --- | --- | --- |\n| | 2022 | 2023 | Q1 | Q2 | Q1 |\n";

fn run(pages: &[&str]) -> String {
    let mut v: Vec<(u32, String)> = pages.iter().enumerate().map(|(i, c)| (i as u32 + 1, c.to_string())).collect();
    merge_continuation_tables(&mut v);
    v.iter().map(|(_, c)| c.as_str()).collect::<Vec<&str>>().join("\n")
}

fn coded_page(title: &str, unit: &str, row: &str) -> String {
    format!("**12** Z.1, December 12, 2024\n\n# {title}\n{unit}\n\n{HEADER}| {row} | 1.0 | 2.0 | 3.0 | 4.0 | 5.0 |\n\n(1) Footnote.\n")
}

/// Z.1 pp25-30: `B.1` (levels, amounts outstanding) then `F.2` (flows, annual
/// rates) under the same period header. Their unit lines differ, so no
/// parallel title block parted them and `F.2`'s rows were appended to `B.1`.
#[test]
fn a_table_under_a_new_code_heading_is_a_new_table() {
    let p1 = coded_page("B.1 Derivation of U.S. Net Wealth", "Billions of dollars; amounts outstanding end of period", "1 Net wealth");
    let p2 = coded_page("F.2 Distribution of Gross Domestic Product (1)", "Billions of dollars; quarterly figures are seasonally adjusted annual rates", "1 Gross domestic product");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | | 2023 | | 2024 |").count(), 2, "{md}");
    let title = md.find("# F.2 Distribution").expect("title kept");
    assert!(md.find("| 1 Gross domestic product |").expect("row kept") > title, "F.2 row moved above its title:\n{md}");
}

/// The same code heading repeated over the next page's table is the table
/// continued: it still merges.
#[test]
fn a_table_under_the_same_code_heading_is_merged() {
    let p1 = coded_page("S.2.a Households and Nonprofit Organizations", "Billions of dollars", "1 Income");
    let p2 = coded_page("S.2.a Households and Nonprofit Organizations (continued)", "Billions of dollars; amounts outstanding", "59 Assets");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | | 2023 | | 2024 |").count(), 1, "{md}");
}

/// Code headings: a heading line opening with a letter code, a dot and a
/// number (more dotted parts allowed), then a title. The running header
/// `Z.1, December 12, 2024` (its code followed by a comma), a numbered
/// section (`2.1`, `A.1.`), letters only (`U.S.`, `E.U`), no letters (`.5`), a plain line and a
/// code with no title are none.
#[test]
fn code_headings_are_read_only_from_titled_heading_lines() {
    let cases: [(&str, Option<&str>); 11] = [
        ("# F.101 Households and Nonprofit Organizations (1)", Some("f.101")),
        ("## B.101.h Balance Sheet of Households", Some("b.101.h")),
        ("# L.6 Assets and Liabilities", Some("l.6")),
        ("## Z.1, December 12, 2024 **11**", None),
        ("# 2.1 Results", None),
        ("F.101 Households and Nonprofit Organizations", None),
        ("# F.101", None),
        ("# U.S. Net Wealth", None),
        ("# E.U Accounts", None),
        ("# A.1. Introduction", None),
        ("# .5 Percent", None),
    ];
    for (line, code) in cases {
        assert_eq!(heading_code(line).as_deref(), code, "{line}");
    }
}

/// The code heading nearest above the table names it: a page that ends
/// another table's notes under its code heading, then repeats the open
/// table's code over its continuation, continues the open table.
#[test]
fn the_code_heading_nearest_the_table_names_it() {
    let p1 = coded_page("F.6 Derivation of Measures of Personal Saving", "Billions of dollars", "1 Saving");
    let p2 = format!("# F.5 Net Capital Transfers\nNote text.\n\n{}", coded_page("F.6 Derivation of Measures of Personal Saving (continued)", "Billions of dollars; annual rates", "20 Saving"));
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | | 2023 | | 2024 |").count(), 1, "{md}");
}
