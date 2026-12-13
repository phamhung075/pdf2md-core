// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic tests for [`merge_continuation_tables`]. No PDF fixtures: the
//! input is the assembled per-page Markdown chunk list itself.

use super::*;

fn page(n: u32, body: &str) -> (u32, String) {
    (n, body.to_string())
}

fn run(pages: &[(u32, String)]) -> String {
    let mut v = pages.to_vec();
    merge_continuation_tables(&mut v);
    v.iter()
        .map(|(_, c)| c.as_str())
        .collect::<Vec<&str>>()
        .join("\n")
}

fn count_table_headers(md: &str, header: &str) -> usize {
    md.match_indices(header).count()
}

#[test]
fn identical_headers_chain_three_pages_into_one_table() {
    let pages = vec![
        page(
            1,
            "## Page 1\n\nFIRST PAGE TITLE\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n\nFOOTER ONE\n",
        ),
        page(
            2,
            "## Page 2\n\nSECOND PAGE ADDRESS\n\n| A | B |\n| --- | --- |\n| a2 | b2 |\n\nFOOTER TWO\n",
        ),
        page(
            3,
            "## Page 3\n\nTHIRD PAGE ADDRESS\n\n| A | B |\n| --- | --- |\n| a3 | b3 |\n\nFOOTER THREE\n",
        ),
    ];
    let md = run(&pages);

    // One table: a single header row and one separator row.
    assert_eq!(count_table_headers(&md, "| A | B |\n"), 1, "{md}");
    assert_eq!(count_table_headers(&md, "| --- | --- |\n"), 1, "{md}");

    // Rows stay in page order, under the page-1 header.
    let i1 = md.find("| a1 | b1 |").expect("page 1 row");
    let i2 = md.find("| a2 | b2 |").expect("page 2 row");
    let i3 = md.find("| a3 | b3 |").expect("page 3 row");
    let ih = md.find("| A | B |").expect("header");
    assert!(ih < i1 && i1 < i2 && i2 < i3, "{md}");

    // Every page's non-table content and every `## Page` marker survive.
    for kept in [
        "FOOTER ONE",
        "SECOND PAGE ADDRESS",
        "FOOTER TWO",
        "THIRD PAGE ADDRESS",
        "FOOTER THREE",
        "## Page 2",
        "## Page 3",
    ] {
        assert!(md.contains(kept), "missing {kept:?} in {md}");
    }
}

#[test]
fn different_headers_are_not_merged() {
    let pages = vec![
        page(
            1,
            "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n",
        ),
        page(
            2,
            "## Page 2\n\n| X | Y |\n| --- | --- |\n| x1 | y1 |\n",
        ),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 1);
    assert_eq!(count_table_headers(&md, "| X | Y |"), 1);
    assert!(md.contains("| a1 | b1 |"));
    assert!(md.contains("| x1 | y1 |"));
}

#[test]
fn previous_page_table_not_last_is_not_merged() {
    // Page 1 has two tables; the matching-header one is not its last table, so
    // page 2's first table must not be pulled into it.
    let pages = vec![
        page(
            1,
            "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n\nINTRO\n\n| X | Y |\n| --- | --- |\n| x1 | y1 |\n",
        ),
        page(
            2,
            "## Page 2\n\n| A | B |\n| --- | --- |\n| a2 | b2 |\n",
        ),
    ];
    let md = run(&pages);
    // The `A | B` header survives on both pages: no merge happened.
    assert_eq!(count_table_headers(&md, "| A | B |"), 2, "{md}");
    assert!(md.contains("| a1 | b1 |"));
    assert!(md.contains("| a2 | b2 |"));
}

#[test]
fn next_page_first_table_not_matching_is_not_merged() {
    // Page 2's *first* table has a different header; its later table repeats
    // page 1's header but is not first, so nothing merges.
    let pages = vec![
        page(
            1,
            "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n",
        ),
        page(
            2,
            "## Page 2\n\n| X | Y |\n| --- | --- |\n| x1 | y1 |\n\n| A | B |\n| --- | --- |\n| a2 | b2 |\n",
        ),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 2, "{md}");
}

