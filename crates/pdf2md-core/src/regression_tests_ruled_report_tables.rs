//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Annual-report style ruled tables that must stay tables:
//!
//! * a statistics table whose header row is five consecutive years over
//!   right-aligned value columns, with two label-only group rows between the
//!   header and the first value row (so the first values sit far below the
//!   years). The year row is an evenly stepped run beside drawn ink, the shape
//!   of a chart's category axis, but the value rows under it make it a table
//!   header;
//! * a two-column report list (title | month) whose rows are separated by
//!   full-width rules, some titles wrapping onto a second line.
//!
//! And guards: two prose columns between full-width rules, and a ruled list of
//! one-column items, are not tables. All content is synthetic.

use super::regression_tests_charts::{convert, flat, Page};
use super::regression_tests_common::*;

/// Body size of the report tables.
const SIZE: f64 = 7.0;
/// Row pitch of the report tables.
const PITCH: f64 = 14.0;
/// Rule distance below a row's baseline.
const RULE_BELOW: f64 = 4.0;
/// Frame of the tables.
const LEFT: f64 = 90.0;
const RIGHT: f64 = 520.0;
/// Right edges of the five year columns.
const YEAR_RIGHT: [f64; 5] = [286.0, 340.0, 394.0, 448.0, 501.0];
/// Left edge of the row labels.
const LABEL_X: f64 = 97.0;

/// Title bar, then a shaded header band holding `labels` (x, text) with
/// dividers at `dividers`; returns the header's bottom rule.
fn title_and_header(p: &mut Page, title: &str, top: f64, labels: &[(f64, &str)], dividers: &[f64]) -> f64 {
    p.bar(LEFT, top - 20.0, RIGHT - LEFT, 20.0, 0.8);
    p.text(true, 9.0, LABEL_X, top - 14.0, title);
    let (h_top, h_bottom) = (top - 20.0, top - 37.0);
    p.bar(LEFT, h_bottom, RIGHT - LEFT, h_top - h_bottom, 0.9);
    p.line(LEFT, h_top, RIGHT, h_top);
    for &x in dividers {
        p.line(x, h_bottom, x, h_top);
    }
    for &(x, s) in labels {
        p.text(false, SIZE, x, h_bottom + 5.0, s);
    }
    p.line(LEFT, h_bottom, RIGHT, h_bottom);
    h_bottom
}

/// Rows of the year table: a label and five values, or a label alone.
const YEAR_ROWS: [(&str, Option<[&str; 5]>); 10] = [
    ("Top-level placeholder holding firms", None),
    ("Holdings above the sample threshold", None),
    ("Firm count", Some(["31", "29", "30", "27", "33"])),
    ("Pooled assets (synthetic units)", Some(["2,418", "2,377", "2,903", "3,112", "3,054"])),
    ("Reviews completed", Some(["24", "26", "22", "35", "31"])),
    ("By the central office", Some(["24", "26", "22", "35", "31"])),
    ("Holdings at or below the threshold", None),
    ("Firm count", Some(["81", "84", "86", "92", "97"])),
    ("Pooled assets (synthetic units)", Some(["17", "19", "16", "18", "21"])),
    ("Reviews completed", Some(["43", "45", "48", "51", "57"])),
];

fn year_table_page() -> Page {
    let mut p = Page::default();
    p.text(false, 10.0, LABEL_X, 700.0, "The placeholder tables below summarise five years of synthetic reviews.");
    let mut labels: Vec<(f64, &str)> = vec![(158.0, "Entity/item")];
    let years = ["2024", "2023", "2022", "2021", "2020"];
    for (r, y) in YEAR_RIGHT.iter().zip(years) {
        labels.push((r - 0.556 * SIZE * 4.0, y));
    }
    let dividers: Vec<f64> = YEAR_RIGHT.iter().map(|r| r - 40.0).collect();
    let mut y = title_and_header(&mut p, "Table 9.2. Placeholder holding firms, 2020-24", 660.0, &labels, &dividers);
    for (label, values) in YEAR_ROWS {
        y -= PITCH;
        p.text(false, SIZE, LABEL_X, y + RULE_BELOW, label);
        for (r, v) in YEAR_RIGHT.iter().zip(values.iter().flatten()) {
            p.right(SIZE, *r, y + RULE_BELOW, v);
        }
        p.line(LEFT, y, RIGHT, y);
    }
    p
}

/// The year header row over value rows is a table header, not a chart axis:
/// the table comes out as one GFM table with the years as its header.
#[test]
fn year_header_table_with_group_rows_is_a_table_not_a_chart() {
    let md = convert(&year_table_page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "year table lost:\n{md}");
    let t = &tables[0];
    assert!(t[0].iter().any(|c| c == "2024") && t[0].iter().any(|c| c == "2020"), "header lost: {t:?}\n{md}");
    assert!(t.iter().any(|r| r.join("|") == "Firm count|31|29|30|27|33"), "row link lost: {t:?}");
    assert!(t.iter().any(|r| r.join("|") == "Reviews completed|43|45|48|51|57"), "row link lost: {t:?}");
    assert!(!md.contains("2024 2023 2022"), "year header dumped as an axis line:\n{md}");
}

