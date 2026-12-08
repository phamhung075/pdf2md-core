// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A designed report's page furniture: a year-bearing running footer that
//! shares its baseline with a larger bold folio (whose box reaches lower than
//! the footer's), a folio that the layout pass sometimes misses as a block, a
//! folio set as a heading, and a chapter tab number repeated at the top of
//! every page of a chapter. None of it is content. A number in the page body,
//! a chart value at the top of the page and a repeated note on unnumbered
//! pages stay. Synthetic blocks and pages.

use crate::furniture::apply_furniture;
use crate::layout::DocBlock;
use crate::running_lines::tag_running_furniture;
use crate::ConversionOptions;

const PAGES: usize = 6;
/// Printed folio of PDF page `p`.
const FOLIO_OFFSET: usize = 2;
const FOOTER: &str = "Northwind figures on Europe – 2024 edition";
const HEAD: &str = "People and society";
/// Chapter tab number printed at the top outer corner of every chapter page.
const TAB: &str = "1";
/// Footer line box and the taller box of the bold folio on its baseline.
const FOOTER_Y: (f64, f64) = (22.9, 32.4);
const FOLIO_Y: (f64, f64) = (20.7, 32.7);
const HEAD_Y: (f64, f64) = (651.2, 660.7);
const TAB_Y: (f64, f64) = (661.0, 681.0);
const BODY_Y: (f64, f64) = (300.0, 500.0);
const SOURCE: &str = "Source: Northwind Statistical Office, 2020 survey.";

fn block(page: usize, kind: &str, (y0, y1): (f64, f64), text: &str) -> DocBlock {
    DocBlock {
        page,
        kind: kind.to_string(),
        x0: 50.0,
        y0,
        x1: 400.0,
        y1,
        text: text.to_string(),
        is_bold: false,
        is_italic: false,
        is_underline: false,
    }
}

fn folio(page: usize) -> String {
    (page + FOLIO_OFFSET).to_string()
}

/// Blocks of one page; `with_folio` false models a folio the layout pass did
/// not return as a block (it still reaches the markdown).
fn page_blocks(page: usize, with_folio: bool) -> Vec<DocBlock> {
    let mut v = vec![
        block(page, "title", TAB_Y, &format!("**{TAB}**")),
        block(page, "body", HEAD_Y, HEAD),
        block(page, "body", BODY_Y, &format!("Body text of page {page} about population.")),
        block(page, "body", FOOTER_Y, FOOTER),
    ];
    if with_folio {
        v.push(block(page, "heading", FOLIO_Y, &format!("**{}**", folio(page))));
    }
    v
}

fn page_md(page: usize) -> String {
    format!(
        "# {TAB}\n{HEAD}\n\nBody text of page {page} about population.\n\n### {}\n{FOOTER}\n\n",
        folio(page)
    )
}

fn kinds_of(blocks: &[DocBlock], text: &str) -> Vec<String> {
    blocks.iter().filter(|b| b.text == text).map(|b| b.kind.clone()).collect()
}

fn run(blocks: &mut Vec<DocBlock>, pages: &mut Vec<(u32, String)>) {
    apply_furniture(&ConversionOptions::default(), pages, blocks);
}

fn has_line(chunk: &str, line: &str) -> bool {
    chunk.lines().any(|l| l.trim() == line)
}

#[test]
fn a_year_footer_beside_a_taller_folio_is_tagged() {
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, true)).collect();
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, FOOTER).iter().all(|k| k == "footer"), "{:?}", kinds_of(&blocks, FOOTER));
}

#[test]
fn a_footer_and_folio_go_on_a_page_whose_folio_has_no_block() {
    const NO_FOLIO_BLOCK: usize = 4;
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, p != NO_FOLIO_BLOCK)).collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES).map(|p| (p as u32, page_md(p))).collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        let first = *page == 1;
        assert_eq!(has_line(chunk, FOOTER), first, "page {page}: {chunk:?}");
        assert_eq!(has_line(chunk, &format!("### {}", folio(*page as usize))), first, "page {page}: {chunk:?}");
    }
}

#[test]
fn a_chapter_tab_number_is_dropped_on_every_page() {
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, true)).collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES).map(|p| (p as u32, page_md(p))).collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        assert!(!has_line(chunk, &format!("# {TAB}")), "page {page}: {chunk:?}");
        assert!(chunk.contains(&format!("Body text of page {page}")), "page {page}: {chunk:?}");
    }
}

