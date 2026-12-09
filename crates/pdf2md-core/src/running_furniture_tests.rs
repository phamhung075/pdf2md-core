// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `tag_running_furniture`: a line repeated in a page's top or bottom band is
//! a running header/footer only while it keeps to that band. Synthetic blocks.

use crate::layout::DocBlock;
use crate::running_lines::tag_running_furniture;

/// Page body spans y = 0 (bottom) to 1000 (top); bands are the outer tenths.
const PAGE_TOP: f64 = 1000.0;
const TOP_Y: f64 = 980.0;
const MID_Y: f64 = 500.0;
const BOTTOM_Y: f64 = 20.0;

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

/// Every page gets a top and bottom anchor so its span is the full page.
fn page_blocks(page: usize, extra: &[(f64, &str)]) -> Vec<DocBlock> {
    let mut v = vec![block(page, 0.0, "anchor bottom"), block(page, PAGE_TOP, &format!("anchor {page}"))];
    v.extend(extra.iter().map(|(y, t)| block(page, *y, t)));
    v
}

fn kinds_of(blocks: &[DocBlock], text: &str) -> Vec<String> {
    blocks.iter().filter(|b| b.text == text).map(|b| b.kind.clone()).collect()
}

/// A staff directory's job title lands at the bottom of four pages, the top
/// of two and the middle of two: it is content, not a running footer (tagging
/// it dropped every later copy of the title from the document).
#[test]
fn a_title_found_in_every_band_is_not_a_running_footer() {
    const TITLE: &str = "Associate Director";
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.extend(page_blocks(page, &[(BOTTOM_Y, TITLE)]));
    }
    blocks.extend(page_blocks(5, &[(TOP_Y, TITLE), (MID_Y, TITLE)]));
    blocks.extend(page_blocks(6, &[(TOP_Y, TITLE), (MID_Y, TITLE)]));
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, TITLE).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, TITLE));
}

/// A real running footer that only once shows up in a body still is one.
#[test]
fn a_footer_that_keeps_to_its_band_is_still_tagged() {
    const FOOTER: &str = "Annual Report Footer";
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.extend(page_blocks(page, &[(BOTTOM_Y, FOOTER)]));
    }
    blocks.extend(page_blocks(5, &[(MID_Y, FOOTER)]));
    tag_running_furniture(&mut blocks);
    let footers = kinds_of(&blocks, FOOTER).iter().filter(|k| *k == "footer").count();
    assert_eq!(footers, 4, "{:?}", kinds_of(&blocks, FOOTER));
}

/// A table's caption repeated word for word at the top of its continuation
/// pages (a landscape appendix table running over many sheets) is the table's
/// caption, not a running header: dropping it lost the caption of every
/// continuation page. A running header that merely starts with the word
/// "Table" ("Table of Contents") is still furniture.
#[test]
fn a_repeated_table_caption_is_not_a_running_header() {
    const CAPTION: &str = "Table A-2.";
    const HEADER: &str = "Table of Contents";
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.extend(page_blocks(page, &[(TOP_Y, CAPTION), (TOP_Y - 15.0, HEADER)]));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, CAPTION).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, CAPTION));
    assert!(kinds_of(&blocks, HEADER).iter().all(|k| k == "header"), "{:?}", kinds_of(&blocks, HEADER));
}
