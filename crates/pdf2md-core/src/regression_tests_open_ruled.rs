//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A headline table drawn with *interior* column rules only (statistical news
//! releases): no outer left/right rule, the value block's extent stated by the
//! header rules that run one column past the outermost column rule on each
//! side, an unruled row-label (stub) column to the left, a year spanner, a
//! month header row, a unit sub-spanner, and a second short ruled block below
//! with its own header. The prose paragraph directly above must stay prose.
//! All content is synthetic.

use super::regression_tests_charts::{convert, flat, Page};
use super::regression_tests_common::*;

/// Table text size and row pitch.
const SIZE: f64 = 9.0;
const PITCH: f64 = 12.2;
/// Outer extent of the value block (the header rules' x-range).
const BLOCK_X0: f64 = 303.0;
const BLOCK_X1: f64 = 526.0;
/// Interior column rules.
const COL_RULES: [f64; 4] = [351.0, 394.0, 437.0, 479.0];
/// Stub (row label) x of group rows and of indented rows.
const GROUP_X: f64 = 87.0;
const ROW_X: f64 = 98.0;
/// Baseline of the last prose line, the rule under the year spanner.
const PROSE_Y: f64 = 400.0;
const YEAR_RULE_Y: f64 = 370.5;
const MONTHS: [&str; 5] = ["July", "Aug.", "Sept.", "Oct.", "Nov."];

/// Column `c`'s left/right edges of the value block.
fn col_edges(c: usize) -> (f64, f64) {
    let mut edges = vec![BLOCK_X0];
    edges.extend(COL_RULES);
    edges.push(BLOCK_X1);
    (edges[c], edges[c + 1])
}

fn value_row(p: &mut Page, y: f64, label: &str, values: &[&str; 5]) {
    p.text(false, SIZE, ROW_X, y, label);
    for (c, v) in values.iter().enumerate() {
        let (l, r) = col_edges(c);
        p.centred(SIZE, 0.5 * (l + r), y, v);
    }
}

/// Header rules from `BLOCK_X0` to `BLOCK_X1`, drawn in pieces broken at the
/// column rules as the producer does.
fn header_rule(p: &mut Page, y: f64) {
    let mut x = BLOCK_X0;
    for &c in COL_RULES.iter().chain([BLOCK_X1].iter()) {
        p.line(x, y, c, y);
        x = c;
    }
}

/// Interior column rules from `top` down over `rows` row pitches, one piece
/// per row.
fn column_rules(p: &mut Page, top: f64, rows: usize) {
    for k in 0..rows {
        let (a, b) = (top - PITCH * k as f64, top - PITCH * (k + 1) as f64);
        for &x in &COL_RULES {
            p.line(x, a, x, b);
        }
    }
}

type Row = (&'static str, Option<[&'static str; 5]>);

const BLOCK1: [Row; 11] = [
    ("Personal income:", None),
    ("Current dollars", Some(["0.3", "0.2", "0.4", "0.7", "0.3"])),
    ("Disposable personal income:", None),
    ("Current dollars", Some(["0.2", "0.2", "0.4", "0.7", "0.3"])),
    ("Chained (2017) dollars", Some(["0.1", "0.0", "0.2", "0.5", "0.2"])),
    ("Personal consumption expenditures (PCE):", None),
    ("Current dollars", Some(["0.6", "0.2", "0.7", "0.3", "0.4"])),
    ("Chained (2017) dollars", Some(["0.4", "0.1", "0.5", "0.1", "0.3"])),
    ("Price indexes:", None),
    ("PCE", Some(["0.2", "0.1", "0.2", "0.2", "0.1"])),
    ("PCE, excluding food and energy", Some(["0.2", "0.2", "0.3", "0.3", "0.1"])),
];

const BLOCK2: [Row; 2] = [
    ("PCE", Some(["2.5", "2.3", "2.1", "2.3", "2.4"])),
    ("PCE, excluding food and energy", Some(["2.7", "2.7", "2.7", "2.8", "2.8"])),
];