/// No running footer at all: the folio alone, set as a heading, still goes.
#[test]
fn a_folio_heading_without_a_running_line_is_dropped() {
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p} about population.")));
        blocks.push(block(p, "heading", FOLIO_Y, &format!("**{}**", folio(p))));
        pages.push((p as u32, format!("Body text of page {p} about population.\n\n### {}\n\n", folio(p))));
    }
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        let has = has_line(chunk, &format!("### {}", folio(*page as usize)));
        assert_eq!(has, *page == 1, "page {page}: {chunk:?}");
        assert!(chunk.contains(&format!("Body text of page {page}")), "page {page}: {chunk:?}");
    }
}

/// A chapter opener's big number in the page body, a chart's top axis value
/// (a body line) and a section number that changes from page to page stay.
#[test]
fn numbers_that_are_not_tabs_or_folios_are_kept() {
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "title", BODY_Y, "**1**"));
        blocks.push(block(p, "body", TAB_Y, "100"));
        blocks.push(block(p, "heading", HEAD_Y, &format!("**{}**", 3 * p)));
        blocks.push(block(p, "body", (200.0, 210.0), &format!("Body text of page {p}.")));
        pages.push((p as u32, format!("100\n### {}\n\n# 1\n\nBody text of page {p}.\n\n", 3 * p)));
    }
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        assert!(has_line(chunk, "# 1"), "page {page}: {chunk:?}");
        assert!(has_line(chunk, "100"), "page {page}: {chunk:?}");
        assert!(has_line(chunk, &format!("### {}", 3 * page)), "page {page}: {chunk:?}");
    }
}

/// The document is numbered (a footer and folio on its first pages), but the
/// repeated `Source:` line ends the body of later, unnumbered pages: content.
#[test]
fn a_source_line_ending_unnumbered_pages_stays() {
    const NUMBERED: usize = 3;
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "body", TAB_Y, &format!("Top line {p}")));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p}.")));
        if p <= NUMBERED {
            blocks.push(block(p, "body", FOOTER_Y, FOOTER));
            blocks.push(block(p, "heading", FOLIO_Y, &format!("**{}**", folio(p))));
            pages.push((p as u32, format!("Body text of page {p}.\n\n### {}\n{FOOTER}\n\n", folio(p))));
        } else {
            blocks.push(block(p, "body", FOOTER_Y, SOURCE));
            pages.push((p as u32, format!("Body text of page {p}.\n\n{SOURCE}\n\n")));
        }
    }
    run(&mut blocks, &mut pages);
    for (page, chunk) in pages.iter().filter(|(p, _)| *p as usize > NUMBERED) {
        assert!(has_line(chunk, SOURCE), "page {page}: {chunk:?}");
    }
}

/// A chapter opener page prints the chapter title as content; the same title
/// then runs at the top of every chapter page. Every running copy goes, the
/// opener's title stays.
#[test]
fn a_running_head_repeating_an_earlier_chapter_title_goes_everywhere() {
    let mut blocks = vec![block(1, "title", BODY_Y, &format!("**{HEAD}**"))];
    let mut pages = vec![(1u32, format!("**{HEAD}**\n\n"))];
    for p in 2..=PAGES {
        blocks.push(block(p, "body", HEAD_Y, HEAD));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p} about population.")));
        pages.push((p as u32, format!("{HEAD}\n\nBody text of page {p} about population.\n\n")));
    }
    run(&mut blocks, &mut pages);
    assert!(has_line(&pages[0].1, &format!("**{HEAD}**")), "{:?}", pages[0].1);
    for (page, chunk) in pages.iter().skip(1) {
        assert!(!has_line(chunk, HEAD), "page {page}: {chunk:?}");
    }
}

/// Without an earlier content copy, the first running copy is kept as before.
#[test]
fn a_running_head_without_an_earlier_copy_keeps_its_first_occurrence() {
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "body", HEAD_Y, HEAD));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p} about population.")));
        pages.push((p as u32, format!("{HEAD}\n\nBody text of page {p} about population.\n\n")));
    }
    run(&mut blocks, &mut pages);
    let kept: Vec<u32> = pages.iter().filter(|(_, c)| has_line(c, HEAD)).map(|(p, _)| *p).collect();
    assert_eq!(kept, vec![1]);
}