#[test]
fn header_match_folds_case_and_in_cell_breaks() {
    let pages = vec![
        page(
            1,
            "## Page 1\n\n| DATE | AMOUNT |\n| --- | --- |\n| d1 | 1,00 |\n",
        ),
        page(
            2,
            "## Page 2\n\n| Date | Amount |\n| --- | --- |\n| d2 | 2,00 |\n",
        ),
        page(
            3,
            "## Page 3\n\n| DATE<br>VALUE | AMOUNT |\n| --- | --- |\n| d3 | 3,00 |\n",
        ),
    ];
    let md = run(&pages);
    // Page 2 merges (case-fold); page 3 does not (its first header differs).
    assert_eq!(count_table_headers(&md, "| DATE | AMOUNT |\n"), 1, "{md}");
    assert!(!md.contains("| Date | Amount |"), "{md}");
    assert!(md.contains("| d2 | 2,00 |"), "{md}");
}

#[test]
fn header_match_removes_br_tags_only_for_real_breaks() {
    let pages = vec![
        page(
            1,
            "## Page 1\n\n| DATE | AMOUNT |\n| --- | --- |\n| d1 | 1,00 |\n",
        ),
        // A real in-cell break: `DA<br>TE` folds to `DATE` and merges.
        page(
            2,
            "## Page 2\n\n| DA<br>TE | AMOUNT |\n| --- | --- |\n| d2 | 2,00 |\n",
        ),
        // A word that merely starts with `<br` is not a tag and does not merge.
        page(
            3,
            "## Page 3\n\n| <brown> | AMOUNT |\n| --- | --- |\n| d3 | 3,00 |\n",
        ),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| DATE | AMOUNT |\n"), 1, "{md}");
    assert!(md.contains("| d2 | 2,00 |"), "{md}");
    assert!(md.contains("| <brown> | AMOUNT |"), "{md}");
    assert!(md.contains("| d3 | 3,00 |"), "{md}");
}

#[test]
fn headerless_grids_are_not_merged() {
    // A headerless label/value grid renders with an all-empty header; a second
    // one on the next page must not be treated as its continuation.
    let pages = vec![
        page(1, "## Page 1\n\n| | |\n| --- | --- |\n| Total | 10,00 |\n"),
        page(2, "## Page 2\n\n| | |\n| --- | --- |\n| Total | 20,00 |\n"),
    ];
    let md = run(&pages);
    assert!(md.contains("| Total | 10,00 |"));
    assert!(md.contains("| Total | 20,00 |"));
    assert_eq!(md.matches("| --- | --- |").count(), 2, "{md}");
}

#[test]
fn a_table_free_page_breaks_the_chain() {
    let pages = vec![
        page(1, "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n"),
        page(2, "## Page 2\n\nPROSE PAGE\n"),
        page(3, "## Page 3\n\n| A | B |\n| --- | --- |\n| a3 | b3 |\n"),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 2, "{md}");
}

#[test]
fn empty_continuation_table_is_left_alone() {
    let pages = vec![
        page(1, "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n"),
        page(2, "## Page 2\n\n| A | B |\n| --- | --- |\n"),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 2, "{md}");
}

#[test]
fn a_single_page_is_unchanged() {
    let pages = vec![page(
        1,
        "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n",
    )];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 1);
}

/// Statistical reports print one captioned table per page, every one under
/// the same period header. A caption naming a different table above the next
/// page's first table starts a new table: its rows must not be appended to
/// the previous page's table, at any column count.
#[test]
fn next_page_table_under_a_new_caption_is_not_merged() {
    for header in ["| | 2025 | 2026 |", "| | Q1 | Q2 | Q3 | Q4 |"] {
        let width = header.matches('|').count() - 1;
        let sep = format!("|{}", " --- |".repeat(width));
        let body = |v: &str| format!("| {v} |{}", " 1.0 |".repeat(width - 1));
        for caption in ["### Table 3b. Supply (units)", "**Table 12. Prices**", "Table A-4. Stocks"] {
            let pages = vec![
                page(1, &format!("### Table 3a. Output (units)\n\n{header}\n{sep}\n{}\n\n(a) Note.\n", body("a1"))),
                page(2, &format!("{caption}\n\n{header}\n{sep}\n{}\n", body("b1"))),
            ];
            let md = run(&pages);
            assert_eq!(count_table_headers(&md, header), 2, "{caption}: {md}");
            let caption_at = md.find(caption).expect("caption kept");
            assert!(md.find("| b1 |").expect("row kept") > caption_at, "{caption}: row moved above its caption:\n{md}");
        }
    }
}

