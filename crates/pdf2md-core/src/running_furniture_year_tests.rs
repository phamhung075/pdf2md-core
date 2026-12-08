// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Running heads/feet that carry an edition year ("TEF, édition 2020 – Insee
//! Références") or have the folio fused onto the line ("12 TEF, édition 2020
//! – …", "… – Territoire 13") are still furniture, while amounts, distinct
//! years, numbered captions and dated references above the page edge stay
//! content. Synthetic blocks and pages.

use crate::furniture::apply_furniture;
use crate::layout::DocBlock;
use crate::running_lines::tag_running_furniture;
use crate::ConversionOptions;

/// Page body spans y = 0 (bottom) to 1000 (top); bands are the outer tenths.
const PAGE_TOP: f64 = 1000.0;
const TOP_Y: f64 = 980.0;
const BOTTOM_Y: f64 = 20.0;
const PAGES: usize = 6;
/// Printed folio of PDF page `p` (front matter shifts the numbering).
const FOLIO_OFFSET: usize = 7;

const VERSO_FOOTER: &str = "TEF, édition 2020 – Insee Références";
const RECTO_FOOTER: &str = "Insee Références, édition 2020 – Territoire";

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

/// A page whose top is anchored at `PAGE_TOP`; its lowest text is the lowest
/// of `extra`, so a footer placed at `BOTTOM_Y` sits at the page's edge.
fn page_blocks(page: usize, extra: &[(f64, String)]) -> Vec<DocBlock> {
    let mut v = vec![block(page, PAGE_TOP, &format!("anchor {page}"))];
    v.extend(extra.iter().map(|(y, t)| block(page, *y, t)));
    v
}

fn kinds_of(blocks: &[DocBlock], text: &str) -> Vec<String> {
    blocks.iter().filter(|b| b.text == text).map(|b| b.kind.clone()).collect()
}

#[test]
fn a_footer_carrying_an_edition_year_is_tagged() {
    let mut blocks = Vec::new();
    // The pages are numbered (a folio beside the footer): on unnumbered pages
    // the same line is a repeated note (`running_folio_evidence_tests`).
    for page in 1..=4 {
        let folio = (page + FOLIO_OFFSET).to_string();
        blocks.extend(page_blocks(page, &[(BOTTOM_Y, VERSO_FOOTER.to_string()), (BOTTOM_Y, folio)]));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, VERSO_FOOTER).iter().all(|k| k == "footer"), "{:?}", kinds_of(&blocks, VERSO_FOOTER));
}

#[test]
fn a_footer_with_its_folio_fused_on_is_tagged() {
    let mut blocks = Vec::new();
    let texts: Vec<String> = (1..=PAGES).map(|p| format!("{} {VERSO_FOOTER}", p + FOLIO_OFFSET)).collect();
    for (i, t) in texts.iter().enumerate() {
        blocks.extend(page_blocks(i + 1, &[(BOTTOM_Y, t.clone())]));
    }
    tag_running_furniture(&mut blocks);
    for t in &texts {
        assert_eq!(kinds_of(&blocks, t), vec!["footer".to_string()], "{t}");
    }
}

#[test]
fn distinct_years_and_numbered_captions_are_not_furniture() {
    // A different year on each page, and a short caption whose only constant
    // part is one word, are per-page content.
    let mut blocks = Vec::new();
    for page in 1..=PAGES {
        blocks.extend(page_blocks(
            page,
            &[
                (TOP_Y, format!("Figure {page}")),
                (BOTTOM_Y, format!("Rapport annuel {}", 2015 + page)),
            ],
        ));
    }
    tag_running_furniture(&mut blocks);
    let probed: Vec<(&String, &String)> = blocks
        .iter()
        .filter(|b| b.text.starts_with("Figure") || b.text.starts_with("Rapport"))
        .map(|b| (&b.text, &b.kind))
        .collect();
    assert_eq!(probed.len(), 2 * PAGES);
    assert!(probed.iter().all(|(_, k)| *k == "body"), "{probed:?}");
}

#[test]
fn an_amount_row_with_a_year_is_still_data() {
    const ROW: &str = "Total 2020 : 1 234,56";
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.extend(page_blocks(page, &[(BOTTOM_Y, ROW.to_string())]));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, ROW).iter().all(|k| k == "body"));
}

