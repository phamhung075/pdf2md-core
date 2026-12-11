// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic tests for the title-block rule of the cross-page table merge: a
//! next-page table under its own title block, parallel to the open table's
//! (a statistical release printing one titled table per page, every one under
//! the same period header), is a new table.

use super::merge_continuation_tables;

const HEADER: &str = "| | | 2025 | | 2026 |\n| --- | --- | --- | --- | --- |\n| | 2021 | Q3 | Q4 | Q1 |\n";

fn run(pages: &[&str]) -> String {
    let mut v: Vec<(u32, String)> = pages.iter().enumerate().map(|(i, c)| (i as u32 + 1, c.to_string())).collect();
    merge_continuation_tables(&mut v);
    v.iter().map(|(_, c)| c.as_str()).collect::<Vec<&str>>().join("\n")
}

fn titled_page(title: &str, row: &str) -> String {
    format!("{title}\n\n{HEADER}| {row} | 1.0 | 2.0 | 3.0 | 4.0 |\n\nMemo\nFootnote text.\n")
}

/// Page 2 opens with its own three-line title block: a different title line
/// over the same unit line as page 1's table title. Its table is a new table:
/// it keeps its header and its rows stay under its title, not under page 1's.
#[test]
fn a_table_under_a_parallel_title_block_is_a_new_table() {
    let p1 = titled_page("Consumer Credit Outstanding (Levels)\nNot seasonally adjusted\nBillions of dollars", "Total levels");
    let p2 = titled_page("Consumer Credit Outstanding (Flows)\nNot seasonally adjusted\nBillions of dollars, annual rate", "Total flows");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 2, "{md}");
    let title = md.find("Consumer Credit Outstanding (Flows)").expect("title kept");
    assert!(md.find("| Total flows |").expect("row kept") > title, "flows row moved above its title:\n{md}");
}

/// The same title block repeated on the next page is a table continued across
/// the break: it still merges.
#[test]
fn a_table_under_the_repeated_title_block_is_merged() {
    let title = "Consumer Credit Outstanding (Levels)\nNot seasonally adjusted\nBillions of dollars";
    let md = run(&[&titled_page(title, "a1"), &titled_page(title, "a2")]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// A shortened title marked as a continuation ("—continued", "(Concluded)")
/// names the same table even though its title line differs.
#[test]
fn a_title_block_with_a_continuation_cue_is_merged() {
    for cued in [
        "Consumer Credit Outstanding (Levels)—continued\nNot seasonally adjusted",
        "Consumer Credit Outstanding\nNot seasonally adjusted\n(Concluded)",
        "Consumer Credit Outstanding (cont.)\nNot seasonally adjusted",
        "Consumer Credit Outstanding (suite)\nNot seasonally adjusted",
    ] {
        let p1 = titled_page("Consumer Credit Outstanding (Levels)\nNot seasonally adjusted\nBillions of dollars", "a1");
        let md = run(&[&p1, &titled_page(cued, "a2")]);
        assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{cued}: {md}");
    }
}

/// Page-specific furniture above a continuation (a statement's per-page
/// letterhead lines) shares no line with the first page's title block: it is
/// not a parallel title, so the table still continues.
#[test]
fn an_unrelated_multi_line_block_above_the_continuation_is_merged() {
    let p1 = titled_page("Account statement\nPeriod 1 January to 31 March", "a1");
    let p2 = titled_page("Customer 0042, Main Street 12\nPage 2 of 3", "a2");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// A single line above the continuation (the unit line repeated alone) is
/// not a title block, even when it repeats a line of page 1's title block.
#[test]
fn a_single_line_above_the_continuation_is_not_a_title_block() {
    let p1 = titled_page("Consumer Credit Outstanding (Levels)\nBillions of dollars", "a1");
    let p2 = titled_page("Billions of dollars", "a2");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// The open table's own title block announces the continuation ("--Continues",
/// a statistical release's first-page cue); the next page's block then closes
/// it ("--Table Ends") under a different title line. Still one table.
#[test]
fn a_continuation_cue_on_the_open_tables_title_block_is_merged() {
    let p1 = titled_page("<u>**Table 3. Output and Change**</u><u>--Continues</u>\n<u>Billions of dollars</u>", "a1");
    let p2 = titled_page("<u>**Table 3. Output and Change**</u><u>--Table Ends</u>\n<u>Billions of dollars</u>", "a2");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// Both title lines are captions naming the same table ("Table 4"): the
/// caption identifier, not the rest of the title line, decides.
#[test]
fn a_parallel_title_block_under_the_same_caption_is_merged() {
    let p1 = titled_page("### Table 4. Balance (units)\nNot seasonally adjusted", "a1");
    let p2 = titled_page("### Table 4. Balance, by region\nNot seasonally adjusted", "a2");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// Continuation cues printed in other languages than English and French
/// (Spanish, Portuguese, Italian, German, Danish, Dutch) mark the shortened
/// title as the same table's continuation too.
#[test]
fn a_title_block_with_a_non_english_continuation_cue_is_merged() {
    let p1 = titled_page("Crédito al consumo (saldos)\nSin desestacionalizar\nMiles de millones", "a1");
    for cue in [
        "(continuación)",
        "(continuacion)",
        "(continúa)",
        "(continua)",
        "(continuação)",
        "(continuacao)",
        "(continuazione)",
        "(segue)",
        "(seguito)",
        "(Fortsetzung)",
        "(Forts.)",
        "(vervolg)",
        "(contd.)",
    ] {
        let p2 = titled_page(&format!("Crédito al consumo (saldos) {cue}\nSin desestacionalizar"), "a2");
        let md = run(&[&p1, &p2]);
        assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{cue}: {md}");
    }
}

/// A title line repeated with other emphasis (a heading on page 1, bold on
/// the continuation) is the same title: the table still merges.
#[test]
fn a_title_block_differing_only_by_markup_is_merged() {
    let p1 = titled_page("## Consumer Credit Outstanding (Levels)\nNot seasonally adjusted", "a1");
    let p2 = titled_page("**Consumer Credit Outstanding (Levels)**\nNot seasonally adjusted", "a2");
    let md = run(&[&p1, &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}

/// A separator-less pipe row (a table fragment) right above the repeated
/// title lines is not part of the title block: the block is the repeated
/// title, and the table still merges.
#[test]
fn a_pipe_row_above_the_title_lines_is_not_part_of_the_title_block() {
    let title = "Consumer Credit Outstanding (Levels)\nNot seasonally adjusted";
    let p2 = titled_page(&format!("| Memo | 1.0 |\n{title}"), "a2");
    let md = run(&[&titled_page(title, "a1"), &p2]);
    assert_eq!(md.matches("| | | 2025 | | 2026 |").count(), 1, "{md}");
}