/// The same caption repeated on the next page (a table continued across the
/// break) still merges, with or without a "(continued)" marker.
#[test]
fn next_page_table_under_its_repeated_caption_is_merged() {
    for (first, second) in [
        ("### Table 4. Balance (units)", "### Table 4. Balance (units)"),
        ("### Table 4. Balance (units)", "### Table 4. Balance (units) (continued)"),
    ] {
        let pages = vec![
            page(1, &format!("{first}\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| a1 | 1.0 | 2.0 |\n")),
            page(2, &format!("{second}\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| b1 | 3.0 | 4.0 |\n")),
        ];
        let md = run(&pages);
        assert_eq!(count_table_headers(&md, "| | Q1 | Q2 |"), 1, "{second}: {md}");
    }
}

/// Continuation pages usually shorten the caption ("Table 4 (continued)",
/// "Table 4—Continued") instead of repeating it in full; the table still
/// continues. So does a table whose first page carried no caption, and one
/// whose continuation page has a prose sentence naming the table above it.
#[test]
fn next_page_table_under_an_abbreviated_or_prose_caption_is_merged() {
    for (first, second) in [
        ("### Table 4. Balance (units)", "### Table 4 (continued)"),
        ("### Table 4. Balance (units)", "### Table 4. (continued)"),
        ("**Table 4. Balance**", "**Table 4—Continued**"),
        ("**Table A-4: Balance**", "Table A-4, continued"),
        ("Some intro text", "Table 4 (continued)"),
        ("### Table 4. Balance (units)", "Table 4 shows the balance for later years, by quarter and by region."),
    ] {
        let pages = vec![
            page(1, &format!("{first}\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| a1 | 1.0 | 2.0 |\n")),
            page(2, &format!("{second}\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| b1 | 3.0 | 4.0 |\n")),
        ];
        let md = run(&pages);
        assert_eq!(count_table_headers(&md, "| | Q1 | Q2 |"), 1, "{first} -> {second}: {md}");
    }
}

/// Caption identifiers: abbreviated continuation forms name the same table;
/// a sentence opening with "Table N" is not a caption.
#[test]
fn caption_identifiers_ignore_continuation_forms_and_prose() {
    for (line, id) in [
        ("### Table 3c. World Supply (units)", Some("3c")),
        ("**Table 4—Continued**", Some("4")),
        ("Table A-4: Stocks", Some("a-4")),
        ("Table 4 (continued)", Some("4")),
        ("Table 12", Some("12")),
        ("Table 4 shows the balance.", None),
        ("Table of contents", None),
    ] {
        assert_eq!(caption::caption_id(line).as_deref(), id, "{line}");
    }
}

