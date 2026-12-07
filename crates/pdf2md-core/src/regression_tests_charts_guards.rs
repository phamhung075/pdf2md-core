//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Over-detection guards for chart recognition: shapes that carry an evenly
//! stepped number run (years, income brackets) or a bold line above a plot,
//! yet must keep their meaning — a ruled table stays a table, a section
//! heading stays a heading, stacked charts keep top-down order. All content is
//! synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

/// Body size of the small statistical table.
const SMALL: f64 = 7.0;
/// Row pitch of the 10pt ruled tables.
const ROW_PITCH: f64 = 16.0;
/// Row pitch of the 7pt ruled table.
const SMALL_ROW_PITCH: f64 = 10.0;

/// A ruled table whose first column is consecutive years and whose value
/// columns are right-aligned numbers of very different widths.
#[test]
fn year_table_with_ragged_right_aligned_columns_stays_a_table() {
    let mut p = Page::default();
    p.text(true, 14.0, 40.0, 740.0, "Returns Filed by Year");
    let cols = [40.0, 200.0, 300.0];
    let mut y = 700.0;
    for (c, h) in cols.iter().zip(["Fiscal year", "Amount", "Change"]) {
        p.text(true, BODY, *c, y, h);
    }
    p.line(40.0, y - 4.0, 400.0, y - 4.0);
    let amts = ["9.5", "12.3", "105.2", "1,204.7", "88.1", "7.0", "15,002.3", "301.4", "44.0", "2,001.9"];
    let chg = ["-1.2", "29.5", "755.3", "1,045.1", "-92.7", "-92.1", "214,218.6", "-98.0", "-85.4", "4,449.8"];
    for (i, year) in (2016..2026).enumerate() {
        y -= ROW_PITCH;
        p.text(false, BODY, cols[0], y, &format!("{year}"));
        p.right(BODY, cols[1] + 60.0, y, amts[i]);
        p.right(BODY, cols[2] + 60.0, y, chg[i]);
        p.line(40.0, y - 4.0, 400.0, y - 4.0);
    }
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "ragged year table lost:\n{md}");
    assert!(tables[0].iter().any(|r| r.join("|") == "2022|15,002.3|214,218.6"), "row link lost: {tables:?}");
}

/// Two columns: years and one right-aligned amount of varying width. The
/// year column must not be read as a chart axis that swallows the amounts.
#[test]
fn two_column_year_table_is_not_a_chart() {
    let mut p = Page::default();
    p.text(true, 14.0, 40.0, 740.0, "Collections");
    let mut y = 700.0;
    p.text(true, BODY, 40.0, y, "Year");
    p.text(true, BODY, 200.0, y, "Amount");
    p.line(40.0, y - 4.0, 300.0, y - 4.0);
    let amts = ["950", "1,230", "10,520", "120,470", "88", "7,000", "15,002", "301", "44,000", "2,001"];
    for (i, year) in (2016..2026).enumerate() {
        y -= ROW_PITCH;
        p.text(false, BODY, 40.0, y, &format!("{year}"));
        p.right(BODY, 260.0, y, amts[i]);
        p.line(40.0, y - 4.0, 300.0, y - 4.0);
    }
    let md = convert(&p);
    assert!(!md.contains("2016 2017"), "year column dumped as an axis line:\n{md}");
    assert!(!md.contains("120,470 88"), "amount column dumped as one line:\n{md}");
    for (year, amt) in [(2018, "10,520"), (2022, "15,002"), (2025, "2,001")] {
        let row = md.lines().any(|l| l.contains(&year.to_string()) && l.contains(amt));
        assert!(row, "row {year} lost its amount {amt}:\n{md}");
    }
}