/// The yearbook shape end to end: the recto footer is a title block plus a
/// separate folio block, but the markdown carries them fused on one heading
/// line; the verso footer has the folio fused in both. Only page 1 keeps them.
#[test]
fn fused_folio_running_lines_are_dropped_from_later_pages() {
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=PAGES {
        let folio = page + FOLIO_OFFSET;
        let body = format!("Body paragraph number {page} about the economy.");
        if page % 2 == 1 {
            blocks.extend(page_blocks(
                page,
                &[(500.0, body.clone()), (BOTTOM_Y, RECTO_FOOTER.to_string()), (BOTTOM_Y, folio.to_string())],
            ));
            page_md.push((page as u32, format!("{body}\n\n## {RECTO_FOOTER} {folio}")));
        } else {
            let foot = format!("{folio} {VERSO_FOOTER}");
            blocks.extend(page_blocks(page, &[(500.0, body.clone()), (BOTTOM_Y, foot.clone())]));
            page_md.push((page as u32, format!("{body}\n{foot}")));
        }
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    let all: String = page_md.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>().join("\n");
    assert_eq!(all.matches(RECTO_FOOTER).count(), 1, "{all}");
    assert_eq!(all.matches(VERSO_FOOTER).count(), 1, "{all}");
    for page in 1..=PAGES {
        assert!(all.contains(&format!("Body paragraph number {page} ")), "{all}");
    }
}

/// A dated reference ("« Repères 2019 », Depp, août 2019.") that ends a
/// bibliography in the bottom band of several pages sits above the running
/// footer, not at the page edge: it is content and keeps its year protection.
#[test]
fn a_dated_reference_above_the_page_edge_is_content() {
    const REFERENCE: &str = "• « Repères et références statistiques 2019 », Depp, août 2019.";
    const REFERENCE_Y: f64 = 60.0;
    let mut blocks = Vec::new();
    for page in 1..=4 {
        blocks.extend(page_blocks(
            page,
            &[(REFERENCE_Y, REFERENCE.to_string()), (BOTTOM_Y, VERSO_FOOTER.to_string())],
        ));
    }
    tag_running_furniture(&mut blocks);
    assert!(kinds_of(&blocks, REFERENCE).iter().all(|k| k == "body"), "{:?}", kinds_of(&blocks, REFERENCE));
}

/// The folio printed beside a running line is furniture with it: once the
/// line is dropped the bare page number must not survive as an orphan (it
/// surfaced as a `## 13` heading). A bare number elsewhere on the page stays.
#[test]
fn the_folio_beside_a_dropped_running_line_goes_with_it() {
    const BODY_NUMBER: &str = "42";
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=PAGES {
        let folio = (page + FOLIO_OFFSET).to_string();
        blocks.extend(page_blocks(
            page,
            &[(500.0, BODY_NUMBER.to_string()), (BOTTOM_Y, RECTO_FOOTER.to_string()), (BOTTOM_Y, folio.clone())],
        ));
        page_md.push((page as u32, format!("Body text of page {page}.\n{BODY_NUMBER}\nMore body text.\n*{RECTO_FOOTER}*\n## {folio}")));
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    for (page, chunk) in &page_md {
        let folio = (*page as usize + FOLIO_OFFSET).to_string();
        let has_folio = chunk.lines().any(|l| l.trim_start_matches(['#', ' ']) == folio);
        assert_eq!(has_folio, *page == 1, "page {page}: {chunk}");
        assert!(chunk.lines().any(|l| l == BODY_NUMBER), "page {page}: {chunk}");
    }
}

/// A running footer that is a page's last line, with no trailing separator in
/// the chunk, leaves a line break behind so pages are not welded together.
#[test]
fn dropping_a_last_line_footer_keeps_the_page_break() {
    let mut blocks = Vec::new();
    let mut page_md: Vec<(u32, String)> = Vec::new();
    for page in 1..=PAGES {
        let body = format!("Body paragraph number {page}.");
        // Numbered pages; the folio block is not in the markdown chunk.
        let folio = (page + FOLIO_OFFSET).to_string();
        blocks.extend(page_blocks(page, &[(500.0, body.clone()), (BOTTOM_Y, VERSO_FOOTER.to_string()), (BOTTOM_Y, folio)]));
        page_md.push((page as u32, format!("{body}\n{VERSO_FOOTER}")));
    }
    apply_furniture(&ConversionOptions::default(), &mut page_md, &mut blocks);
    for (page, chunk) in page_md.iter().skip(1) {
        assert!(!chunk.contains(VERSO_FOOTER), "page {page}: {chunk:?}");
        assert!(chunk.ends_with("\n\n"), "page {page}: {chunk:?}");
    }
}