fn headline_page() -> Page {
    let mut p = Page::default();
    p.text(false, 11.0, 72.0, PROSE_Y + 13.0, "The price index increased 0.1 percent. Excluding food and energy, the price index increased");
    p.text(false, 11.0, 72.0, PROSE_Y, "increased 0.7 percent and services increased 0.1 percent (tables 3 and 4).");
    let mid = 0.5 * (BLOCK_X0 + BLOCK_X1);
    p.centred(SIZE, mid, YEAR_RULE_Y + 2.5, "2024");
    header_rule(&mut p, YEAR_RULE_Y);
    let months_y = YEAR_RULE_Y - 11.5;
    for (c, m) in MONTHS.iter().enumerate() {
        let (l, r) = col_edges(c);
        p.centred(SIZE, 0.5 * (l + r), months_y, m);
    }
    let unit_rule = YEAR_RULE_Y - PITCH * 2.0;
    header_rule(&mut p, YEAR_RULE_Y - PITCH);
    p.centred(SIZE, mid, unit_rule + 1.5, "Percent change from preceding month");
    header_rule(&mut p, unit_rule);
    column_rules(&mut p, unit_rule, BLOCK1.len());
    let mut y = unit_rule - 9.5;
    for (label, values) in BLOCK1 {
        match values {
            Some(v) => value_row(&mut p, y, label, &v),
            None => p.text(false, SIZE, GROUP_X, y, label),
        }
        y -= PITCH;
    }
    // Second block: its own header line and rule, then two ruled rows.
    let top2 = y - 2.0 * PITCH;
    p.text(false, SIZE, GROUP_X, top2 + 2.5, "Price indexes:");
    // The caption comes as one text object per word, as the producer's spans do.
    let caption = "Percent change from month one year ago";
    let mut x = mid - 0.5 * 0.556 * SIZE * caption.len() as f64;
    for w in caption.split(' ') {
        p.text(false, SIZE, x, top2 + 2.5, w);
        let advance: f64 = format!("{w} ").bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum();
        x += advance * SIZE / 1000.0;
    }
    header_rule(&mut p, top2);
    column_rules(&mut p, top2, BLOCK2.len());
    let mut y = top2 - 9.5;
    for (label, values) in BLOCK2 {
        value_row(&mut p, y, label, &values.unwrap());
        y -= PITCH;
    }
    p
}

fn has_row(tables: &[Vec<Vec<String>>], row: &str) -> bool {
    tables.iter().flatten().any(|r| r.join("|") == row)
}

/// Every value row keeps its label and all five values in one table row,
/// including the rows below the last group label and the second block.
#[test]
fn open_ruled_table_keeps_every_row() {
    let md = convert(&headline_page());
    let tables = parse_gfm_tables(&md);
    for row in [
        "Current dollars|0.3|0.2|0.4|0.7|0.3",
        "PCE|0.2|0.1|0.2|0.2|0.1",
        "PCE, excluding food and energy|0.2|0.2|0.3|0.3|0.1",
        "PCE|2.5|2.3|2.1|2.3|2.4",
        "PCE, excluding food and energy|2.7|2.7|2.7|2.8|2.8",
    ] {
        assert!(has_row(&tables, row), "row {row:?} lost:\n{md}");
    }
}

/// The prose line just above the table stays prose.
#[test]
fn open_ruled_table_leaves_the_prose_above_it_out() {
    let md = convert(&headline_page());
    let tables = parse_gfm_tables(&md);
    assert!(
        !tables.iter().flatten().flatten().any(|c| c.contains("tables 3 and 4")),
        "prose line became a table row:\n{md}"
    );
    assert!(flat(&md).contains("services increased 0.1 percent (tables 3 and 4)."), "{md}");
}

/// Each month heads its own column.
#[test]
fn open_ruled_table_gives_each_month_its_own_column() {
    let md = convert(&headline_page());
    let tables = parse_gfm_tables(&md);
    let months = MONTHS.join("|");
    assert!(
        tables.iter().flatten().any(|r| r.join("|").ends_with(&months)),
        "months not one per column:\n{md}"
    );
}

