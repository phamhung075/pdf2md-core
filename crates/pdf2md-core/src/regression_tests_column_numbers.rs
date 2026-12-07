//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic *column-numbered statistical table* in the style of government
//! data books: a bold caption and a small units subtitle, a header band of
//! regular-weight labels set at the body size on staggered baselines (a stub
//! label vertically centred over the band, group labels centred over two or
//! three columns, two-line labels beside one-line year labels), a row that
//! numbers the value columns `(1) (2) ... (n)` right above the body,
//! right-aligned values, a bold totals row, a label-only section row, a stub
//! label wrapped onto a second line, thin per-column rules, and footnote prose
//! at the body size right under the last row. All content is synthetic
//! placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 7.0;
const LEFT: f64 = 39.0;
/// Centres of the value columns (the `(n)` labels sit centred on them).
const CENTRES: [f64; 6] = [265.0, 322.0, 375.0, 432.0, 492.0, 548.0];
/// A value's right edge sits this far right of its column centre.
const VALUE_RIGHT_OF_CENTRE: f64 = 18.0;
/// Left and right edges of the drawn rules, and the stub/value boundary.
const RULE_X0: f64 = 36.0;
const RULE_X1: f64 = 576.0;
const STUB_X1: f64 = 236.0;
const CAPTION_Y: f64 = 718.0;
const SUBTITLE_Y: f64 = 709.0;
const TOP_RULE_Y: f64 = 705.4;
const GROUP_Y: f64 = 692.0;
const GROUP_RULE_Y: f64 = 686.3;
const STUB_LABEL_Y: f64 = 672.0;
const SHARE_Y: f64 = 673.0;
const YEAR_Y: f64 = 669.0;
const SHARE_TAIL_Y: f64 = 664.0;
const NUMBER_RULE_Y: f64 = 658.2;
const NUMBER_Y: f64 = 650.0;
const BODY_RULE_Y: f64 = 646.1;
const FIRST_ROW_Y: f64 = 638.0;
const ROW_PITCH: f64 = 11.0;
/// Baseline step between a wrapped stub label's two lines.
const WRAP_STEP: f64 = 8.0;
const INDENT: f64 = 7.0;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn centred(out: &mut String, centre: f64, y: f64, s: &str) {
    out.push_str(&text("F1", SIZE, centre - 0.5 * width(s, SIZE), y, s));
}

/// A thin rule drawn as one segment per column, the way spreadsheet exports
/// stroke cell borders.
fn rule(out: &mut String, x0: f64, y: f64) {
    let mut edges = vec![x0];
    if x0 < STUB_X1 {
        edges.push(STUB_X1);
    }
    for w in CENTRES.windows(2) {
        edges.push(0.5 * (w[0] + w[1]));
    }
    edges.push(RULE_X1);
    for e in edges.windows(2) {
        out.push_str(&format!("0.5 w {:.2} {y:.2} m {:.2} {y:.2} l S\n", e[0], e[1]));
    }
}

/// `(label, indent level, values, bold)`; an empty value list is a
/// label-only section row.
type Row = (&'static str, usize, [&'static str; 6], bool);

const ROWS: [Row; 6] = [
    ("All sample items, total", 0, ["4,901,514,194", "4,694,335,168", "100.0", "659,051,685", "4,035,283,483", "100.0"], true),
    ("Sample business receipts", 0, ["475,871,099", "456,940,780", "9.7", "43,854,645", "413,086,135", "10.2"], true),
    ("Placeholder ledger kind", 1, ["474,468,574", "454,962,812", "9.7", "n.a.", "n.a.", "n.a."], false),
    ("Synthetic unrelated ledger kind", 1, ["1,402,525", "1,977,968", "[3]", "n.a.", "n.a.", "n.a."], false),
    ("Sample payroll receipts", 0, ["1,417,809,803", "1,566,109,766", "33.4", "144,723,954", "1,421,385,812", "35.2"], true),
    ("Railway placeholder fund", 1, ["6,148,312", "7,218,291", "0.2", "14,726", "7,203,565", "0.2"], false),
];
/// A section row without values, then a stub label wrapped onto a second
/// line whose last line carries the values.
const SECTION: &str = "Sample sundry receipts:";
const WRAPPED: [&str; 2] = ["Placeholder survivors, disability,", "and sample insurance, total [4]"];
const WRAPPED_VALUES: [&str; 6] = ["1,404,615,026", "1,550,944,750", "33.0", "144,547,165", "1,406,397,585", "34.9"];
const FOOTNOTES: [&str; 3] = [
    "n.a. = Not available.",
    "[1] Gross receipts include synthetic placeholder adjustments in addition to the base amounts of every kind.",
    "[2] Includes refunds resulting from placeholder reviews and other refunds recorded in the synthetic ledger.",
];
const CAPTION: &str = "Table 4.  Sample Receipts and Refunds, by Kind of Item, Fiscal Years 2031 and 2032";
const SUBTITLE: &str = "[Money amounts are in thousands of placeholder units]";
/// A group label centred over the first three value columns.
const GROSS: &str = "Gross sample receipts, all kinds [1]";

