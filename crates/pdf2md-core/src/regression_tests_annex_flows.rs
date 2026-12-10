//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Borderless annex flow tables (UNCTAD WIR 2024 p176 geometry): an indented
//! stub, two groups of six year columns 37pt apart, right-aligned values whose
//! widest ones ("141 118", "159 670") start left of the halfway point between
//! two columns' right edges, and a wrapped label whose footnote letter stays
//! on its first line, just right of the last inflow column's edge, while the
//! values sit on its second. Each value must keep its own cell. All content
//! is synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

/// Body size of the values and labels.
const SIZE: f64 = 6.5;
/// Size and baseline rise of a raised footnote letter.
const MARK: f64 = 3.0;
const RISE: f64 = 2.1;
/// Row pitch of the body.
const PITCH: f64 = 10.3;
/// Stub indents: region, then economy.
const INDENTS: [f64; 2] = [62.5, 68.4];
/// Right edges of the twelve value columns: inflows and outflows, 2018-2023.
const EDGES: [f64; 12] = [158.5, 195.5, 232.5, 269.5, 306.5, 343.6, 386.3, 423.3, 460.4, 497.4, 534.4, 571.4];
/// The footnote letter left on the wrapped label's first line starts this far
/// right of the last inflow column's edge.
const STRAY_MARK_DX: f64 = 0.3;

/// Real Helvetica advance of `s` at `size`.
fn advance(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// A value right-aligned on `edge`; a footnote letter hangs past the edge.
fn value(p: &mut Page, edge: f64, y: f64, cell: &str) {
    if cell.is_empty() {
        return;
    }
    let (v, mark) = match cell.split_once('^') {
        Some((v, m)) => (v, Some(m)),
        None => (cell, None),
    };
    let x = edge - advance(v, SIZE);
    match mark {
        Some(m) => p.runs(x, y, &[(SIZE, 0.0, v), (MARK, RISE, m)]),
        None => p.text(false, SIZE, x, y, v),
    }
}

/// `(indent level, label, twelve cells)`; an empty cell is left blank.
type Row = (usize, &'static str, [&'static str; 12]);

const ROWS: [Row; 12] = [
    (1, "Cambodia", ["3 213", "3 663", "3 625", "3 483", "3 579", "3 959", "124", "102", "127", "92", "151", "151"]),
    (1, "Indonesia", ["20 563", "23 883", "18 591", "21 131", "25 390", "21 628", "8 053", "3 352", "4 448", "3 845", "7 323", "7 070"]),
    (1, "Lao People's", ["", "", "", "", "", "", "..", "..", "..", "..", "0.01", ".."]),
    (1, "Democratic Republic", ["1 358", "756", "968", "1 072", "636", "1 668", "", "", "", "", "", ""]),
    (1, "Malaysia", ["7 618", "7 813", "3 160", "12 173", "16 940", "8 653", "5 114", "6 231", "2 419", "4 676", "13 322", "7 643"]),
    (1, "Myanmar", ["2 892", "2 509", "1 907", "2 067", "1 239", "1 520", "..", "..", "..", "..", "..", ".."]),
    (1, "Singapore", ["73 115", "97 533", "74 857", "126 674", "141 118", "159 670", "23 926", "67 776", "39 793", "61 368", "52 230", "62 997"]),
    (1, "Thailand", ["11 705", "3 765", "-6 284", "14 417", "11 082", "4 548", "15 085", "8 410", "17 260", "18 398", "7 365", "10 369"]),
    (1, "Viet Nam", ["15 500", "16 120", "15 800", "15 660", "17 900", "18 500", "598", "465", "380", "358", "2 674", "-950"]),
    (0, "South Asia", ["52 262", "59 090", "71 050", "52 683", "57 519", "35 974", "11 630", "13 275", "11 206", "17 716", "15 942", "13 524"]),
    (1, "Bangladesh", ["3 613", "2 874", "2 564", "2 896", "3 480", "3 004", "23", "28", "12", "92", "53", "30"]),
    (1, "India", ["42 156", "50 558", "64 072", "44 763", "49 380", "28 163", "11 447", "13 144", "11 109", "17 253", "14 618", "13 341"]),
];

fn flows_page() -> Page {
    let mut p = Page::default();
    p.text(true, 11.0, 56.7, 800.0, "Annex table 1 FDI flows, by region and economy, 2018-2023");
    let mut y = 740.0;
    for (level, label, cells) in ROWS {
        p.text(false, SIZE, INDENTS[level], y, label);
        if label == "Lao People's" {
            p.runs(EDGES[5] + STRAY_MARK_DX, y, &[(MARK, RISE, "c")]);
        }
        for (edge, cell) in EDGES.iter().zip(cells) {
            value(&mut p, *edge, y, cell);
        }
        y -= PITCH;
    }
    p
}

/// Wide 2022 and 2023 values stay in their own cells: no cell holds two of a
/// row's values ("141 118 159 670" reads as one large number).
#[test]
fn annex_flow_values_keep_their_own_cells() {
    let md = convert(&flows_page());
    let tables = parse_gfm_tables(&md);
    assert!(!tables.is_empty(), "no table:\n{md}");
    let cells: Vec<&String> = tables.iter().flatten().flatten().collect();
    for (_, label, row) in ROWS {
        let (a, b) = (row[4], row[5]);
        if a.is_empty() {
            continue;
        }
        let glued = format!("{a} {b}");
        assert!(!cells.iter().any(|c| c.contains(&glued)), "{label}: {glued} glued into one cell:\n{md}");
        assert!(cells.iter().any(|c| c.as_str() == a) && cells.iter().any(|c| c.as_str() == b), "{label}: {a} / {b} not cells of their own:\n{md}");
    }
}
