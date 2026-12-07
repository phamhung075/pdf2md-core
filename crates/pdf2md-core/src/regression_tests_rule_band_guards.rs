//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Guards for the row-ruled table model: content that shares the table's
//! rules but is not a row of it. A section heading drawn between two
//! full-width rules above the table stays a heading, and a group label centred
//! over two columns in the header band stays its own header row instead of
//! being glued onto one column label. All content is synthetic.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

/// Body font size and the heading's.
const SIZE: f64 = 8.0;
const HEADING_SIZE: f64 = 11.0;
const HEADING: &str = "Section 3 Overview of holdings";
/// Left edge of each of the four columns (labels and values left-aligned).
const X: [f64; 4] = [97.0, 260.0, 350.0, 440.0];
/// Row rules run between these x positions.
const RULE_X: (f64, f64) = (90.5, 520.5);
/// Body row pitch and the gap from a baseline down to the rule under it.
const PITCH: f64 = 14.0;
const RULE_BELOW: f64 = 4.0;

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn rule(y: f64) -> String {
    format!("0 g 0.5 w {:.2} {y:.2} m {:.2} {y:.2} l S\n", RULE_X.0, RULE_X.1)
}

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

const ROWS: [[&str; 4]; 4] = [
    ["Alpha", "1,234", "5.6", "7.8"],
    ["Beta", "2,345", "6.7", "8.9"],
    ["Gamma", "3,456", "7.8", "9.0"],
    ["Delta", "4,567", "8.9", "1.2"],
];

/// Body rows from baseline `y` down, a rule under each.
fn body(out: &mut String, mut y: f64) {
    for r in ROWS.iter() {
        for (c, v) in r.iter().enumerate() {
            out.push_str(&text("F1", SIZE, X[c], y, v));
        }
        out.push_str(&rule(y - RULE_BELOW));
        y -= PITCH;
    }
}

/// A heading between two full-width rules, then a row-ruled table whose
/// rules share the heading rules' extent.
fn section_page() -> String {
    let mut c = String::new();
    c.push_str(&rule(735.0));
    c.push_str(&text("F2", HEADING_SIZE, X[0], 724.0, HEADING));
    c.push_str(&rule(718.0));
    c.push_str(&rule(710.0));
    for (i, h) in ["Item", "Amount", "Rate", "Share"].iter().enumerate() {
        c.push_str(&text("F2", SIZE, X[i], 700.0, h));
    }
    c.push_str(&rule(700.0 - RULE_BELOW));
    body(&mut c, 700.0 - PITCH);
    c
}

fn assert_heading_kept(md: &str) {
    assert!(md.lines().any(|l| l.starts_with('#') && l.contains("Section 3 Overview of holdings")), "heading lost:\n{md}");
    let tables = parse_gfm_tables(md);
    assert!(tables.iter().flatten().flatten().all(|c| !c.contains("Section 3")), "heading pulled into a table:\n{md}");
    assert_eq!(tables.first().map(|t| t[0].clone()), Some(strs(&["Item", "Amount", "Rate", "Share"])), "header row:\n{md}");
}

#[test]
fn heading_between_rules_above_a_ruled_table_stays_a_heading() {
    assert_heading_kept(&convert(section_page()));
}

/// The same heading above a table whose wrapped header band the generic
/// passes fragment, so the rule-band model rebuilds the region: the heading
/// band, and the title band under it, are not the table's header.
#[test]
fn heading_between_rules_stays_out_of_a_rebuilt_ruled_table() {
    use super::regression_tests_rule_bands::{asset_rows, ruled_table_page};
    let header = vec![vec!["Item"], vec!["Holdings", "(billions of units)"], vec!["Change,", "(percent)"], vec!["Average,", "(percent)"]];
    let mut c = String::new();
    c.push_str(&rule(735.0));
    c.push_str(&text("F2", HEADING_SIZE, X[0], 724.0, HEADING));
    c.push_str(&rule(718.0));
    c.push_str(&ruled_table_page("Table 9.5. Sample pools", &header, &asset_rows()));
    let md = convert(c);
    assert!(md.lines().any(|l| l.starts_with('#') && l.contains(HEADING)), "heading lost:\n{md}");
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert!(tables[0].iter().flatten().all(|c| !c.contains(HEADING) && !c.contains("Table 9.5")), "heading or title in the table:\n{md}");
    assert_eq!(tables[0][0], strs(&["Item", "Holdings (billions of units)", "Change, (percent)", "Average, (percent)"]), "header row:\n{md}");
}

/// One header band: a group label on its own line above the column labels,
/// then the ruled body. `group_x` is the label's left edge.
fn group_page(group: &str, group_x: f64) -> String {
    let mut c = String::new();
    c.push_str(&rule(712.0));
    c.push_str(&text("F1", SIZE, group_x, 704.0, group));
    for (i, h) in ["Item", "Amount", "2023", "2024"].iter().enumerate() {
        c.push_str(&text("F1", SIZE, X[i], 694.0, h));
    }
    c.push_str(&rule(690.0));
    body(&mut c, 680.0);
    c
}

fn assert_group_not_glued(md: &str, group: &str) {
    for t in parse_gfm_tables(md) {
        for cell in t.iter().flatten() {
            assert!(!(cell.contains(group) && cell.contains("2023")), "group label glued onto a column label:\n{md}");
        }
    }
}

/// The reviewer's geometry: the label starts left of the third column and
/// never reaches the fourth. The region is one table already; it is left alone.
#[test]
fn group_label_in_an_unfragmented_header_band_is_not_glued() {
    let group = "Growth (percent)";
    assert_group_not_glued(&convert(group_page(group, 330.0)), group);
}

/// Column frame edges, header band rules and the group label's baseline of
/// the wrapped-header builder in `regression_tests_rule_bands`.
const FRAME_EDGES: (f64, f64) = (337.4, 521.0);
const GROUP_Y: f64 = 675.0;

/// A label centred over the last two columns and overlapping both, in a
/// wrapped, vertically centred header band the generic passes fragment: the
/// rule-band model rebuilds the region, and the label is its own header row
/// (in the first column it spans) above the joined per-column labels.
#[test]
fn group_label_spanning_two_columns_is_its_own_header_row() {
    use super::regression_tests_rule_bands::{asset_rows, ruled_table_page};
    let group = "Annual change over the sample period (percent)";
    let header = vec![vec!["Item"], vec!["Holdings", "(billions of units)"], vec!["2023:Q2", "(index)"], vec!["2024:Q2", "(index)"]];
    let mut c = ruled_table_page("Table 9.4. Sample pools", &header, &asset_rows());
    let centre = 0.5 * (FRAME_EDGES.0 + FRAME_EDGES.1);
    c.push_str(&text("F1", SIZE, centre - 0.5 * width(group, SIZE), GROUP_Y, group));
    let md = convert(c);
    assert_group_not_glued(&md, group);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    let t = &tables[0];
    assert_eq!(t[0], strs(&["", "", group, ""]), "group row:\n{md}");
    assert_eq!(t[1], strs(&["Item", "Holdings (billions of units)", "2023:Q2 (index)", "2024:Q2 (index)"]), "column-label row:\n{md}");
    assert_eq!(t[2][0], "Alpha holdings", "first body row:\n{md}");
}