/// A chart value equal to the chapter tab, in the page body, stays.
#[test]
fn a_body_value_equal_to_the_tab_number_stays() {
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, true)).collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|p| (p as u32, page_md(p).replacen("\n\nBody", &format!("\n\n{TAB}\n\nBody"), 1)))
        .collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        assert!(has_line(chunk, TAB), "page {page}: {chunk:?}");
        assert!(!has_line(chunk, &format!("# {TAB}")), "page {page}: {chunk:?}");
    }
}

/// A dated line beside the bottom of a tall paragraph (a reference in the
/// other column) is not on the page's edge line, even on numbered pages.
#[test]
fn a_dated_line_beside_a_tall_bottom_paragraph_is_content() {
    const REFERENCE: &str = "Northwind annual review, edition 2019";
    let mut blocks = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "body", (990.0, 1000.0), &folio(p)));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p}.")));
        blocks.push(block(p, "body", (20.0, 95.0), &format!("Tall closing paragraph of page {p} in the left column.")));
        blocks.push(block(p, "body", (60.0, 70.0), REFERENCE));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, REFERENCE).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, REFERENCE));
}

/// A contents entry carries the chapter title with its page number: it is not
/// a copy of the running head, so the chapter heading that opens the chapter
/// (the first running copy) stays.
#[test]
fn a_contents_entry_does_not_drop_the_chapter_heading() {
    const TITLE: &str = "Leverage in the Northwind Sector";
    let mut blocks = vec![block(1, "body", BODY_Y, &format!("{TITLE} 27"))];
    let mut pages = vec![(1u32, format!("{TITLE} 27\n\n"))];
    blocks.push(block(1, "heading", TAB_Y, "Contents"));
    // Each page closes with a line of its own, so the bands are the page's.
    for p in 1..=PAGES {
        blocks.push(block(p, "body", (100.0, 110.0), &format!("Closing line of page {p}.")));
    }
    blocks.push(block(2, "heading", TAB_Y, &format!("3 {TITLE}")));
    blocks.push(block(2, "body", BODY_Y, "Body text of page 2."));
    pages.push((2, format!("# 3 {TITLE}\n\nBody text of page 2.\n\n")));
    for p in 3..=PAGES {
        let head = format!("{TITLE} {}", p + 25);
        blocks.push(block(p, "body", TAB_Y, &head));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p}.")));
        pages.push((p as u32, format!("{head}\n\nBody text of page {p}.\n\n")));
    }
    run(&mut blocks, &mut pages);
    assert!(has_line(&pages[0].1, &format!("{TITLE} 27")), "{:?}", pages[0].1);
    assert!(has_line(&pages[1].1, &format!("# 3 {TITLE}")), "{:?}", pages[1].1);
}

/// The same words as content pages before the running head starts (a column
/// header, a contents list) are no chapter opener: the first running copy
/// stays.
#[test]
fn a_distant_content_copy_keeps_the_first_running_copy() {
    let mut blocks = vec![block(1, "body", BODY_Y, HEAD)];
    let mut pages = vec![(1u32, format!("{HEAD}\n\n"))];
    blocks.push(block(2, "body", BODY_Y, "Body text of page 2."));
    pages.push((2, "Body text of page 2.\n\n".to_string()));
    // Every page spans the same height, so page 1's copy is in its body.
    for p in 1..=PAGES {
        blocks.push(block(p, "body", (100.0, 110.0), &format!("Closing line of page {p}.")));
        blocks.push(block(p, "body", TAB_Y, &format!("Top line of page {p}.")));
    }
    for p in 3..=PAGES {
        blocks.push(block(p, "body", HEAD_Y, HEAD));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p} about population.")));
        pages.push((p as u32, format!("{HEAD}\n\nBody text of page {p} about population.\n\n")));
    }
    run(&mut blocks, &mut pages);
    let kept: Vec<u32> = pages.iter().filter(|(_, c)| has_line(c, HEAD)).map(|(p, _)| *p).collect();
    assert_eq!(kept, vec![1, 3]);
}

