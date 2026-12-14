//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Report-generator "exhibit" tables (a statistical trade release's shape):
//! a boxed header — the row-label head in its own box spanning the header
//! rows, group heads (Balance / Exports / Imports) boxed over three leaf heads
//! each — over a body whose value columns are separated by interior rules
//! only. No vertical rule closes the body on the left or right; the header
//! box's bottom rule and the closing rule under the body state its width.
//! The row labels and the last value column must stay in the table. All
//! content is synthetic.

use super::regression_tests_charts::{convert, Page};
use super::regression_tests_common::*;

/// Body text size and row pitch.
const SIZE: f64 = 8.4;
const PITCH: f64 = 10.4;
/// Outer extent of the header box and the closing rule.
const LEFT: f64 = 51.0;
const RIGHT: f64 = 561.0;
/// Interior column rules. The group rules (the stub's right edge, then a
/// double rule — two strokes 1.4pt apart — between two groups) rise to the
/// header's top; the leaf rules inside a group stop at the group box.
const GROUP_RULES: [f64; 5] = [110.0, 259.6, 261.0, 409.8, 411.2];
const LEAF_RULES: [f64; 6] = [160.0, 210.0, 310.0, 360.0, 460.0, 510.0];
/// Right edge of each of the nine value columns (text right-aligned there).
const VALUE_RIGHT: [f64; 9] = [157.0, 207.0, 256.0, 307.0, 357.0, 406.0, 457.0, 507.0, 557.0];
/// Group boxes `(x0, x1)` and their heads.
const GROUPS: [(f64, f64, &str); 3] = [(110.0, 259.6, "Balance"), (261.0, 409.8, "Exports"), (411.2, 561.0, "Imports")];
const LEAVES: [&str; 3] = ["Total", "Goods (1)", "Services"];
/// Header box: top, the group heads' bottom rule, the header's bottom rule
/// (a double stroke: its two `y`s).
const HEAD_TOP: f64 = 666.0;
const GROUP_BOTTOM: f64 = 648.0;
const HEAD_BOTTOM: [f64; 2] = [617.7, 616.4];
/// The row-label head's three lines (the first above the group heads' rule,
/// the last on the leaf heads' line) and the leaf heads' baseline.
const STUB_HEAD: [(f64, &str); 3] = [(649.1, "Month of"), (638.6, "Moving"), (628.0, "Average")];
const LEAF_Y: f64 = 629.5;
/// The group heads' baseline and the header's (bold) text size.
const GROUP_Y: f64 = 653.6;
const HEAD_SIZE: f64 = 8.4;
/// The tiny square a producer fills where a rule crosses a double column rule:
/// narrower than any rule piece the engine keeps.
const JOIN_SQUARE: f64 = 0.8;
/// Left edge of the row labels.
const LABEL_X: f64 = 56.0;

/// Synthetic monthly values: nine per month, the first three negative balances.
fn values(seed: i64) -> [String; 9] {
    let base = [-63_000, -89_000, 26_000, 260_000, 170_000, 90_000, 323_000, 259_000, 64_000];
    let mut out: [String; 9] = Default::default();
    for (k, b) in base.iter().enumerate() {
        out[k] = group_thousands(b + seed * 137 + k as i64 * 11);
    }
    out
}

fn group_thousands(v: i64) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    if v < 0 { format!("-{s}") } else { s }
}

/// The boxed header: stub box, group boxes, leaf heads.
fn header(p: &mut Page) {
    p.line(LEFT, HEAD_TOP, RIGHT, HEAD_TOP);
    p.line(LEFT, HEAD_BOTTOM[1], LEFT, HEAD_TOP);
    p.line(RIGHT, HEAD_BOTTOM[1], RIGHT, HEAD_TOP);
    for (x0, x1, head) in GROUPS {
        // The group's bottom rule stops at its own box: the rules of the three
        // boxes leave a gap at every double rule.
        p.line(x0 + 0.4, GROUP_BOTTOM, x1 - 0.4, GROUP_BOTTOM);
        p.text(true, HEAD_SIZE, 0.5 * (x0 + x1) - 15.0, GROUP_Y, head);
    }
    for (y, line) in STUB_HEAD {
        p.text(true, HEAD_SIZE, LABEL_X + 10.0, y, line);
    }
    for (k, r) in VALUE_RIGHT.iter().enumerate() {
        p.text(true, HEAD_SIZE, r - 36.0, LEAF_Y, LEAVES[k % 3]);
    }
    // The header's bottom rule runs the whole box width, drawn as one piece
    // per group box with a join square over each stroke of a double rule.
    for y in HEAD_BOTTOM {
        for (k, (x0, x1, _)) in GROUPS.iter().enumerate() {
            let from = if k == 0 { LEFT } else { x0 + 0.4 };
            p.line(from, y, x1 - 0.4, y);
        }
        for x in GROUP_RULES.iter().skip(1) {
            p.bar(x - 0.5 * JOIN_SQUARE, y - 0.35, JOIN_SQUARE, 0.7, 0.0);
        }
    }
}

const MONTHS: [&str; 6] = ["January", "February", "March", "April", "May", "June"];

