// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `collapse_repeated_furniture_blocks`: a section heading that ends a page's
//! text ("**Pour en savoir plus**" above that page's own reading list) recurs
//! in the footer band of many pages once the running footer is gone, but it
//! introduces the block under it and is content. Synthetic pages.

use crate::running_lines::collapse_repeated_furniture_blocks;

const PAGES: u32 = 4;
const LIST_HEADING: &str = "**Pour en savoir plus**";
const FOOTER: &str = "Annual statistical yearbook of the economy";

fn page(i: u32, tail: &str) -> (u32, String) {
    (i, format!("Lead paragraph {i}.\n\nBody paragraph {i}.\n\nAnother body paragraph {i}.\n\n{tail}\n\n"))
}

#[test]
fn a_heading_over_its_own_list_in_the_footer_band_is_content() {
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| page(i, &format!("{LIST_HEADING}\n\n- « Reference number {i} », Review, 2019.")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(LIST_HEADING).count(), PAGES as usize, "{all}");
}

#[test]
fn a_repeated_footer_after_the_list_is_still_collapsed() {
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| page(i, &format!("- « Reference number {i} », Review, 2019.\n\n## {FOOTER}")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(FOOTER).count(), 1, "{all}");
}

#[test]
fn a_heading_over_a_long_reading_list_is_content() {
    // The list is too long to be a furniture candidate itself.
    const LIST_ITEMS: u32 = 14;
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| {
            let list: Vec<String> = (1..=LIST_ITEMS).map(|k| format!("- « Reference {i}.{k} », Review, 2019.")).collect();
            page(i, &format!("{LIST_HEADING}\n\n{}", list.join("\n")))
        })
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(LIST_HEADING).count(), PAGES as usize, "{all}");
}

/// The protection is for a heading over a *list*: a heading-formatted running
/// header at the page top, followed by that page's own body, is still
/// furniture and collapses to its first occurrence.
#[test]
fn a_heading_running_header_over_body_text_is_still_collapsed() {
    const HEADER: &str = "## Northwind Quarterly Review Edition";
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| (i, format!("{HEADER}\n\nLead paragraph {i}.\n\nBody paragraph {i}.\n\nAnother body paragraph {i}.\n\nLast paragraph {i}.\n\n")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(HEADER).count(), 1, "{all}");
}

/// Likewise a bold running footer line over a per-page plain line.
#[test]
fn a_bold_running_footer_over_a_plain_line_is_still_collapsed() {
    const BOLD_FOOTER: &str = "**Northwind Quarterly Review Edition**";
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| page(i, &format!("{BOLD_FOOTER}\n\nPrinted for the board meeting number {i}")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(BOLD_FOOTER).count(), 1, "{all}");
}

/// A reading list whose first line is a split fragment (a superscript `1er`
/// broken out of its item) is still a list under its heading.
#[test]
fn a_heading_over_a_list_with_a_split_first_line_is_content() {
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| page(i, &format!("{LIST_HEADING}\n\ner janvier 2019 », Review {i}, 2019.\n- « Report number {i} au 1\n- « Other report {i} », Review, 2019.")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches(LIST_HEADING).count(), PAGES as usize, "{all}");
}

/// A table's caption repeated word for word on its continuation pages
/// (`Table B-2.` / its title `—Con.`) opens each page's content, however
/// many blocks the page holds: it names the table under it and is never
/// running furniture.
#[test]
fn a_table_caption_repeated_on_continuation_pages_is_content() {
    const CAPTION: &str = "Table B-2.\n### Number of People by Age: 2009 to 2023—Con.";
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| (i, format!("{CAPTION}\n\n| Year | Total |\n| --- | --- |\n| {i} | 7,739 |\n\nNote paragraph {i}.\n\nSource paragraph {i}.\n\nFootnotes {i}.\n\n")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches("Table B-2.").count(), PAGES as usize, "{all}");
}

/// An exhibit's caption (a statistical release numbering its tables as
/// exhibits, FT-900 Exhibit 4) and its unit lines repeated word for word on
/// its continuation pages: content like a table caption, so a continuation
/// that stays a table of its own keeps its title.
#[test]
fn an_exhibit_caption_repeated_on_continuation_pages_is_content() {
    const CAPTION: &str = "## Exhibit 4. Synthetic Trade by Country and Area: 2026\nIn millions of dollars.\n(X) Not applicable.";
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|i| (i, format!("- {i} -\n\n{CAPTION}\n\n| Country | Total |\n| --- | --- |\n| Area {i} | 7,739 |\n\nNote paragraph {i}.\n\nSource paragraph {i}.\n\nFootnotes {i}.\n\n")))
        .collect();
    collapse_repeated_furniture_blocks(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(all.matches("Exhibit 4.").count(), PAGES as usize, "{all}");
}