/// The folio vouches for the line it sits on. A year-bearing head at the top
/// of pages numbered at the bottom is trusted only where the folio is seen.
#[test]
fn a_year_head_off_the_folio_line_needs_the_folio_on_its_page() {
    const YEAR_HEAD: &str = "Northwind Data Book, 2023";
    const NO_FOLIO_BLOCK: usize = 4;
    let mut blocks = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "body", TAB_Y, YEAR_HEAD));
        blocks.push(block(p, "body", BODY_Y, &format!("Body text of page {p}.")));
        if p != NO_FOLIO_BLOCK {
            blocks.push(block(p, "body", FOLIO_Y, &folio(p)));
        } else {
            blocks.push(block(p, "body", FOLIO_Y, &format!("Closing line of page {p}.")));
        }
    }
    tag_running_furniture(&mut blocks);
    let kinds: Vec<(usize, String)> = blocks.iter().filter(|b| b.text == YEAR_HEAD).map(|b| (b.page, b.kind.clone())).collect();
    for (page, kind) in &kinds {
        assert_eq!(kind == "header", *page != NO_FOLIO_BLOCK, "{kinds:?}");
    }
}

/// The folio block is found at the page edge, but the markdown carries no bare
/// folio line (the folio was fused elsewhere). A chart value equal to the
/// folio inside the page body is content and stays.
#[test]
fn a_body_value_equal_to_the_folio_stays_when_the_folio_line_is_absent() {
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, true)).collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|p| {
            let f = folio(p);
            let md = format!(
                "# {TAB}\n{HEAD}\n\nBody text of page {p} about population.\n\nChart: share by year\n{f}\n\nClosing text of page {p}.\n\n{FOOTER}\n\n"
            );
            (p as u32, md)
        })
        .collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        assert!(has_line(chunk, &folio(*page as usize)), "page {page}: {chunk:?}");
    }
}

/// A numbered step set as a heading opens several pages at their top edge,
/// with no running frame (no folio, no running line) on those pages: it is
/// content, not a chapter tab.
#[test]
fn a_constant_number_heading_on_unframed_pages_stays() {
    let mut blocks = Vec::new();
    let mut pages = Vec::new();
    for p in 1..=PAGES {
        blocks.push(block(p, "heading", TAB_Y, "1"));
        blocks.push(block(p, "body", BODY_Y, &format!("Step one of procedure {p}: open the valve.")));
        pages.push((p as u32, format!("## 1\nStep one of procedure {p}: open the valve.\n\n")));
    }
    run(&mut blocks, &mut pages);
    for (page, chunk) in &pages {
        assert!(has_line(chunk, "## 1"), "page {page}: {chunk:?}");
    }
}

/// A number heading at the top edge of only two framed pages is too little
/// evidence for a chapter tab: it stays.
#[test]
fn a_number_heading_at_the_edge_of_two_pages_stays() {
    const TAB_ON: usize = 2;
    let mut blocks: Vec<DocBlock> = (1..=PAGES)
        .flat_map(|p| page_blocks(p, true))
        .filter(|b| b.page <= TAB_ON || b.text != format!("**{TAB}**"))
        .collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|p| {
            let md = page_md(p);
            (p as u32, if p <= TAB_ON { md } else { md.replacen(&format!("# {TAB}\n"), "", 1) })
        })
        .collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in pages.iter().filter(|(p, _)| *p as usize <= TAB_ON) {
        assert!(has_line(chunk, &format!("# {TAB}")), "page {page}: {chunk:?}");
    }
}

/// Column order can put the frame in the middle of the page's markdown: the
/// tab follows the running footer between the two columns. Beside the dropped
/// footer it is furniture too.
#[test]
fn a_tab_emitted_beside_a_dropped_footer_mid_page_goes() {
    let mut blocks: Vec<DocBlock> = (1..=PAGES).flat_map(|p| page_blocks(p, true)).collect();
    let mut pages: Vec<(u32, String)> = (1..=PAGES)
        .map(|p| {
            let md = format!(
                "{HEAD}\n\nBody text of page {p} about population.\n\n{FOOTER}\n# {TAB}\nSecond column of page {p}.\n\nClosing text of page {p}.\n\n### {}\n\n",
                folio(p)
            );
            (p as u32, md)
        })
        .collect();
    run(&mut blocks, &mut pages);
    for (page, chunk) in pages.iter().skip(1) {
        assert!(!has_line(chunk, &format!("# {TAB}")), "page {page}: {chunk:?}");
        assert!(has_line(chunk, &format!("Second column of page {page}.")), "page {page}: {chunk:?}");
    }
}