/// An exhibit page: title, boxed header, year sections of month rows (the
/// last two months of the last year still blank), closing rule.
fn exhibit_page(title: &str) -> Page {
    let mut p = Page::default();
    p.text(true, 10.0, 180.0, 700.0, title);
    p.text(false, SIZE, 150.0, 680.0, "In millions of dollars. Details may not equal totals due to rounding.");
    header(&mut p);
    let mut y = HEAD_BOTTOM[1] - 14.0;
    let mut seed = 0;
    for (yi, year) in ["2024", "2025"].iter().enumerate() {
        p.text(true, SIZE, LABEL_X, y, year);
        y -= PITCH + 3.0;
        for (mi, month) in MONTHS.iter().enumerate() {
            p.text(false, SIZE, LABEL_X, y, month);
            let blank = yi == 1 && mi >= 4;
            if !blank {
                for (r, v) in VALUE_RIGHT.iter().zip(values(seed)) {
                    p.right(SIZE, *r, y, &v);
                }
            }
            seed += 1;
            y -= PITCH;
        }
        y -= 6.0;
    }
    let bottom = y;
    for x in GROUP_RULES {
        p.line(x, bottom, x, HEAD_TOP);
    }
    for x in LEAF_RULES {
        p.line(x, bottom, x, GROUP_BOTTOM);
    }
    p.line(LEFT, bottom, RIGHT, bottom);
    p.text(false, SIZE, LABEL_X, bottom - 12.0, "(1) Data are presented on a synthetic basis.");
    p
}

fn the_table(md: &str) -> Vec<Vec<String>> {
    let tables = parse_gfm_tables(md);
    assert_eq!(tables.len(), 1, "one exhibit table expected:\n{md}");
    tables.into_iter().next().unwrap()
}

/// The row labels and all nine value columns stay in one table: no month
/// label and no value of the outer (last) column is left as a loose line.
#[test]
fn exhibit_table_keeps_its_label_column_and_last_value_column() {
    let md = convert(&exhibit_page("Exhibit 2. Synthetic Trade in Goods and Services"));
    let t = the_table(&md);
    let first = values(0);
    let row: Vec<String> = std::iter::once("January".to_string()).chain(first.iter().cloned()).collect();
    assert!(t.iter().any(|r| *r == row), "January row not whole: {row:?}\n{md}");
    let last = values(9);
    assert!(
        t.iter().any(|r| r.first().is_some_and(|c| c == "April") && r.last() == Some(&last[8])),
        "last value column cut off:\n{md}"
    );
    assert!(t.iter().all(|r| r.len() == 10), "label + nine value columns expected:\n{md}");
    for loose in [first[8].as_str(), "January", "February"] {
        assert!(!md.lines().any(|l| l.trim() == loose), "loose line {loose:?}:\n{md}");
    }
}

/// The two blank months of the last year are rows of the table (label only).
#[test]
fn exhibit_table_keeps_blank_month_rows() {
    let md = convert(&exhibit_page("Exhibit 2. Synthetic Trade in Goods and Services"));
    let t = the_table(&md);
    let june: Vec<&Vec<String>> = t.iter().filter(|r| r.first().is_some_and(|c| c == "June")).collect();
    assert_eq!(june.len(), 2, "both June rows expected:\n{md}");
    assert!(june.iter().any(|r| r[1..].iter().all(|c| c.is_empty())), "blank June row lost:\n{md}");
}

/// The boxed header reads as the engine's leveled header: the group heads in
/// the first column of their groups over the leaf heads, the row-label head's
/// three lines joined in the stub column of the leaf row.
#[test]
fn exhibit_table_header_is_leveled() {
    let md = convert(&exhibit_page("Exhibit 2. Synthetic Trade in Goods and Services"));
    let t = the_table(&md);
    let groups: Vec<&str> = vec!["", "Balance", "", "", "Exports", "", "", "Imports", "", ""];
    assert_eq!(t[0], groups, "group row:\n{md}");
    let leaves: Vec<String> = std::iter::once("Month of Moving Average".to_string())
        .chain((0..9).map(|k| LEAVES[k % 3].to_string()))
        .collect();
    assert_eq!(t[1], leaves, "leaf row:\n{md}");
    assert_eq!(t[2][0], "2024", "body follows the header:\n{md}");
    assert!(!md.lines().any(|l| l.trim().trim_matches('*') == "Balance"), "group head left loose:\n{md}");
}

/// A summary by area (FT-900 p59): every third column a rank column, which
/// ranks countries only, so all its cells are the not-applicable mark "(X)" —
/// the last column included.
fn summary_page() -> Page {
    let mut p = Page::default();
    p.text(true, 10.0, 180.0, 700.0, "Exhibit 4. Synthetic Trade by Area");
    header(&mut p);
    let mut y = HEAD_BOTTOM[1] - 14.0;
    for (seed, area) in ["Africa", "Europe", "Oceania", "South America"].iter().enumerate() {
        p.text(false, SIZE, LABEL_X, y, area);
        for (k, (r, v)) in VALUE_RIGHT.iter().zip(values(seed as i64)).enumerate() {
            p.right(SIZE, *r, y, if k % 3 == 2 { "(X)" } else { &v });
        }
        y -= PITCH;
    }
    let bottom = y;
    for x in GROUP_RULES {
        p.line(x, bottom, x, HEAD_TOP);
    }
    for x in LEAF_RULES {
        p.line(x, bottom, x, GROUP_BOTTOM);
    }
    p.line(LEFT, bottom, RIGHT, bottom);
    p
}

/// The last column of rank marks stays the table's last column: no "(X)" is
/// left as a loose line under the table.
#[test]
fn summary_table_keeps_its_last_column_of_marks() {
    let md = convert(&summary_page());
    let t = the_table(&md);
    assert!(t.iter().all(|r| r.len() == 10), "label + nine columns expected:\n{md}");
    let africa = t.iter().find(|r| r[0] == "Africa").unwrap_or_else(|| panic!("Africa row:\n{md}"));
    assert_eq!(africa[9], "(X)", "{md}");
    assert!(!md.lines().any(|l| l.trim() == "(X)"), "loose mark:\n{md}");
}
