//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic *drawn header grid* table in the style of annual-report activity
//! tables: a filled title bar, a header made of shaded cells (one cell per
//! column, a group cell spanning two sub-columns, the ungrouped labels
//! vertically centred over both header rows), the white gaps between header
//! cells drawn as zero-length strokes with a header-tall line width, a thin
//! rule under every body row, and wide right-aligned values set close to their
//! neighbours. All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 7.5;
/// Column edges of the frame: label, three year columns, two change columns.
const EDGES: [f64; 7] = [89.8, 251.4, 305.3, 359.2, 413.1, 467.0, 520.8];
/// The header band: bottom, the split between the group label and its
/// sub-columns, top.
const HEADER_BOTTOM: f64 = 639.4;
const GROUP_SPLIT: f64 = 653.4;
const HEADER_TOP: f64 = 670.3;
const TITLE_TOP: f64 = 701.7;
/// Baselines of the three header text lines (group label, centred labels,
/// sub-column labels).
const GROUP_Y: f64 = 657.3;
const CENTRED_Y: f64 = 650.3;
const SUB_Y: f64 = 643.3;
/// First body baseline, row pitch, and baseline-to-rule gap.
const FIRST_ROW_Y: f64 = 629.3;
const ROW_PITCH: f64 = 13.97;
const RULE_BELOW_BASELINE: f64 = 3.9;
/// Gap between a value's right edge and its column's right edge.
const VALUE_PAD: f64 = 12.0;
const LABEL_X: f64 = 97.2;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn centred(out: &mut String, x0: f64, x1: f64, y: f64, s: &str) {
    out.push_str(&text("F1", SIZE, 0.5 * (x0 + x1) - 0.5 * width(s, SIZE), y, s));
}

/// A shaded header cell, filled as a closed path the way the producer draws it.
fn shaded(out: &mut String, x0: f64, y0: f64, x1: f64, y1: f64) {
    out.push_str(&format!("0.9 g {x0:.2} {y0:.2} m {x1:.2} {y0:.2} l {x1:.2} {y1:.2} l {x0:.2} {y1:.2} l h f\n"));
}

/// A vertical separator drawn the producer's way: a 0.5 pt horizontal stroke
/// whose line width is the separator's height.
fn separator(out: &mut String, x: f64, y0: f64, y1: f64) {
    out.push_str(&format!(
        "0 0.33 0.55 RG {:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n",
        y1 - y0,
        x - 0.25,
        0.5 * (y0 + y1),
        x + 0.25,
        0.5 * (y0 + y1)
    ));
}

fn rule(out: &mut String, x0: f64, x1: f64, y: f64) {
    out.push_str(&format!("0 0.33 0.55 RG 0.5 w {x0:.2} {y:.2} m {x1:.2} {y:.2} l S\n"));
}

const ROWS: [(&str, [&str; 5]); 5] = [
    ("Sample cheque", ["2,977,825", "3,146,474", "3,373,580", "-5.4", "-6.7"]),
    ("Sample batch", ["20,109,461", "18,858,315", "18,517,858", "6.6", "1.8"]),
    ("Sample wire transfer", ["209,917", "193,317", "196,052", "8.6", "-1.4"]),
    ("Sample settlement", ["586", "582", "586", "0.7", "-0.8"]),
    ("Sample securities", ["28,876", "25,373", "3,410", "13.8", "644.2"]),
];

pub(crate) fn page() -> String {
    let mut out = String::new();
    out.push_str(&format!("0 0.33 0.55 rg {:.2} {:.2} {:.2} {:.2} re f\n", EDGES[0], HEADER_TOP, EDGES[6] - EDGES[0], TITLE_TOP - HEADER_TOP));
    out.push_str(&format!("1 g BT /F2 9 Tf 1 0 0 1 96 687.5 Tm ({}) Tj ET\n", pdf_string("Table 7.1. Activity in sample services, 2022-24")));
    for c in 0..4 {
        shaded(&mut out, EDGES[c], HEADER_BOTTOM, EDGES[c + 1], HEADER_TOP);
    }
    shaded(&mut out, EDGES[4], GROUP_SPLIT, EDGES[6], HEADER_TOP);
    shaded(&mut out, EDGES[4], HEADER_BOTTOM, EDGES[5], GROUP_SPLIT);
    shaded(&mut out, EDGES[5], HEADER_BOTTOM, EDGES[6], GROUP_SPLIT);
    for &x in &EDGES[1..5] {
        separator(&mut out, x, HEADER_BOTTOM, HEADER_TOP);
    }
    separator(&mut out, EDGES[5], HEADER_BOTTOM, GROUP_SPLIT);
    rule(&mut out, EDGES[4], EDGES[6], GROUP_SPLIT);
    out.push_str("0 g\n");
    centred(&mut out, EDGES[4], EDGES[6], GROUP_Y, "Percent change");
    for (c, label) in ["Service", "2024", "2023", "2022"].iter().enumerate() {
        centred(&mut out, EDGES[c], EDGES[c + 1], CENTRED_Y, label);
    }
    centred(&mut out, EDGES[4], EDGES[5], SUB_Y, "2023-24");
    centred(&mut out, EDGES[5], EDGES[6], SUB_Y, "2022-23");
    rule(&mut out, EDGES[0], EDGES[6], HEADER_BOTTOM);
    let mut y = FIRST_ROW_Y;
    for (label, values) in ROWS {
        out.push_str("0 g\n");
        out.push_str(&text("F1", SIZE, LABEL_X, y, label));
        for (c, v) in values.iter().enumerate() {
            out.push_str(&text("F1", SIZE, EDGES[c + 2] - VALUE_PAD - width(v, SIZE), y, v));
        }
        rule(&mut out, EDGES[0], EDGES[6], y - RULE_BELOW_BASELINE);
        y -= ROW_PITCH;
    }
    out.push_str("0 g\n");
    out.push_str(&text("F1", SIZE, LABEL_X, y - 4.0, "Note: Synthetic placeholder volumes drawn for a layout test of the table engine."));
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

#[test]
fn drawn_header_grid_table_keeps_its_two_level_header_and_six_columns() {
    let md = convert(page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    let t = &tables[0];
    assert_eq!(t[0], strs(&["", "", "", "", "Percent change", ""]), "group header row:\n{md}");
    assert_eq!(t[1], strs(&["Service", "2024", "2023", "2022", "2023-24", "2022-23"]), "column header row:\n{md}");
    let body: Vec<Vec<String>> = ROWS
        .iter()
        .map(|(label, v)| {
            let mut row = vec![label.to_string()];
            row.extend(v.iter().map(|s| s.to_string()));
            row
        })
        .collect();
    assert_eq!(t[2..].to_vec(), body, "body rows:\n{md}");
    for loose in ["Percent change", "Service", "2023-24"] {
        assert!(
            !md.lines().any(|l| !l.starts_with('|') && l.trim() == loose),
            "header label {loose:?} printed outside the table:\n{md}"
        );
    }
}
