// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A page whose whole content is drawn sideways on its sheet (a quarter turn,
//! no `/Rotate`) reads exactly like the same page drawn upright: its drawn
//! geometry turns with its text. A sheet-horizontal rule is a column rule of
//! the sideways content, a cell box stays a cell box, and painted ink stays
//! under the chart labels it carries. All content is synthetic.

use super::sideways_fixture::*;

/// The upright page the content is drawn for.
const PAGE_W: f64 = 612.0;
const PAGE_H: f64 = 792.0;
const LEDGER_SIZE: f64 = 9.0;
const LEDGER_PITCH: f64 = 12.0;
const LEDGER_HEADER_Y: f64 = 700.0;
const LEDGER_RULE_TOP: f64 = 712.0;
/// Drawn column rules of the ledger: they put a debit value set right of its
/// header under that header, where the label/value gutters alone would not.
const LEDGER_RULES: [f64; 4] = [100.0, 155.0, 240.0, 460.0];
const LEDGER_HEADER: [(&str, f64); 5] =
    [("DATE", 60.0), ("VALEUR", 110.0), ("DESCRIPTION", 170.0), ("DEBIT", 250.0), ("CREDIT", 480.0)];
/// Rows: date, value date, description, amount and its start.
const LEDGER_ROWS: [(&str, &str, &str, &str, f64); 4] = [
    ("02.01", "03.01", "CARD PAYMENT", "12,00", 430.0),
    ("04.01", "05.01", "REFUND", "20,00", 490.0),
    ("06.01", "07.01", "CARD PAYMENT", "31,50", 425.0),
    ("08.01", "09.01", "TRANSFER IN", "900,00", 485.0),
];

fn upright(content: &str) -> String {
    convert_sheets(&[Sheet { content: content.to_string(), width: PAGE_W, height: PAGE_H }])
}

fn sideways(content: &str) -> String {
    convert_sheets(&[turned_sideways(content, PAGE_W, PAGE_H)])
}

fn ledger_text(x: f64, y: f64, s: &str) -> String {
    format!("BT /F1 {LEDGER_SIZE} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({s}) Tj ET\n")
}

/// A statement ledger whose columns are cut by drawn vertical rules.
fn ledger_page(with_rules: bool) -> String {
    let mut c = ledger_text(60.0, 740.0, "Account statement for the synthetic period");
    for (s, x) in LEDGER_HEADER {
        c.push_str(&ledger_text(x, LEDGER_HEADER_Y, s));
    }
    let mut y = LEDGER_HEADER_Y;
    for (date, value_date, what, amount, x) in LEDGER_ROWS {
        y -= LEDGER_PITCH;
        c.push_str(&ledger_text(60.0, y, date));
        c.push_str(&ledger_text(110.0, y, value_date));
        c.push_str(&ledger_text(170.0, y, what));
        c.push_str(&ledger_text(x, y, amount));
    }
    if with_rules {
        let bottom = y - LEDGER_PITCH / 2.0;
        for x in LEDGER_RULES {
            c.push_str(&format!("0.5 w {x:.2} {bottom:.2} m {x:.2} {LEDGER_RULE_TOP:.2} l S\n"));
        }
    }
    c
}

/// The ledger's vertical rules are horizontal on the sheet; turned with the
/// text they cut its columns again, so each amount stays under its header.
#[test]
fn a_sideways_ledger_keeps_its_drawn_column_rules() {
    let rows = ["| 02.01 | 03.01 | CARD PAYMENT | 12,00 | |", "| 04.01 | 05.01 | REFUND | | 20,00 |"];
    // Control: upright, the rules are what files the debits under DEBIT.
    let ruled = upright(&ledger_page(true));
    let unruled = upright(&ledger_page(false));
    assert!(rows.iter().all(|r| ruled.contains(r)), "upright ruled ledger:\n{ruled}");
    assert!(!unruled.contains(rows[0]), "the rules are not load-bearing:\n{unruled}");
    let md = sideways(&ledger_page(true));
    assert!(rows.iter().all(|r| md.contains(r)), "sideways ledger lost its column rules:\n{md}");
    assert_eq!(md, ruled, "sideways ledger differs from upright");
}

/// The shaded header cells of a drawn header grid are closed cell boxes; on a
/// sideways page they turn with the text and still give the table its
/// two-level header.
#[test]
fn a_sideways_header_grid_keeps_its_drawn_cells() {
    let content = super::regression_tests_header_grid::page();
    let md = sideways(&content);
    for row in ["| | | | | Percent change | |", "| Service | 2024 | 2023 | 2022 | 2023-24 | 2022-23 |"] {
        assert!(md.contains(row), "header row {row:?} lost:\n{md}");
    }
    assert_eq!(md, upright(&content), "sideways header grid differs from upright");
}

/// A vector chart's painted ink turns with its labels: the chart beside the
/// prose is still read as one chart block, and the prose stays prose.
#[test]
fn a_sideways_chart_keeps_its_ink_under_its_labels() {
    let content = super::regression_tests_charts::chart_beside_prose().content();
    let md = sideways(&content);
    let headings = super::regression_tests_charts::heading_lines(&md);
    assert_eq!(headings, vec!["# Annual Revenue Review"], "chart labels split the prose into headings:\n{md}");
    assert_eq!(md, upright(&content), "sideways chart page differs from upright");
}