/// The header rule under the unit sub-spanner is a column rule, not an
/// underline of the sub-spanner text.
#[test]
fn open_ruled_table_header_rule_is_not_an_underline() {
    let md = convert(&headline_page());
    assert!(!md.contains("<u>"), "header rule read as underline:\n{md}");
    assert!(flat(&md).contains("Percent change from preceding month"), "{md}");
}

/// A rule drawn in pieces under a row of spaced column labels, running from
/// the first label to the end of the last, is a header rule: no label of the row is underlined
/// (each label's own text run is overhung on one side only).
#[test]
fn rule_under_a_row_of_column_labels_is_not_an_underline() {
    let mut p = Page::default();
    p.text(false, 10.0, 72.0, 700.0, "The placeholder survey counts the sample population at each age below.");
    let labels = ["20 ans", "22 ans", "24 ans", "30 ans", "40 ans", "50 ans"];
    let mut x = 120.0;
    for l in labels {
        p.text(false, SIZE, x, 660.0, l);
        x += 60.0;
    }
    // The producer breaks the rule at each column join.
    let end = x - 60.0 + 0.556 * SIZE * 6.0;
    let mut a = 120.0;
    while a < end {
        let b = (a + 60.0).min(end);
        p.line(a, 658.5, b, 658.5);
        a = b;
    }
    let md = convert(&p);
    assert!(!md.contains("<u>"), "column-label rule read as underline:\n{md}");
    assert!(flat(&md).contains("50 ans"), "{md}");
}

/// Guards: a rule hugging a phrase, and a rule under one word inside a
/// sentence, are still underlines.
#[test]
fn hugging_rules_are_still_underlines() {
    let mut p = Page::default();
    p.text(false, 10.0, 72.0, 700.0, "Placeholder heading");
    p.line(72.0, 698.5, 72.0 + 0.556 * 10.0 * 19.0, 698.5);
    p.text(false, 10.0, 72.0, 670.0, "See the");
    p.text(false, 10.0, 72.0 + 0.556 * 10.0 * 8.0, 670.0, "sample");
    p.text(false, 10.0, 72.0 + 0.556 * 10.0 * 15.0, 670.0, "notes for the synthetic details of the survey.");
    p.line(72.0 + 0.556 * 10.0 * 8.0, 668.5, 72.0 + 0.556 * 10.0 * 14.0, 668.5);
    let md = convert(&p);
    assert!(md.contains("<u>Placeholder heading</u>"), "hugging underline lost:\n{md}");
    assert!(md.contains("<u>sample</u>"), "in-sentence underline lost:\n{md}");
}

/// Guard: a single-stroke rule running past a caption between paragraphs keeps
/// the plain overlap test (only a rule drawn in pieces is a table rule here).
#[test]
fn single_stroke_rule_past_a_caption_is_still_an_underline() {
    let mut p = Page::default();
    p.text(false, 10.0, 72.0, 700.0, "The placeholder office reviewed every sample program during the period.");
    p.text(false, 10.0, 72.0, 676.0, "Number of placeholder firms");
    // The rule runs 3 em past the caption's real Helvetica width.
    let caption = "Number of placeholder firms";
    let w: f64 = caption.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * 10.0 / 1000.0;
    p.line(72.0, 674.5, 72.0 + w + 30.0, 674.5);
    p.text(false, 10.0, 72.0, 652.0, "Each note described the sample controls and the steps planned next.");
    let md = convert(&p);
    assert!(md.contains("<u>Number of placeholder firms</u>"), "single-stroke underline lost:\n{md}");
}

/// The second block's caption, drawn word by word beside its group label, is
/// one header cell, not cut at the column rules it crosses.
#[test]
fn open_ruled_second_block_caption_stays_whole() {
    let md = convert(&headline_page());
    let tables = parse_gfm_tables(&md);
    assert!(
        tables.iter().flatten().any(|r| r.iter().any(|c| c == "Percent change from month one year ago")),
        "caption cut:\n{md}"
    );
}

