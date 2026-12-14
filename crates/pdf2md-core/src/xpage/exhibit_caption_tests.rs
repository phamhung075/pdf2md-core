// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic tests for "Exhibit N" captions in the cross-page table merge: a
//! statistical release that numbers its tables as exhibits (one per page,
//! every one under the same group header) starts a new table under every new
//! exhibit number; the same exhibit continued on the next page still merges.

use super::merge_continuation_tables;

const HEADER: &str = "| | Balance | | Exports | |\n| --- | --- | --- | --- | --- |\n| Period | Total | Goods | Total | Goods |\n";

fn run(pages: &[&str]) -> String {
    let mut v: Vec<(u32, String)> = pages.iter().enumerate().map(|(i, c)| (i as u32 + 1, c.to_string())).collect();
    merge_continuation_tables(&mut v);
    v.iter().map(|(_, c)| c.as_str()).collect::<Vec<&str>>().join("\n")
}

fn exhibit_page(title: &str, note: &str, row: &str) -> String {
    format!("- 1 -\n\n**{title}**\n{note}\n\n{HEADER}| {row} | 1 | 2 | 3 | 4 |\n\n(1) Footnote.\n")
}

/// FT-900 pp22-23: Exhibit 1 then Exhibit 2 under the same group header, with
/// different unit lines (no parallel title block): Exhibit 2's rows were
/// appended to Exhibit 1.
#[test]
fn a_table_under_a_new_exhibit_number_is_a_new_table() {
    let p1 = exhibit_page("Exhibit 1. Synthetic Trade in Goods and Services", "In millions of dollars.", "January");
    let p2 = exhibit_page("Exhibit 2. Synthetic Moving Averages", "Three-month averages, in millions of dollars.", "February");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | Balance | | Exports | |").count(), 2, "{md}");
    let title = md.find("**Exhibit 2.").expect("title kept");
    assert!(md.find("| February |").expect("row kept") > title, "Exhibit 2 row moved above its title:\n{md}");
}

/// The same exhibit continued on the next page (its title repeated with a
/// continuation cue) still merges.
#[test]
fn the_same_exhibit_continued_is_merged() {
    let p1 = exhibit_page("Exhibit 4a. Synthetic Trade by Country", "In millions of dollars.", "Albania");
    let p2 = exhibit_page("Exhibit 4a. Synthetic Trade by Country (continued)", "Ranked by year-to-date totals.", "Algeria");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | Balance | | Exports | |").count(), 1, "{md}");
}
