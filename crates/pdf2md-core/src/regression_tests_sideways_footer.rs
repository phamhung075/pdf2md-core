// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A report whose appendix tables are set sideways on portrait sheets (rotated
//! text matrix, no `/Rotate`) runs the same horizontal footer along the bottom
//! of every sheet. The footer is running furniture on the sideways sheets just
//! as on the portrait ones. All content is synthetic.

use super::regression_tests_common::pdf_string;
use super::sideways_fixture::*;

/// Portrait sheet.
const SHEET_W: f64 = 612.0;
const SHEET_H: f64 = 792.0;
const BODY: f64 = 10.0;
const LEADING: f64 = 13.0;
const TABLE: f64 = 8.0;
const ROW_PITCH: f64 = 12.0;
/// Footer baseline, its left (title) and right (publisher) starts.
const FOOTER_Y: f64 = 36.0;
const FOOTER_LEFT_X: f64 = 72.0;
const FOOTER_RIGHT_X: f64 = 430.0;
const TITLE: &str = "Household Budgets in the Region: 2023";
const PUBLISHER: &str = "Example Statistics Office";
/// Portrait pages, then sideways pages.
const PORTRAIT_PAGES: usize = 3;
const SIDEWAYS_PAGES: usize = 3;

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// The running footer in the sheet's own (portrait) frame, folio first.
fn footer(folio: usize) -> String {
    let mut out = text("F2", BODY, FOOTER_LEFT_X, FOOTER_Y, &folio.to_string());
    out.push_str(&text("F1", BODY, FOOTER_LEFT_X + 2.0 * BODY, FOOTER_Y, TITLE));
    out.push_str(&text("F1", BODY, FOOTER_RIGHT_X, FOOTER_Y, PUBLISHER));
    out
}

fn portrait_page(folio: usize) -> Sheet {
    let mut content = text("F2", 14.0, 72.0, 720.0, &format!("Section {folio} Overview"));
    let mut y = 690.0;
    for line in 0..24 {
        content.push_str(&text(
            "F1",
            BODY,
            72.0,
            y,
            &format!("Line {line} of section {folio} describes the sample budget figures in plain words."),
        ));
        y -= LEADING;
    }
    content.push_str(&footer(folio));
    Sheet { content, width: SHEET_W, height: SHEET_H }
}

/// A landscape table drawn sideways on a portrait sheet, under the sheet's
/// horizontal running footer.
fn sideways_page(folio: usize) -> Sheet {
    // Upright landscape frame: SHEET_H wide, SHEET_W tall.
    let cols = [60.0, 240.0, 340.0, 440.0, 540.0];
    let mut table = text("F2", TABLE, cols[0], 560.0, &format!("Table A-{folio}. Budgets by Year"));
    let mut y = 540.0;
    for (c, h) in ["Year", "Households", "Income", "Spending", "Saving"].iter().enumerate() {
        table.push_str(&text("F1", TABLE, cols[c], y, h));
    }
    for r in 0..20 {
        y -= ROW_PITCH;
        let year = 2023 - r;
        let values = [format!("{year}"), format!("{},{:03}", 120 + r, 37 * r % 1000), format!("{}.{}", 50 + r, r % 10), format!("{}.{}", 40 + r, (r + 3) % 10), format!("{}.{}", 9 + r % 4, (r + 7) % 10)];
        for (c, v) in values.iter().enumerate() {
            table.push_str(&text("F1", TABLE, cols[c], y, v));
        }
    }
    let mut sheet = turned_sideways(&table, SHEET_H, SHEET_W);
    sheet.content.push_str(&footer(folio));
    sheet
}

fn report() -> String {
    let mut sheets: Vec<Sheet> = (1..=PORTRAIT_PAGES).map(portrait_page).collect();
    sheets.extend((PORTRAIT_PAGES + 1..=PORTRAIT_PAGES + SIDEWAYS_PAGES).map(sideways_page));
    convert_sheets(&sheets)
}

/// The running footer is kept once (its first copy) and dropped from every
/// later page, the sideways sheets included.
#[test]
fn a_sideways_sheet_drops_the_running_footer_like_a_portrait_sheet() {
    let md = report();
    for line in [TITLE, PUBLISHER] {
        assert_eq!(md.matches(line).count(), 1, "running footer {line:?} kept more than once:\n{md}");
    }
    // The sideways tables are still read.
    for row in ["2023", "2004"] {
        assert!(md.lines().any(|l| l.starts_with('|') && l.contains(row)), "row {row} lost:\n{md}");
    }
}

/// Control: with portrait sheets only, the same footer is kept once.
#[test]
fn portrait_sheets_keep_the_running_footer_once() {
    let sheets: Vec<Sheet> = (1..=PORTRAIT_PAGES + SIDEWAYS_PAGES).map(portrait_page).collect();
    let md = convert_sheets(&sheets);
    for line in [TITLE, PUBLISHER] {
        assert_eq!(md.matches(line).count(), 1, "running footer {line:?}:\n{md}");
    }
}
