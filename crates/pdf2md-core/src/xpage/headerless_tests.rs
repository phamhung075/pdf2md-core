// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic tests for [`merge_headerless_continuations`]: the assembled
//! per-page Markdown and the pages' table regions, no PDF. All content is
//! synthetic.

use super::*;

/// Left and right edges of the table regions.
const LEFT: f64 = 52.0;
const RIGHT: f64 = 524.0;
/// Top edge of every page.
const PAGE_TOP: f64 = 842.0;
/// Row count of every region: unlike any column count used here.
const ZONE_ROWS: usize = 5;
/// A right edge the widest last-column value moves by between pages, inside
/// the alignment tolerance.
const RIGHT_NEAR: f64 = 518.5;

const OPEN_PAGE: &str = "**Table 1.D: Synthetic projections**\n\n| | 2023 | 2024 |\n| --- | --- | --- |\n| Synthetic GDP (a) | 2 | 1¾ (1½) |\n| Synthetic saving ratio (b) | 7¼ | 10 (11¾) |";
/// A continuation whose first body row was read as its header.
const BODY_HEADER_PAGE: &str = "\n\n\n| Synthetic spreads (c) | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |\n\n\nSources: synthetic office.";

fn zone(page: u32, cols: usize, label: &str, x0: f64, x1: f64) -> DocBlock {
    DocBlock {
        page: page as usize,
        kind: "table".to_string(),
        x0,
        y0: 70.0,
        x1,
        y1: 720.0,
        text: format!("table · {ZONE_ROWS} rows × {cols} cols · {label}"),
        is_bold: false,
        is_italic: false,
        is_underline: false,
    }
}

/// The pass over pages that draw nothing.
fn run(pages: &[&str], blocks: &[DocBlock]) -> String {
    run_with_ink(pages, blocks, |_| Some(PageInk::synthetic(0.0, PAGE_TOP, &[])))
}

fn run_with_ink(pages: &[&str], blocks: &[DocBlock], ink_of: impl Fn(u32) -> Option<PageInk>) -> String {
    let mut v: Vec<(u32, String)> = pages.iter().enumerate().map(|(i, c)| (i as u32 + 1, c.to_string())).collect();
    merge_headerless_continuations(&mut v, blocks, ink_of);
    v.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>().join("\n")
}

fn separators(md: &str) -> usize {
    md.lines().filter(|l| l.starts_with("| ---")).count()
}

fn standard_zones() -> Vec<DocBlock> {
    vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT_NEAR)]
}

#[test]
fn a_continuation_read_with_a_body_row_header_is_appended() {
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &standard_zones());
    assert_eq!(separators(&md), 1, "{md}");
    let lines: Vec<&str> = md.lines().collect();
    let at = lines.iter().position(|l| l.starts_with("| Synthetic saving ratio")).expect("last open row");
    assert!(lines[at + 1].starts_with("| Synthetic spreads (c)"), "{md}");
    assert!(lines[at + 2].starts_with("| Synthetic employment (d)"), "{md}");
    assert!(md.contains("Sources: synthetic office."), "{md}");
}

#[test]
fn a_continuation_under_an_empty_header_drops_that_header() {
    let page2 = "\n| | | |\n| --- | --- | --- |\n| Synthetic spreads (c) | ¾ | 1 (1) |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let md = run(&[OPEN_PAGE, page2], &standard_zones());
    assert_eq!(separators(&md), 1, "{md}");
    assert!(!md.contains("| | | |"), "{md}");
}

#[test]
fn a_continuation_chains_over_a_page_it_fills() {
    let page2 = "| Synthetic spreads (c) | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let page3 = "| Synthetic prices (e) | 1¼ | 2 (2) |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | 5 (5) |";
    let mut zones = standard_zones();
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT));
    let md = run(&[OPEN_PAGE, page2, page3], &zones);
    assert_eq!(separators(&md), 1, "{md}");
    let wages = md.find("Synthetic wages").expect("page 3 row");
    assert!(md.find("Synthetic employment").expect("page 2 row") < wages, "{md}");
}