/// An appendix table is captioned "Appendix Table A." and its identifier may
/// be a bare letter: it names a different table than the numbered table on
/// the previous page, so its rows are not appended there.
#[test]
fn appendix_table_caption_is_read_with_a_letter_identifier() {
    for (line, id) in [
        ("### Appendix Table A. Real Output and Related Aggregates:", Some("a")),
        ("**Appendix Table B. Unadjusted Output**", Some("b")),
        ("Annex Table C: Stocks", Some("c")),
        ("Appendix Table A shows the aggregates.", None),
        ("Table A shows the aggregates.", None),
    ] {
        assert_eq!(caption::caption_id(line).as_deref(), id, "{line}");
    }
    let pages = vec![
        page(1, "### Table 18. Prices (units)\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| a1 | 1.0 | 2.0 |\n"),
        page(2, "### Appendix Table A. Output (units)\n\n| | Q1 | Q2 |\n| --- | --- | --- |\n| b1 | 3.0 | 4.0 |\n"),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| | Q1 | Q2 |"), 2, "{md}");
}

#[test]
fn a_repeated_two_row_header_is_dropped_from_the_continuation() {
    // A group header row (colspan form) over a column header row, repeated on
    // the next page.
    let head = "| | Group | |\n| --- | --- | --- |\n| Item | 2024 | 2023 |\n";
    let pages = vec![
        page(1, &format!("{head}| a1 | 1 | 2 |\n")),
        page(2, &format!("{head}| a2 | 3 | 4 |\n")),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| Item | 2024 | 2023 |"), 1, "{md}");
    assert!(md.contains("| a1 | 1 | 2 |\n| a2 | 3 | 4 |"), "{md}");
}

#[test]
fn a_matching_first_body_row_under_a_full_header_is_kept() {
    // Without a group header row, a continuation's first body row is data
    // even when it equals the open table's first body row.
    let pages = vec![
        page(1, "| Item | Value |\n| --- | --- |\n| Total | 0 |\n| a1 | 1 |\n"),
        page(2, "| Item | Value |\n| --- | --- |\n| Total | 0 |\n| a2 | 2 |\n"),
    ];
    let md = run(&pages);
    assert_eq!(md.matches("| Total | 0 |").count(), 2, "{md}");
}

/// The page's last GFM table is followed by more pipe rows that never became
/// a table of their own (no separator) and by loose body rows: the table does
/// not end the page's tabular content, so the next page's table is not
/// appended to it (its rows would land above the rows that follow it here).
#[test]
fn previous_page_table_followed_by_more_table_rows_is_not_merged() {
    let pages = vec![
        page(1, "## Page 1\n\n| A | B |\n| --- | --- |\n| a1 | b1 |\n\n| | |\n| a2 | b2 |\n\na3 b3\n"),
        page(2, "## Page 2\n\n| A | B |\n| --- | --- |\n| a4 | b4 |\n"),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| A | B |"), 2, "{md}");
    let (i2, i4) = (md.find("| a2 | b2 |").expect("row 2"), md.find("| a4 | b4 |").expect("row 4"));
    assert!(i2 < i4, "page order kept: {md}");
}

/// A group header row over six more header lines (a census appendix table's
/// stacked column heads), all repeated on the next page: more than the stitch
/// drops, so the next page keeps its own table, whole header included, rather
/// than four header lines landing mid-table.
#[test]
fn a_continuation_repeating_a_longer_header_is_not_merged() {
    let extra = [
        "| | Median | Median |",
        "| | (dollars) | (dollars) |",
        "| Characteristic | | |",
        "| | Number | Margin |",
        "| | (thou- | of error |",
        "| | sands) | (±) |",
    ];
    let head = format!("| | 2022 | 2023 |\n| --- | --- | --- |\n{}\n", extra.join("\n"));
    let pages = vec![
        page(1, &format!("{head}| a1 | 1 | 2 |\n")),
        page(2, &format!("{head}| a2 | 3 | 4 |\n")),
    ];
    let md = run(&pages);
    assert_eq!(count_table_headers(&md, "| | 2022 | 2023 |"), 2, "{md}");
    assert!(md.contains(&format!("{head}| a2 | 3 | 4 |")), "page 2 table whole:\n{md}");
}

/// A plain caption line followed by any parenthesised continuation cue of
/// the shared cue list ("(Concluded)", "(suite)", "(continuación)") is a
/// caption; a sentence whose verb is a cue word ("Table 3 continues ...")
/// is not.
#[test]
fn caption_identifiers_read_every_parenthesised_continuation_cue() {
    for (line, id) in [
        ("Table 7 (Concluded)", Some("7")),
        ("Table 7 (suite)", Some("7")),
        ("Table 7 (continuación)", Some("7")),
        ("Table 7 (Fortsetzung)", Some("7")),
        ("Table 7 (cont.)", Some("7")),
        ("Table 7 continued", Some("7")),
        ("Table 7 continues the series.", None),
        ("Table 7 (in dollars) shows the balance.", None),
    ] {
        assert_eq!(caption::caption_id(line).as_deref(), id, "{line}");
    }
}

/// A chart read as a table sits under its figure caption ("Figure 4."), and
/// two charts on consecutive pages often share their series header
/// (`| | 2023 | 2022 |`). A figure caption naming another figure above the
/// next page's first table starts a new table.
#[test]
fn next_page_table_under_a_new_figure_caption_is_not_merged() {
    for (first, second) in [("Figure 4.", "Figure 5."), ("**Figure 2. Uninsured rate**", "Figure 3b. Coverage")] {
        let pages = vec![
            page(1, &format!("{first}\n## Rate by group\n\n| | 2023 | 2022 |\n| --- | --- | --- |\n| a1 | 1.0 | 2.0 |\n\nSource: survey.\n")),
            page(2, &format!("{second}\n## Rate by age\n\n| | 2023 | 2022 |\n| --- | --- | --- |\n| b1 | 3.0 | 4.0 |\n")),
        ];
        let md = run(&pages);
        assert_eq!(count_table_headers(&md, "| | 2023 | 2022 |"), 2, "{first} -> {second}: {md}");
        assert!(md.find("| b1 |").expect("row kept") > md.find(second).expect("caption kept"), "row moved above its caption:\n{md}");
    }
}
