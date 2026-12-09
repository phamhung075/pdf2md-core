// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A portrait page whose content is drawn sideways (a landscape table set with
//! a rotated text matrix, no `/Rotate`) is read in its landscape reading frame:
//! the cross-direction text (a horizontal running footer on the portrait
//! sheet) and the drawn rules must follow the text into that frame.

use super::tests_common::*;
use super::*;

/// Text size of the synthetic landscape table.
const SIZE: f64 = 8.0;
/// Device x of the first (top, in reading frame) table row; rows step by
/// [`ROW_STEP`] towards +x, because upward text reads with device -x as "up".
const FIRST_ROW_X: f64 = 120.0;
const ROW_STEP: f64 = 12.0;
/// Device y of each column's start (the reading frame's x).
const COLS_Y: [f64; 5] = [100.0, 200.0, 260.0, 320.0, 380.0];

const ROWS: [[&str; 5]; 8] = [
    ["2019", "128,500", "7.3", "10.6", "81,210"],
    ["2018", "128,600", "8.3", "10.9", "75,790"],
    ["2017", "127,700", "8.4", "11.3", "74,810"],
    ["2016", "126,200", "8.6", "11.4", "73,520"],
    ["2015", "125,800", "8.4", "11.3", "71,000"],
    ["2014", "124,600", "9.3", "11.5", "67,360"],
    ["2013", "123,900", "9.2", "11.1", "68,220"],
    ["2012", "122,500", "9.1", "11.9", "65,740"],
];

/// One upward (bottom-to-top) run with its baseline at device `x` starting at
/// device `y`.
fn upward(x: f64, y: f64, text: &str) -> Vec<Operation> {
    vec![
        tm_at(0.0, 1.0, -1.0, 0.0, x, y),
        Operation::new("Tj", vec![Object::string_literal(text.to_string())]),
    ]
}

/// The sideways table page: caption, header and [`ROWS`] drawn upward, plus a
/// horizontal running footer along the portrait sheet's bottom edge, drawn as
/// several kerned `TJ` pieces the way a typesetter splits a line.
fn sideways_table_page(extra: Vec<Operation>) -> Vec<Operation> {
    let mut ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
    ];
    ops.extend(upward(FIRST_ROW_X - 3.0 * ROW_STEP, COLS_Y[0], "Table A-2."));
    ops.extend(upward(FIRST_ROW_X - 2.0 * ROW_STEP, COLS_Y[0], "Households by Total Money Income"));
    for (col, head) in ["Year", "Number", "Under", "Over", "Median"].iter().enumerate() {
        ops.extend(upward(FIRST_ROW_X - ROW_STEP, COLS_Y[col], head));
    }
    for (r, row) in ROWS.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            ops.extend(upward(FIRST_ROW_X + r as f64 * ROW_STEP, COLS_Y[c], cell));
        }
    }
    ops.push(tm_at(1.0, 0.0, 0.0, 1.0, 72.0, 36.0));
    ops.push(Operation::new(
        "TJ",
        vec![Object::Array(vec![
            Object::string_literal("16 "),
            Object::string_literal("Inc"),
            Object::Integer(-10),
            Object::string_literal("ome in the Unit"),
            Object::Integer(-10),
            Object::string_literal("ed S"),
            Object::Integer(-10),
            Object::string_literal("tates: 2023"),
        ])],
    ));
    ops.push(Operation::new("ET", vec![]));
    ops.extend(extra);
    ops
}

fn sideways_text(extra: Vec<Operation>) -> String {
    let (doc, page_id) = pdf_page_with(sideways_table_page(extra), None, None, [0.0, 0.0, 612.0, 792.0]);
    extract_page_glyphs(&doc, page_id, true, true, false).expect("page text").text
}

/// The horizontal footer of a sideways page reads as one line of its own, and
/// none of its pieces lands in a table row of the rotated content.
#[test]
fn cross_direction_footer_of_a_sideways_page_stays_one_line() {
    let text = sideways_text(Vec::new());
    assert!(
        text.lines().any(|l| l.contains("16") && l.contains("Income in the United States: 2023")),
        "footer was not read as one line:\n{text}"
    );
    for piece in ["Inc", "ome in the Unit", "ed S", "tates"] {
        let stray = text
            .lines()
            .filter(|l| l.contains(piece) && !l.contains("Income in the United States"))
            .filter(|l| !l.contains("Total Money Income"))
            .collect::<Vec<_>>();
        assert!(stray.is_empty(), "footer piece {piece:?} leaked into {stray:?}:\n{text}");
    }
}

/// With the footer kept out of the rotated frame, every data row of the
/// sideways table is one table row holding its stub label and all its values.
#[test]
fn sideways_table_rows_keep_all_their_values() {
    let text = sideways_text(Vec::new());
    for row in ROWS {
        let ok = text.lines().any(|l| {
            l.starts_with('|')
                && l.split('|').nth(1).map(str::trim) == Some(row[0])
                && row.iter().all(|v| l.split('|').any(|c| c.trim() == *v))
        });
        assert!(ok, "row {row:?} is not one table row:\n{text}");
    }
    assert!(text.contains("Table A-2."), "caption lost:\n{text}");
}

/// Reading-frame distance of an underline rule below its baseline.
const UNDERLINE_DROP: f64 = 1.5;
/// Thickness of the underline rule.
const UNDERLINE_WEIGHT: f64 = 0.5;

/// An underline drawn under a heading of a sideways page is a vertical thin
/// rule on the portrait sheet: it must turn with the text to underline the
/// heading in the reading frame, and must not underline the lines around it.
#[test]
fn rules_of_a_sideways_page_turn_with_its_text() {
    let lines = ["Summary", "the first line of the body", "the second line of the body", "the third line of the body"];
    let mut ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
    ];
    for (r, line) in lines.iter().enumerate() {
        ops.extend(upward(FIRST_ROW_X + r as f64 * ROW_STEP, COLS_Y[0], line));
    }
    ops.push(Operation::new("ET", vec![]));
    // Below the baseline in the reading frame is device +x for upward text.
    let heading_width = SIZE * 0.6 * lines[0].len() as f64;
    ops.push(Operation::new(
        "re",
        vec![rl(FIRST_ROW_X + UNDERLINE_DROP), rl(COLS_Y[0]), rl(UNDERLINE_WEIGHT), rl(heading_width)],
    ));
    ops.push(Operation::new("f", vec![]));
    let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 612.0, 792.0]);
    let pt = extract_page_glyphs(&doc, page_id, true, true, false).expect("page text");
    assert!(pt.text.contains("<u>Summary</u>"), "heading underline lost:\n{}", pt.text);
    assert_eq!(pt.text.matches("<u>").count(), 1, "underline spread:\n{}", pt.text);
}
