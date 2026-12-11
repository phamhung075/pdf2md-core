// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Open column-ruled frames and spanner header lines. All content synthetic.

use super::super::spanner::spanner_row;
use super::open_edges;
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::WordTok;

const SIZE: f64 = 9.0;
/// Interior column rules; the capping rule runs one column past each.
const RULES: [f64; 4] = [351.0, 394.0, 437.0, 479.0];
const CAP: (f64, f64, f64) = (345.0, 303.0, 526.0);
const LO: f64 = 211.0;

fn sp(text: &str, x: f64, y: f64) -> Span {
    let w = 0.5 * SIZE * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance: w,
        word_advance: w,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// A body row: stub label and one value per column (outer columns included).
fn row(label: &str, y: f64) -> Vec<Span> {
    let mut l = vec![sp(label, 98.0, y)];
    for x in [325.0, 370.0, 413.0, 456.0, 500.0] {
        l.push(sp("0.3", x, y));
    }
    l
}

#[test]
fn capping_rule_states_the_outer_value_columns_and_the_stub() {
    let lines = vec![row("Current dollars", 330.0), row("Chained dollars", 318.0)];
    let (left, right) = open_edges(&lines, &RULES, LO, CAP.0, &[CAP]);
    assert_eq!(left.len(), 2, "stub edge and implied left edge: {left:?}");
    assert!(left[0] < 98.0 && (left[1] - 303.0).abs() < 1e-9, "{left:?}");
    assert_eq!(right, vec![526.0]);
}

/// A header band over a body drawn below it: the overhang holds a header label
/// and a single column number, not a value column. No edge is implied.
#[test]
fn overhang_with_one_column_number_is_not_a_value_column() {
    let mut header = vec![sp("Memo", 485.0, 335.0)];
    header.extend(RULES.iter().map(|&x| sp("Label", x + 5.0, 335.0)));
    let mut numbers: Vec<Span> = (1..=4).map(|k| sp(&k.to_string(), RULES[k - 1] + 20.0, 320.0)).collect();
    numbers.push(sp("5", 505.0, 320.0));
    let lines = vec![header, numbers];
    let (left, right) = open_edges(&lines, &RULES, LO, CAP.0, &[CAP]);
    assert!(left.is_empty() && right.is_empty(), "{left:?} {right:?}");
}

/// A page-wide rule far past the outer column rules is not a capping rule of
/// the value block.
#[test]
fn page_wide_rule_implies_no_edges() {
    let lines = vec![row("Current dollars", 330.0), row("Chained dollars", 318.0)];
    let (left, right) = open_edges(&lines, &RULES, LO, CAP.0, &[(345.0, 40.0, 580.0)]);
    assert!(left.is_empty() && right.is_empty(), "{left:?} {right:?}");
}

fn tok(text: &str, x0: f64) -> WordTok {
    WordTok { text: text.to_string(), x0, x1: x0 + 0.5 * SIZE * text.chars().count() as f64 }
}

/// A spanner over the value columns is one cell where it starts; a caption of
/// a neighbouring table on the same baseline, outside the frame, is ignored.
#[test]
fn spanner_ignores_text_outside_the_frame() {
    let boundaries = [97.0, 303.0, 351.0, 394.0, 437.0, 479.0, 526.0];
    let words = vec![tok("Neighbour caption", 10.0), tok("Percent change from preceding month", 336.0)];
    let row = spanner_row(&words, SIZE, &boundaries).expect("spanner");
    assert_eq!(row[1], "Percent change from preceding month");
    assert!(row.iter().all(|c| !c.contains("Neighbour")), "{row:?}");
}

/// A bare value run is never a spanner.
#[test]
fn value_run_is_not_a_spanner() {
    let boundaries = [97.0, 303.0, 351.0, 394.0, 437.0, 479.0, 526.0];
    assert!(spanner_row(&[tok("1.2 3.4 5.6 7.8", 340.0)], SIZE, &boundaries).is_none());
}
