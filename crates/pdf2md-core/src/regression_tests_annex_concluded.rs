//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Borderless annex flow table (UNCTAD WIR 2024 p177 geometry): a year header
//! row over twelve right-aligned value columns, wide values ("34 101") and
//! narrow ones ("97" + raised "b") in the same column, and a label wrapped
//! over two lines ("Saint Vincent and the" / "Grenadines") whose values sit
//! between them, the footnote letter of its first value hanging just right of
//! that column's edge on the label's first line. The table must keep exactly
//! one cell per year, with the year row as its header. All content is
//! synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

/// Body size of the values and labels.
const SIZE: f64 = 6.5;
/// Size and baseline rise of a raised footnote letter.
const MARK: f64 = 3.0;
const RISE: f64 = 2.1;
/// Row pitch of the body.
const PITCH: f64 = 10.0;
/// A wrapped label's second line sits this far below its first; its values
/// sit halfway between.
const WRAP_STEP: f64 = 6.0;
/// The header row sits this far above the first body row.
const HEADER_GAP: f64 = 14.0;
/// Stub indents: region, then economy.
const INDENTS: [f64; 2] = [51.4, 56.7];
/// Right edges of the twelve value columns: inflows and outflows, 2018-2023.
const EDGES: [f64; 12] = [158.5, 195.5, 232.5, 269.5, 306.5, 343.6, 386.3, 423.3, 460.4, 497.4, 534.4, 571.4];
/// The stranded footnote letter starts this far right of its column's edge.
const STRAY_MARK_DX: f64 = 0.3;
const YEARS: [&str; 6] = ["2018", "2019", "2020", "2021", "2022", "2023"];

/// Real Helvetica advance of `s` at `size`.
fn advance(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// A value right-aligned on `edge` and set, as in the source, after a space
/// glyph, its footnote letter hanging past the edge unless `stray`, where the
/// letter is set at `stray`'s height instead.
fn value(p: &mut Page, edge: f64, y: f64, cell: &str, stray: Option<f64>) {
    let (v, mark) = match cell.split_once('^') {
        Some((v, m)) => (v, Some(m)),
        None => (cell, None),
    };
    let v = &format!(" {v}");
    let x = edge - advance(v, SIZE);
    match (mark, stray) {
        (Some(m), Some(ys)) => {
            p.text(false, SIZE, x, y, v);
            p.runs(edge + STRAY_MARK_DX, ys + RISE, &[(MARK, 0.0, m)]);
        }
        (Some(m), None) => p.runs(x, y, &[(SIZE, 0.0, v), (MARK, RISE, m)]),
        (None, _) => p.text(false, SIZE, x, y, v),
    }
}

/// `(indent level, label lines, twelve cells)`.
type Row = (usize, &'static [&'static str], [&'static str; 12]);

const ROWS: [Row; 9] = [
    (1, &["Mexico"], ["34 101", "34 617", "28 211", "31 829", "36 312", "36 058", "8 489", "10 755", "1 720", "-2 125", "14 532", "6 429"]),
    (1, &["Nicaragua"], ["838", "503", "747", "1 220", "1 294", "1 230", "75", "59", "40", "15", "19", "31"]),
    (0, &["Caribbean"], ["2 715", "3 945", "3 906", "2 634", "3 544", "3 748", "287", "368", "6", "977", "1 397", "1 363"]),
    (1, &["Dominica"], ["97^b", "76^b", "5^b", "28^b", "12^b", "14^b", "0.1^b", "0.1^b", "-0.4^b", "2^b", "-1^b", "-1^b"]),
    (1, &["Dominican Republic"], ["2 535", "3 021", "2 560", "3 197", "4 099", "4 390", "209", "-192", "-99", "153", "-49", "360"]),
    (1, &["Haiti"], ["105", "75", "25", "51", "39", "32^c", "..", "..", "..", "..", "..", ".."]),
    (1, &["Saint Lucia"], ["58^b", "94^b", "97^b", "141^b", "78^b", "186^b", "-19^b", "64^b", "-35^b", "-34^b", "-29^b", "3^b"]),
    (1, &["Saint Vincent and the", "Grenadines"], ["28^b", "58", "57", "169", "68", "79", "15", "10", "3", "-1", "-3", "-3"]),
    (1, &["Trinidad and Tobago"], ["-700", "184", "1 056", "-935", "-913", "-1 105^c", "65", "114", "98", "768", "1 385", "1 008^c"]),
];

fn concluded_page() -> Page {
    let mut p = Page::default();
    p.text(true, 11.0, 56.7, 800.0, "Annex table 1 FDI flows, by region and economy, 2018-2023");
    let mut y = 740.0;
    p.text(true, SIZE, 40.0, y + HEADER_GAP, "Region/economy");
    for (edge, year) in EDGES.iter().zip(YEARS.iter().chain(YEARS.iter())) {
        p.text(true, SIZE, edge - 20.0, y + HEADER_GAP, year);
    }
    for (level, label, cells) in ROWS {
        let values_y = if label.len() > 1 { y - WRAP_STEP / 2.0 } else { y };
        for (i, line) in label.iter().enumerate() {
            p.text(false, SIZE, INDENTS[level], y - WRAP_STEP * i as f64, line);
        }
        for (c, (edge, cell)) in EDGES.iter().zip(cells).enumerate() {
            let stray = (label.len() > 1 && c == 0).then_some(y);
            value(&mut p, *edge, values_y, cell, stray);
        }
        y -= PITCH + WRAP_STEP * (label.len() - 1) as f64;
    }
    p
}

/// One table of thirteen columns (stub + twelve years) under the year row:
/// no empty column after the first value, every value under its year, and the
/// wrapped label one record whose first value keeps its letter.
#[test]
fn annex_concluded_values_sit_under_their_years() {
    let md = convert(&concluded_page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table expected:\n{md}");
    let t = &tables[0];
    assert!(t.iter().all(|r| r.len() == 13), "a row without exactly 13 cells:\n{md}");
    assert_eq!(t[0][1..7], YEARS.map(String::from), "year header:\n{md}");
    for (_, label, cells) in ROWS {
        let row = t.iter().find(|r| r[0].starts_with(label[0])).unwrap_or_else(|| panic!("{} missing:\n{md}", label[0]));
        assert_eq!(row[1..], cells.map(String::from), "{}:\n{md}", label[0]);
    }
}