fn value_line(out: &mut String, label: &str, indent: usize, values: &[&str], bold: bool, y: f64) {
    let font = if bold { "F2" } else { "F1" };
    out.push_str(&text(font, SIZE, LEFT + indent as f64 * INDENT, y, label));
    for (v, c) in values.iter().zip(CENTRES) {
        out.push_str(&text(font, SIZE, c + VALUE_RIGHT_OF_CENTRE - width(v, SIZE), y, v));
    }
}

fn page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", 10.0, LEFT, CAPTION_Y, CAPTION));
    out.push_str(&text("F1", 6.0, LEFT, SUBTITLE_Y, SUBTITLE));
    rule(&mut out, RULE_X0, TOP_RULE_Y);
    centred(&mut out, CENTRES[1], GROUP_Y, GROSS);
    centred(&mut out, CENTRES[3], GROUP_Y, "Refunds [2]");
    centred(&mut out, 0.5 * (CENTRES[4] + CENTRES[5]), GROUP_Y, "Net receipts");
    rule(&mut out, STUB_X1, GROUP_RULE_Y);
    centred(&mut out, 0.5 * (RULE_X0 + STUB_X1), STUB_LABEL_Y, "Kind of item");
    for c in [2, 5] {
        centred(&mut out, CENTRES[c], SHARE_Y, "Share");
        centred(&mut out, CENTRES[c], SHARE_TAIL_Y, "of 2032 total");
    }
    for (c, year) in [(0, "2031"), (1, "2032"), (3, "2032"), (4, "2032")] {
        centred(&mut out, CENTRES[c], YEAR_Y, year);
    }
    rule(&mut out, STUB_X1, NUMBER_RULE_Y);
    for (c, centre) in CENTRES.iter().enumerate() {
        centred(&mut out, *centre, NUMBER_Y, &format!("({})", c + 1));
    }
    rule(&mut out, RULE_X0, BODY_RULE_Y);
    let mut y = FIRST_ROW_Y;
    for (label, indent, values, bold) in ROWS[..4].iter() {
        value_line(&mut out, label, *indent, values, *bold, y);
        y -= ROW_PITCH;
    }
    value_line(&mut out, SECTION, 0, &[], false, y);
    y -= ROW_PITCH;
    value_line(&mut out, WRAPPED[0], 1, &[], false, y);
    y -= WRAP_STEP;
    value_line(&mut out, WRAPPED[1], 1, &WRAPPED_VALUES, false, y);
    y -= ROW_PITCH;
    for (label, indent, values, bold) in ROWS[4..].iter() {
        value_line(&mut out, label, *indent, values, *bold, y);
        y -= ROW_PITCH;
    }
    rule(&mut out, RULE_X0, y + ROW_PITCH - 3.0);
    for note in FOOTNOTES {
        out.push_str(&text("F1", SIZE, LEFT, y, note));
        y -= ROW_PITCH;
    }
    out
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn row(label: &str, values: &[&str]) -> Vec<String> {
    let mut r = vec![label.to_string()];
    r.extend(values.iter().map(|s| s.to_string()));
    r
}

/// The caption's table opens right under its units subtitle: the header band
/// and the column-number row are part of the table, not loose lines that push
/// it down.
#[test]
fn column_numbered_table_opens_right_under_its_caption() {
    let md = convert(page());
    let lines: Vec<&str> = md.lines().filter(|l| !l.trim().is_empty()).collect();
    let cap = lines.iter().position(|l| l.contains("Sample Receipts and Refunds")).expect("caption kept");
    assert!(lines[cap + 1].contains("[Money amounts"), "units subtitle follows the caption:\n{md}");
    assert!(lines[cap + 2].starts_with('|'), "the table must open right under the subtitle:\n{md}");
    for loose in ["Kind of item", GROSS, "Share", "of 2032 total", "2031", "(1)"] {
        assert!(
            !lines[cap + 1..].iter().any(|l| !l.starts_with('|') && l.contains(loose)),
            "header text {loose:?} printed outside the table:\n{md}"
        );
    }
}