/// A 7pt ruled statistical table with two evenly stepped bracket columns
/// ("at least" / "less than") beside right-aligned counts.
#[test]
fn small_font_bracket_table_stays_a_table() {
    let mut p = Page::default();
    p.text(true, 14.0, 40.0, 740.0, "Returns by Income Bracket");
    let mut y = 700.0;
    for (x, h) in [(40.0, "Income at least"), (120.0, "But less than"), (200.0, "Returns"), (260.0, "Tax")] {
        p.text(true, SMALL, x, y, h);
    }
    p.line(40.0, y - 3.0, 320.0, y - 3.0);
    let ret = ["1,204", "988", "15,201", "7", "602", "44,019", "3,300", "12"];
    let tax = ["5", "88", "1,302", "15,991", "0", "77", "120,555", "9"];
    for i in 0..ret.len() {
        y -= SMALL_ROW_PITCH;
        p.right(SMALL, 90.0, y, &format!("{},000", (i + 1) * 5));
        p.right(SMALL, 170.0, y, &format!("{},000", (i + 2) * 5));
        p.right(SMALL, 240.0, y, ret[i]);
        p.right(SMALL, 300.0, y, tax[i]);
        p.line(40.0, y - 3.0, 320.0, y - 3.0);
    }
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "bracket table lost:\n{md}");
    assert!(tables[0].iter().any(|r| r.join("|") == "35,000|40,000|3,300|120,555"), "row link lost: {tables:?}");
}

/// An unframed gridlined column chart with `tick`-size labels whose top
/// gridline sits at `top`; returns the plot's bottom.
fn gridlined_chart(p: &mut Page, top: f64, tick: f64) -> f64 {
    let plot = Plot { left: 80.0, right: 500.0, bottom: top - 150.0, top };
    for i in 0..=TICK_COUNT {
        let yy = plot.bottom + (plot.top - plot.bottom) * i as f64 / TICK_COUNT as f64;
        p.line(plot.left, yy, plot.right, yy);
        p.right(tick, plot.left - TICK_GAP, yy - 2.5, &format!("{}", i * 20));
    }
    for k in 0..6 {
        let cx = plot.left + (k as f64 + 0.5) * 70.0;
        p.bar(cx - 15.0, plot.bottom, 30.0, 20.0 + 15.0 * k as f64, 0.5);
        p.centred(tick, cx, plot.bottom - tick - TICK_GAP, &format!("{}", 2019 + k));
    }
    plot.bottom
}

/// A bold 12pt section heading directly above a chart with 8pt ticks is the
/// page's heading, not the chart's title.
#[test]
fn section_heading_above_a_chart_keeps_its_level() {
    let mut p = Page::default();
    p.text(true, 20.0, 40.0, 740.0, "Annual Review");
    let y = p.para(40.0, 700.0, 520.0, PARAS[0]);
    p.text(true, 12.0, 40.0, y, "Collections by Channel");
    let bottom = gridlined_chart(&mut p, y - 14.0, 8.0);
    p.para(40.0, bottom - 30.0, 520.0, PARAS[1]);
    let md = convert(&p);
    let heading = md.lines().any(|l| l.starts_with('#') && l.contains("Collections by Channel"));
    assert!(heading, "section heading lost its level:\n{md}");
    assert!(parse_gfm_tables(&md).is_empty(), "chart became a table:\n{md}");
}

/// Two charts stacked vertically, the lower one 1pt further left: the upper
/// chart reads first.
#[test]
fn stacked_charts_read_top_down() {
    let mut p = Page::default();
    p.text(true, 20.0, 40.0, 740.0, "Two Figures");
    column_chart(&mut p, 101.0, 700.0, 400.0, 230.0, &[0.42, 0.55, 0.61, 0.58, 0.73, 0.86]);
    stacked_chart(&mut p, 100.0, 440.0, 400.0, 230.0, &STACKS);
    let md = convert(&p);
    let upper = md.find("Figure 2").expect("upper chart title");
    let lower = md.find("Figure 3").expect("lower chart title");
    assert!(upper < lower, "upper chart must come first:\n{md}");
}
