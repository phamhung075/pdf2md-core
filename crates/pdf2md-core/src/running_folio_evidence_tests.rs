// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A year-bearing line at the page edge is a running title only on numbered
//! pages (a folio that rises with the page), and only a bare number that
//! behaves like that folio goes with a dropped running line. A repeated
//! `Source:` line ending the body, or a chart value just above a footer, is
//! content. Synthetic blocks and pages.

use crate::furniture::apply_furniture;
use crate::layout::DocBlock;
use crate::running_lines::tag_running_furniture;
use crate::ConversionOptions;

const PAGE_TOP: f64 = 1000.0;
const BODY_Y: f64 = 500.0;
const BOTTOM_Y: f64 = 20.0;
const PAGES: usize = 6;
/// Printed folio of PDF page `p`.
const FOLIO_OFFSET: usize = 7;
const SOURCE: &str = "Source: U.S. Census Bureau, 2020 Census.";
const YEAR_FOOTER: &str = "Insee Références, édition 2020 – Territoire";
const TITLE_FOOTER: &str = "Northwind Quarterly Review Edition";
/// A chart's top axis value printed on every page just above the footer.
const AXIS_VALUE: &str = "100";

fn block(page: usize, y: f64, text: &str) -> DocBlock {
    DocBlock {
        page,
        kind: "body".to_string(),
        x0: 72.0,
        y0: y,
        x1: 300.0,
        y1: y + 10.0,
        text: text.to_string(),
        is_bold: false,
        is_italic: false,
        is_underline: false,
    }
}

fn kinds_of(blocks: &[DocBlock], text: &str) -> Vec<String> {
    blocks.iter().filter(|b| b.text == text).map(|b| b.kind.clone()).collect()
}

fn all_md(page_md: &[(u32, String)]) -> String {
    page_md.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>().join("\n")
}

/// No running footer at all: the repeated year-bearing `Source:` line is the
/// lowest text of every page, but nothing numbers the pages, so it is data.
#[test]
fn a_repeated_source_line_at_the_page_bottom_is_content() {
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=4 {
        blocks.push(block(page, PAGE_TOP, &format!("Body {page}")));
        blocks.push(block(page, BOTTOM_Y, SOURCE));
        page_md.push((page as u32, format!("Body {page}\n\n{SOURCE}\n\n")));
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    assert!(kinds_of(&blocks, SOURCE).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, SOURCE));
    assert_eq!(all_md(&page_md).matches(SOURCE).count(), 4, "{}", all_md(&page_md));
}

/// A constant number beside it (a chart value in the bottom band) is no folio.
#[test]
fn a_constant_number_does_not_number_the_pages() {
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.push(block(page, PAGE_TOP, &format!("Body {page}")));
        blocks.push(block(page, BOTTOM_Y + 15.0, AXIS_VALUE));
        blocks.push(block(page, BOTTOM_Y, SOURCE));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, SOURCE).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, SOURCE));
}

/// The same year-bearing footer on numbered pages is a running footer.
#[test]
fn a_year_footer_on_numbered_pages_is_tagged() {
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.push(block(page, PAGE_TOP, &format!("Body {page}")));
        blocks.push(block(page, BOTTOM_Y, YEAR_FOOTER));
        blocks.push(block(page, BOTTOM_Y, &(page + FOLIO_OFFSET).to_string()));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, YEAR_FOOTER).iter().all(|k| k == "footer"), "{:?}", kinds_of(&blocks, YEAR_FOOTER));
}

/// The chart value directly above a dropped footer stays; the folio directly
/// below it goes with it.
#[test]
fn a_value_above_a_dropped_footer_is_kept_and_its_folio_dropped() {
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=PAGES {
        let folio = (page + FOLIO_OFFSET).to_string();
        blocks.push(block(page, PAGE_TOP, &format!("Chart of page {page}")));
        blocks.push(block(page, BOTTOM_Y, YEAR_FOOTER));
        blocks.push(block(page, BOTTOM_Y, &folio));
        page_md.push((page as u32, format!("Chart of page {page}\n0\n50\n{AXIS_VALUE}\n*{YEAR_FOOTER}*\n## {folio}")));
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    for (page, chunk) in &page_md {
        let folio = (*page as usize + FOLIO_OFFSET).to_string();
        assert!(chunk.lines().any(|l| l == AXIS_VALUE), "page {page}: {chunk:?}");
        let has_folio = chunk.lines().any(|l| l.trim_start_matches(['#', ' ']) == folio);
        assert_eq!(has_folio, *page == 1, "page {page}: {chunk:?}");
    }
}

/// With no folio at all, the running title still goes but the number that
/// ends the body above it stays.
#[test]
fn a_constant_number_beside_a_dropped_title_is_kept() {
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=PAGES {
        blocks.push(block(page, PAGE_TOP, &format!("Chart of page {page}")));
        blocks.push(block(page, BODY_Y, AXIS_VALUE));
        blocks.push(block(page, BOTTOM_Y, TITLE_FOOTER));
        page_md.push((page as u32, format!("Chart of page {page}\n0\n50\n{AXIS_VALUE}\n*{TITLE_FOOTER}*")));
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    let all = all_md(&page_md);
    assert_eq!(all.matches(TITLE_FOOTER).count(), 1, "{all}");
    for (page, chunk) in &page_md {
        assert!(chunk.lines().any(|l| l == AXIS_VALUE), "page {page}: {chunk:?}");
    }
}