#[test]
fn notes_under_the_open_table_end_it() {
    let page1 = format!("{OPEN_PAGE}\n\n(a) Synthetic four-quarter growth rate.");
    let md = run(&[&page1, BODY_HEADER_PAGE], &standard_zones());
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_header_row_of_text_cells_starts_a_new_table() {
    let page2 = "| Synthetic region | North | South |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic region", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, page2], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_first_row_of_another_shape_is_not_a_continuation() {
    let page2 = "| Synthetic spreads (c) | ¾ | |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let md = run(&[OPEN_PAGE, page2], &standard_zones());
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_continuation_without_its_own_region_is_not_merged() {
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic other label", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &[zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT)]);
    assert_eq!(separators(&md), 2, "the open table needs its region too: {md}");
}

#[test]
fn regions_that_do_not_line_up_keep_two_tables() {
    for (x0, x1) in [(LEFT + 40.0, RIGHT_NEAR), (LEFT, RIGHT - 40.0), (LEFT + 15.0, RIGHT), (LEFT, RIGHT - 15.0)] {
        let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", x0, x1)];
        let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
        assert_eq!(separators(&md), 2, "{x0}-{x1}: {md}");
    }
}

#[test]
fn an_open_table_with_an_empty_header_is_not_continued() {
    let page1 = "| | | |\n| --- | --- | --- |\n| Synthetic GDP (a) | 2 | 1¾ (1½) |";
    let zones = vec![zone(1, 3, "Synthetic GDP (a)", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[page1, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn cell_shapes_read_values_placeholders_and_text() {
    for v in ["2", "1¾ (1½)", "-0.5", "12.3%", "¾", "-", "n.a.", "N.A.", "(1,234)"] {
        assert_eq!(shape(v), Shape::Numeric, "{v:?}");
    }
    for v in ["North", "2023 actual", "Q1"] {
        assert_eq!(shape(v), Shape::Text, "{v:?}");
    }
    assert_eq!(shape("  "), Shape::Empty);
}

#[test]
fn a_text_valued_table_is_not_continued() {
    let page1 = "| | Status | Owner |\n| --- | --- | --- |\n| Synthetic task (a) | open | north |";
    let page2 = "| Synthetic task (b) | closed | south |\n| --- | --- | --- |\n| Synthetic task (c) | open | east |";
    let zones = vec![zone(1, 3, "Status", LEFT, RIGHT), zone(2, 3, "Synthetic task (b)", LEFT, RIGHT)];
    let md = run(&[page1, page2], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn an_open_table_under_a_body_row_header_is_not_continued() {
    let page1 = "| Synthetic GDP (a) | 2 | 1¾ (1½) |\n| --- | --- | --- |\n| Synthetic saving ratio (b) | 7¼ | 10 (11¾) |";
    let zones = vec![zone(1, 3, "Synthetic GDP (a)", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[page1, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn two_regions_matching_the_continuation_leave_it_alone() {
    let mut zones = standard_zones();
    zones.push(zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT));
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn region_summaries_are_read_for_columns_and_label() {
    let z = zone_of(&zone(4, 8, "Average 1998–2007", LEFT, RIGHT)).expect("table region");
    assert_eq!((z.cols, z.label.as_str()), (8, "average19982007"));
    let mut tagged = zone(4, 8, "", LEFT, RIGHT);
    tagged.text = "| a | b |\n| --- | --- |\n| 1 | 2 |".to_string();
    assert!(zone_of(&tagged).is_none(), "a tagged table's Markdown is not a summary");
}

#[test]
fn a_region_read_on_another_page_does_not_count() {
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(3, 3, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_region_of_another_column_count_does_not_match() {
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 4, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn rows_with_a_text_value_cell_are_not_continued() {
    let page1 = "| | 2023 | Outlook |\n| --- | --- | --- |\n| Synthetic GDP (a) | 2 | higher |";
    let page2 = "| Synthetic spreads (c) | ¾ | lower |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | flat |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[page1, page2], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_chain_is_compared_with_the_first_region_not_the_last() {
    let page2 = "| Synthetic spreads (c) | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let page3 = "| Synthetic prices (e) | 1¼ | 2 (2) |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | 5 (5) |";
    let mut zones = standard_zones();
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT_NEAR - (RIGHT - RIGHT_NEAR)));
    let md = run(&[OPEN_PAGE, page2, page3], &zones);
    assert_eq!(separators(&md), 2, "shifts within the tolerance do not add up: {md}");
}

#[test]
fn a_chain_continues_the_last_row_it_appended() {
    let page2 = "| Synthetic spreads (c) | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | |";
    let page3 = "| Synthetic prices (e) | 1¼ | |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | |";
    let mut zones = standard_zones();
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT));
    let md = run(&[OPEN_PAGE, page2, page3], &zones);
    assert_eq!(separators(&md), 1, "{md}");
}

#[test]
fn a_chain_stops_at_text_under_a_continuation() {
    let page3 = "| Synthetic prices (e) | 1¼ | 2 (2) |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | 5 (5) |";
    let mut zones = standard_zones();
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT));
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE, page3], &zones);
    assert_eq!(separators(&md), 2, "the sources line ends the merged table: {md}");
}

#[test]
fn a_later_table_on_a_continuation_page_can_itself_continue() {
    let page2 = format!("{BODY_HEADER_PAGE}\n\n**Table 1.E: Synthetic risks**\n\n| | 2030 | 2031 |\n| --- | --- | --- |\n| Synthetic demand (g) | 1 | 2 (2) |");
    let page3 = "| Synthetic prices (e) | 1¼ | 2 (2) |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | 5 (5) |";
    let mut zones = standard_zones();
    zones.push(zone(2, 3, "2030", LEFT, RIGHT));
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT));
    let md = run(&[OPEN_PAGE, &page2, page3], &zones);
    assert_eq!(separators(&md), 2, "{md}");
    let lines: Vec<&str> = md.lines().collect();
    let at = lines.iter().position(|l| l.starts_with("| Synthetic demand")).expect("second table's row");
    assert!(lines[at + 1].starts_with("| Synthetic prices (e)"), "{md}");
}

#[test]
fn a_group_label_row_is_not_a_continuation() {
    let page1 = "| | 2023 | 2024 |\n| --- | --- | --- |\n| Synthetic GDP (a) | 2 | 3 |\n| Synthetic demand | | |";
    let page2 = "| Synthetic supply | | |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic supply", LEFT, RIGHT)];
    let md = run(&[page1, page2], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn bold_and_broken_cells_read_as_their_text() {
    let page1 = "| | 2023 | 2024 |\n| --- | --- | --- |\n| **Synthetic GDP (a)** | **2** | **1¾ (1½)** |";
    let page2 = "| Synthetic<br>spreads (c) | ¾ | 1<br>(1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic<br>spreads (c)", LEFT, RIGHT)];
    for zones in [standard_zones(), zones] {
        let md = run(&[page1, page2], &zones);
        assert_eq!(separators(&md), 1, "{md}");
    }
}

#[test]
fn a_header_of_symbols_names_no_region() {
    let page1 = "| | % | $ |\n| --- | --- | --- |\n| Synthetic GDP (a) | 2 | 3 (1) |";
    let zones = vec![zone(1, 3, "%", LEFT, RIGHT), zone(2, 3, "Synthetic spreads (c)", LEFT, RIGHT)];
    let md = run(&[page1, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn only_table_regions_count() {
    let mut zones = standard_zones();
    zones[1].kind = "body".to_string();
    let md = run(&[OPEN_PAGE, BODY_HEADER_PAGE], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_first_row_that_names_years_starts_a_new_table() {
    let read_as_header = "| Synthetic region | 2019 | 2020 |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let under_empty_header = format!("| | | |\n| --- | --- | --- |\n{}", read_as_header.replace("| --- | --- | --- |\n", ""));
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic region", LEFT, RIGHT)];
    for page2 in [read_as_header, &under_empty_header] {
        let md = run(&[OPEN_PAGE, page2], &zones);
        assert_eq!(separators(&md), 2, "{md}");
    }
}

#[test]
fn a_placeholder_beside_whole_numbers_does_not_make_a_body_row() {
    let page2 = "| Synthetic region | n.a. | 5 |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic region", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, page2], &zones);
    assert_eq!(separators(&md), 2, "{md}");
}

#[test]
fn a_whole_number_stub_column_is_not_read_as_a_label() {
    let page2 = "| Synthetic plan 2019 | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let zones = vec![zone(1, 3, "2023", LEFT, RIGHT), zone(2, 3, "Synthetic plan 2019", LEFT, RIGHT)];
    let md = run(&[OPEN_PAGE, page2], &zones);
    assert_eq!(separators(&md), 1, "a year in the stub names no column: {md}");
}

#[test]
fn drawings_between_the_halves_keep_two_tables() {
    let figure_on = |page: u32, at: (f64, f64)| {
        move |p: u32| Some(PageInk::synthetic(0.0, PAGE_TOP, if p == page { std::slice::from_ref(&at) } else { &[] }))
    };
    // The regions run from baseline 70 to baseline 720.
    for (page, at) in [(1, (10.0, 60.0)), (2, (730.0, 790.0))] {
        let md = run_with_ink(&[OPEN_PAGE, BODY_HEADER_PAGE], &standard_zones(), figure_on(page, at));
        assert_eq!(separators(&md), 2, "page {page}: {md}");
    }
    let md = run_with_ink(&[OPEN_PAGE, BODY_HEADER_PAGE], &standard_zones(), |p| (p == 1).then(|| PageInk::synthetic(0.0, PAGE_TOP, &[])));
    assert_eq!(separators(&md), 2, "a page whose drawings cannot be read: {md}");
    let md = run_with_ink(&[OPEN_PAGE, BODY_HEADER_PAGE], &standard_zones(), |p| (p == 2).then(|| PageInk::synthetic(0.0, PAGE_TOP, &[])));
    assert_eq!(separators(&md), 2, "a page whose drawings cannot be read: {md}");
}

#[test]
fn a_drawing_under_a_continuation_ends_the_chain() {
    let page2 = "| Synthetic spreads (c) | ¾ | 1 (1) |\n| --- | --- | --- |\n| Synthetic employment (d) | ¼ | ¾ (0) |";
    let page3 = "| Synthetic prices (e) | 1¼ | 2 (2) |\n| --- | --- | --- |\n| Synthetic wages (f) | 4 | 5 (5) |";
    let mut zones = standard_zones();
    zones[1].y0 = 400.0;
    zones.push(zone(3, 3, "Synthetic prices (e)", LEFT, RIGHT));
    let under_second = |p: u32| Some(PageInk::synthetic(0.0, PAGE_TOP, if p == 2 { &[(100.0, 300.0)] } else { &[] }));
    let md = run_with_ink(&[OPEN_PAGE, page2, page3], &zones, under_second);
    assert_eq!(separators(&md), 2, "{md}");
}