/// Rows of the two-column report list: title lines and the month.
const REPORT_ROWS: [(&[&str], &str); 7] = [
    (&["Review of placeholder staff guidance on sample records"], "January"),
    (&["Loss review of a synthetic regional bank"], "February"),
    (&["Results of control testing of the sample projection system (nonpublic)"], "February"),
    (
        &["Placeholder council financial statements as of and for the years ended", "December 31, 2031 and 2030, and independent auditors' report"],
        "February",
    ),
    (&["Results of control testing of the sample embargo application (nonpublic)"], "April"),
    (
        &["Synthetic facility followed its lending program and can enhance monitoring", "and collection processes"],
        "September",
    ),
    (&["2031 audit of the placeholder information program"], "October"),
];

/// Left edge of the month column and the header divider.
const MONTH_X: f64 = 450.0;
const MONTH_DIVIDER: f64 = 413.0;

fn report_list_page() -> Page {
    let mut p = Page::default();
    p.text(false, 10.0, LABEL_X, 700.0, "During the year the placeholder office issued the synthetic reports listed below.");
    let labels = [(238.0, "Report title"), (447.0, "Month issued")];
    let mut y = title_and_header(&mut p, "Table Z.1. Placeholder reports issued in 2031", 660.0, &labels, &[MONTH_DIVIDER]);
    for (title, month) in REPORT_ROWS {
        let h = PITCH + (title.len() as f64 - 1.0) * 10.0;
        let mut ly = y - RULE_BELOW - 6.0;
        for (k, line) in title.iter().enumerate() {
            let x = if k == 0 { LABEL_X } else { LABEL_X + 7.0 };
            p.text(false, SIZE, x, ly, line);
            ly -= 10.0;
        }
        p.text(false, SIZE, MONTH_X, ly + 10.0, month);
        y -= h;
        p.line(LEFT, y, RIGHT, y);
    }
    p
}

/// A two-column ruled report list is one two-column table; a wrapped title is
/// one cell.
#[test]
fn two_column_ruled_report_list_is_a_table() {
    let md = convert(&report_list_page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "report list not a table:\n{md}");
    let t = &tables[0];
    assert_eq!(t[0], vec!["Report title".to_string(), "Month issued".to_string()], "header: {t:?}");
    assert!(t.iter().any(|r| r.join("|") == "Loss review of a synthetic regional bank|February"), "{t:?}");
    let wrapped = "Synthetic facility followed its lending program and can enhance monitoring and collection processes|September";
    assert!(t.iter().any(|r| r.join("|") == wrapped), "wrapped title split: {t:?}");
}

/// Two prose columns whose paragraphs are separated by full-width rules are
/// prose, not a two-column table.
#[test]
fn two_prose_columns_between_rules_are_not_a_table() {
    let mut p = Page::default();
    let paras = [
        ["The placeholder office reviewed every", "sample program during the period and"],
        ["reported its synthetic findings to the", "board in a series of placeholder notes"],
        ["Each note described the sample controls", "and the steps planned for the next term"],
        ["Further placeholder reviews are planned", "for the coming synthetic reporting year"],
    ];
    let mut y = 680.0;
    p.line(LEFT, y + 10.0, RIGHT, y + 10.0);
    for para in paras {
        for k in 0..2 {
            p.text(false, 10.0, LABEL_X, y - 12.0 * k as f64, para[k]);
            p.text(false, 10.0, 320.0, y - 12.0 * k as f64, para[1 - k]);
        }
        y -= 34.0;
        p.line(LEFT, y + 10.0, RIGHT, y + 10.0);
    }
    let md = convert(&p);
    assert!(parse_gfm_tables(&md).is_empty(), "ruled prose became a table:\n{md}");
}

/// A ruled list of one-column items (no second column) is left as text.
#[test]
fn ruled_one_column_item_list_is_not_a_table() {
    let mut p = Page::default();
    let mut y = 680.0;
    p.line(LEFT, y, RIGHT, y);
    for item in ["Placeholder item one", "Placeholder item two", "Placeholder item three", "Placeholder item four"] {
        y -= PITCH;
        p.text(false, SIZE, LABEL_X, y + RULE_BELOW, item);
        p.line(LEFT, y, RIGHT, y);
    }
    let md = convert(&p);
    assert!(parse_gfm_tables(&md).is_empty(), "ruled item list became a table:\n{md}");
    assert!(flat(&md).contains("Placeholder item three"), "{md}");
}

/// Footnote marker size and rise for the prose line above a table.
const MARKER_SIZE: f64 = 6.0;
const MARKER_RISE: f64 = 4.0;

/// A prose line whose footnote marker is a raised small digit.
fn footnoted_prose(p: &mut Page, y: f64) {
    p.runs(
        LABEL_X,
        y,
        &[(10.0, 0.0, "The office filed 9 placeholder informations,"), (MARKER_SIZE, MARKER_RISE, "1"), (10.0, 0.0, " 15 sample indictments.")],
    );
}

/// Control: on a page without a table the marker is a superscript.
#[test]
fn footnote_marker_in_prose_is_a_superscript() {
    let mut p = Page::default();
    footnoted_prose(&mut p, 720.0);
    let md = convert(&p);
    assert!(md.contains("informations,$^{1}$ 15"), "marker flattened:\n{md}");
}

/// A table on the page must not change how the prose above it renders: the
/// marker stays a superscript instead of reading as part of the next number.
#[test]
fn footnote_marker_in_prose_above_a_table_stays_a_superscript() {
    let mut p = report_list_page();
    footnoted_prose(&mut p, 720.0);
    let md = convert(&p);
    assert_eq!(parse_gfm_tables(&md).len(), 1, "report list not a table:\n{md}");
    assert!(md.contains("informations,$^{1}$ 15"), "marker flattened beside a table:\n{md}");
}