/// Guard: a link underline drawn in several pieces under a text run the
/// producer emits as several spans (a URL cut into pieces) hugs the run, not
/// each span, so it stays an underline.
#[test]
fn pieced_link_underline_under_a_multi_span_run_is_still_an_underline() {
    let mut p = Page::default();
    p.text(false, 10.0, 72.0, 700.0, "The placeholder report is available online at the address below.");
    let parts = ["https://example.org/", "sample/report/", "2024-placeholder"];
    let width = |s: &str| s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * 10.0 / 1000.0;
    let mut x = 72.0;
    for part in parts {
        p.text(false, 10.0, x, 676.0, part);
        // The producer draws the link underline one piece per span.
        p.line(x, 674.5, x + width(part), 674.5);
        x += width(part);
    }
    p.text(false, 10.0, 72.0, 652.0, "Each note described the sample controls and the steps planned next.");
    let md = convert(&p);
    assert!(md.contains("<u>"), "pieced link underline lost:\n{md}");
    for part in parts {
        assert!(md.contains(part), "{part} lost:\n{md}");
    }
}

/// A closed ruled frame (outer rules drawn) with a unit caption printed above
/// its top rule, right-aligned at the frame edge: the caption is not a spanner
/// over a column group, so it does not become a header row of its own reading
/// as the head of the one value column it starts in.
#[test]
fn caption_above_a_closed_frame_is_not_a_spanner_row() {
    const CAPTION: &str = "year-to-year % change";
    let (left, right, top) = (40.0, 380.0, 600.0);
    let cols = [160.0, 215.0, 270.0, 325.0];
    let mut p = Page::default();
    p.text(false, 10.0, left, top + 30.0, "Land Purchasing Expenses");
    p.right(8.0, right - 1.0, top + 3.0, CAPTION);
    let rows: [(&str, [&str; 4]); 5] = [
        ("Large Enterprises", ["2.9", "-", "-30.6", "-3.5"]),
        ("Medium-sized Enterprises", ["13.6", "-", "-4.2", "10.9"]),
        ("Small Enterprises", ["12.8", "-", "-6.1", "10.0"]),
        ("All Enterprises", ["-4.4", "-", "-3.0", "28.6"]),
        ("All industries", ["11.1", "-", "25.4", "13.5"]),
    ];
    let pitch = 11.0;
    let head = top - 2.0 * pitch;
    let bottom = head - pitch * rows.len() as f64;
    p.line(left, top, right, top);
    for k in 0..=rows.len() {
        let y = head - pitch * k as f64;
        p.line(left, y, right, y);
    }
    for &x in [left, right].iter().chain(&cols[1..]) {
        p.line(x, top, x, bottom);
    }
    p.line(cols[0], head, cols[0], bottom);
    p.text(false, 8.0, cols[0] + 2.0, top - 8.0, "FY 2023");
    p.text(false, 8.0, cols[2] + 2.0, top - 8.0, "FY 2024");
    p.text(false, 8.0, cols[1] + 2.0, top - 19.0, "Revision rate");
    p.text(false, 8.0, cols[2] + 2.0, top - 19.0, "(Forecast)");
    p.text(false, 8.0, cols[3] + 2.0, top - 19.0, "Revision rate");
    let mut y = head - 8.0;
    for (label, values) in rows {
        p.text(false, 8.0, left + 2.0, y, label);
        for (k, v) in values.iter().enumerate() {
            let r = if k + 1 < 4 { cols[k + 1] } else { right };
            p.right(8.0, r - 2.0, y, v);
        }
        y -= pitch;
    }
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert!(
        !tables.iter().flatten().any(|r| r.iter().filter(|c| !c.trim().is_empty()).count() == 1
            && r.iter().any(|c| c == CAPTION)),
        "caption above the frame became a spanner row:\n{md}"
    );
    assert!(flat(&md).contains(CAPTION), "{md}");
    assert!(has_row(&tables, "All industries|11.1|-|25.4|13.5"), "body lost:\n{md}");
}