#[test]
fn column_numbered_table_keeps_its_header_numbers_and_rows_in_one_grid() {
    let md = convert(page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table, not fragments:\n{md}");
    let t = &tables[0];
    assert_eq!(t[0], strs(&["", GROSS, "", "", "", "Net receipts", ""]), "group header row:\n{md}");
    assert_eq!(
        t[1],
        strs(&["Kind of item", "2031", "2032", "Share<br>of 2032 total", "Refunds [2]<br>2032", "2032", "Share<br>of 2032 total"]),
        "column header row:\n{md}"
    );
    assert_eq!(t[2], strs(&["", "(1)", "(2)", "(3)", "(4)", "(5)", "(6)"]), "column-number row:\n{md}");
    let mut body: Vec<Vec<String>> = ROWS[..4].iter().map(|(l, _, v, _)| row(l, v)).collect();
    body.push(row(SECTION, &[""; 6]));
    body.push(row(&WRAPPED.join(" "), &WRAPPED_VALUES));
    body.extend(ROWS[4..].iter().map(|(l, _, v, _)| row(l, v)));
    let got: Vec<Vec<String>> = t[3..].iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect();
    assert_eq!(got, body, "body rows:\n{md}");
    for note in FOOTNOTES {
        let head: String = note.chars().take(20).collect();
        assert!(md.lines().any(|l| !l.starts_with('|') && l.contains(&head)), "footnote {head:?} must stay prose:\n{md}");
    }
}

/// A line of bare `(n)` markers inside prose (an enumeration recap) has no
/// value rows under it: it must not open a table.
#[test]
fn bare_number_markers_over_prose_do_not_open_a_table() {
    let mut out = String::new();
    out.push_str(&text("F1", SIZE, LEFT, 700.0, "The placeholder steps below are listed in synthetic order for the test."));
    for (c, centre) in CENTRES.iter().enumerate() {
        centred(&mut out, *centre, 689.0, &format!("({})", c + 1));
    }
    let prose = [
        "Each synthetic step is described in a sentence that runs across the full width of the page.",
        "A second placeholder sentence continues the same paragraph with more neutral filler words.",
        "The third sentence closes the paragraph without any numeric values or column structure.",
    ];
    for (i, p) in prose.iter().enumerate() {
        out.push_str(&text("F1", SIZE, LEFT, 678.0 - i as f64 * ROW_PITCH, p));
    }
    let md = convert(out);
    assert!(parse_gfm_tables(&md).is_empty(), "prose must not become a table:\n{md}");
    for p in prose {
        assert!(md.contains(&p[..30]), "prose lost:\n{md}");
    }
}

/// A data book repeats its running title over every page. A page that holds
/// only a caption, one column-numbered table and its notes has few
/// blank-line-separated blocks, yet the table is a real body: the running
/// title must still be kept on its first page only.
#[test]
fn running_title_over_table_only_pages_is_kept_once() {
    const RUNNING: &str = "Placeholder Statistical Data Book, 2032";
    // Distinct pages (identical pages would be collapsed as duplicate copies).
    let pages: Vec<String> = (0..4)
        .map(|i| text("F1", 9.0, 320.0, 744.0, RUNNING) + &page().replace("Table 4.", &format!("Table {}.", 4 + i)).replace("4,901,514,194", &format!("4,901,514,19{i}")))
        .collect();
    let bytes = stat_pages_pdf(&pages);
    let md = crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown;
    assert!(!parse_gfm_tables(&md).is_empty(), "tables kept:\n{md}");
    assert_eq!(md.matches(RUNNING).count(), 1, "running title repeated on every page:\n{md}");
}

/// A long table continued over several table-only pages repeats its caption
/// word for word ("...—Continued") on every continuation page. The caption
/// sits between the running title and the table, so it is content, not a
/// running header: every page keeps it.
#[test]
fn identical_continued_captions_over_table_only_pages_are_kept() {
    const CONTINUED: &str = "Fiscal Years 2031 and 2032-Continued";
    let pages: Vec<String> = (0..4)
        .map(|i| {
            let p = page().replace("4,901,514,194", &format!("4,901,514,19{i}"));
            if i == 0 { p } else { p.replace("Fiscal Years 2031 and 2032", CONTINUED) }
        })
        .collect();
    let bytes = stat_pages_pdf(&pages);
    let md = crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown;
    assert_eq!(md.matches("Sample Receipts and Refunds").count(), 4, "a caption was dropped:\n{md}");
    assert_eq!(md.matches(CONTINUED).count(), 3, "a continued caption was dropped:\n{md}");
}

/// A units subtitle set at the body size right above the header band, at the
/// margin or over the value columns, is not a column label: it stays a line
/// of its own above the table.
#[test]
fn body_size_units_subtitle_stays_out_of_the_header() {
    for x in ["39.00", "300.00"] {
        let content = page().replace(&format!("/F1 6 Tf 1 0 0 1 39.00 {SUBTITLE_Y:.2}"), &format!("/F1 {SIZE} Tf 1 0 0 1 {x} {SUBTITLE_Y:.2}"));
        let md = convert(content);
        let lines: Vec<&str> = md.lines().filter(|l| !l.trim().is_empty()).collect();
        let sub = lines.iter().position(|l| l.contains("[Money amounts")).expect("subtitle kept");
        assert!(!lines[sub].starts_with('|'), "x={x}: units subtitle taken into the table:\n{md}");
        assert!(lines[sub + 1].starts_with('|'), "x={x}: the table opens right under the subtitle:\n{md}");
    }
}
