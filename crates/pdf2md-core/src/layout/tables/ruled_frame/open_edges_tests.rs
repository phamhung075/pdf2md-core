// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Open column-ruled frames and spanner header lines. All content synthetic.

use super::super::spanner::spanner_row;
use super::{open_edges, restored_edges};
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

/// Boxed-header fixture: interior column rules (pitch 40), a row-label stub
/// three columns wide left of the first rule, one value column right of the
/// last. The group heads' bottom rule (the band's top) starts *at* the first
/// column rule — the stub head is a box of its own — and only the header's
/// bottom rule, inside the band, runs the full table width.
const BOX_RULES: [f64; 5] = [180.0, 220.0, 260.0, 300.0, 340.0];
const BOX_LEFT: f64 = 60.0;
const BOX_RIGHT: f64 = 380.0;
const BOX_HI: f64 = 500.0;
const BOX_LO: f64 = 300.0;
const GROUP_CAP: (f64, f64, f64) = (BOX_HI, 180.4, BOX_RIGHT);
const HEADER_BOTTOM: (f64, f64, f64) = (480.0, BOX_LEFT, BOX_RIGHT);

/// A body row of the boxed fixture: a month label and one value per column
/// (the last column included).
fn box_row(label: &str, y: f64) -> Vec<Span> {
    let mut l = vec![sp(label, 66.0, y)];
    for x in [186.0, 226.0, 266.0, 306.0, 346.0] {
        l.push(sp("1,234", x, y));
    }
    l
}

fn box_body() -> Vec<Vec<Span>> {
    ["January", "February", "March"].iter().enumerate().map(|(k, m)| box_row(m, 470.0 - 10.0 * k as f64)).collect()
}

/// The header's bottom rule states both outer edges: the wide row-label stub
/// on the left (not a value column, so not pitch-sized) and the last value
/// column on the right.
#[test]
fn header_bottom_rule_states_a_wide_stub_and_the_last_column() {
    let (left, right) = restored_edges(&box_body(), &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert_eq!(left, vec![BOX_LEFT], "stub edge");
    assert_eq!(right, vec![BOX_RIGHT], "last column edge");
}

/// Labels running out past the rule's left end are not a stub the rule
/// encloses (a side column of text): no left edge is implied.
#[test]
fn text_left_of_the_rule_is_not_an_enclosed_stub() {
    let mut lines = box_body();
    for l in &mut lines {
        l.insert(0, sp("Side", 20.0, l[0].y));
    }
    let (left, right) = restored_edges(&lines, &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(right, vec![BOX_RIGHT]);
}

/// A full-width rule outside the band (a rule under some other block) states
/// nothing about this frame's left edge; the group heads' rule starting at
/// the first column rule still states the last column.
#[test]
fn a_rule_outside_the_band_states_no_stub() {
    let below = (BOX_LO - 40.0, BOX_LEFT, BOX_RIGHT);
    let (left, right) = restored_edges(&box_body(), &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, below]);
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(right, vec![BOX_RIGHT], "the group rule reaching the first column rule caps the frame");
}

/// A page-wide rule over a stub strip that holds a label *and* a value per
/// line (two cells) restores no stub; its far overhangs are no value columns.
#[test]
fn page_wide_rule_restores_no_edges_over_a_two_cell_strip() {
    let lines = vec![row("Current dollars", 330.0), row("Chained dollars", 318.0)];
    let (left, right) = restored_edges(&lines, &RULES, LO, CAP.0, &[(345.0, 40.0, 580.0)]);
    assert!(left.is_empty() && right.is_empty(), "{left:?} {right:?}");
}

/// With a page-wide rule in the band as well, the table's own header rule —
/// the nearer overhang — states the stub edge.
#[test]
fn the_nearest_crossing_rule_states_the_stub_edge() {
    let page_wide = (490.0, 30.0, 590.0);
    let (left, right) = restored_edges(&box_body(), &BOX_RULES, BOX_LO, BOX_HI, &[page_wide, GROUP_CAP, HEADER_BOTTOM]);
    assert_eq!(left, vec![BOX_LEFT], "stub edge");
    assert_eq!(right, vec![BOX_RIGHT], "last column edge");
}

/// A label run starting just left of the rule's end, set close to the stub
/// labels (no gap a cell boundary would leave): the rule does not enclose
/// it, so it states no stub edge.
#[test]
fn a_label_straddling_the_rule_end_is_not_an_enclosed_stub() {
    let mut lines = box_body();
    for l in &mut lines {
        l.insert(0, sp("Side", BOX_LEFT - 12.0, l[0].y));
    }
    let (left, _) = restored_edges(&lines, &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert!(left.is_empty(), "{left:?}");
}

/// A body row whose rank columns — the third interior column and the last
/// column — carry a not-applicable mark instead of a value (a summary by area,
/// ranked only by country): `mark` in the last column.
fn marked_row(label: &str, y: f64, mark: &str) -> Vec<Span> {
    let mut l = box_row(label, y);
    l[3] = sp("(X)", 266.0, y);
    l[5] = sp(mark, 346.0, y);
    l
}

/// FT-900 p59: the last column holds only the "(X)" marks the row repeats in
/// its other rank column. It is the table's last column all the same, so the
/// header's bottom rule restores its edge.
#[test]
fn a_last_column_of_the_rows_own_marks_is_restored() {
    let lines: Vec<Vec<Span>> = ["Africa", "Europe", "Oceania"].iter().enumerate().map(|(k, a)| marked_row(a, 470.0 - 10.0 * k as f64, "(X)")).collect();
    let (left, right) = restored_edges(&lines, &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert_eq!(left, vec![BOX_LEFT], "stub edge");
    assert_eq!(right, vec![BOX_RIGHT], "last column edge");
}

/// A word in the overhang the row does not carry elsewhere (a side note) is
/// no column of the table: no right edge is restored.
#[test]
fn an_overhang_of_words_the_row_does_not_repeat_is_not_restored() {
    let lines: Vec<Vec<Span>> = ["Africa", "Europe", "Oceania"].iter().enumerate().map(|(k, a)| marked_row(a, 470.0 - 10.0 * k as f64, "(Z)")).collect();
    let (_, right) = restored_edges(&lines, &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert!(right.is_empty(), "{right:?}");
}

/// Only one in-band line labels the strip left of the first column rule (the
/// other lines hold values only): one label is no row-label column, so no
/// stub edge is restored.
#[test]
fn a_single_label_states_no_stub() {
    let mut lines = box_body();
    for l in lines.iter_mut().skip(1) {
        l.remove(0);
    }
    let (left, _) = restored_edges(&lines, &BOX_RULES, BOX_LO, BOX_HI, &[GROUP_CAP, HEADER_BOTTOM]);
    assert!(left.is_empty(), "{left:?}");
}

/// In-band rules that each run past one outer column rule but stop short of
/// the other (a group rule under some columns only) cross not all the column
/// rules: they state no outer edge.
#[test]
fn rules_short_of_a_column_rule_restore_no_edges() {
    let partial = [(480.0, BOX_LEFT, 250.0), (470.0, 250.0, BOX_RIGHT)];
    let (left, right) = restored_edges(&box_body(), &BOX_RULES, BOX_LO, BOX_HI, &partial);
    assert!(left.is_empty() && right.is_empty(), "{left:?} {right:?}");
}

/// An in-band rule (not the cap) running one column past each outer column
/// rule over value columns, row labels further left (P60 Table A-6 p48): the
/// left overhang is a value column, so it restores both that column's edge
/// and the stub edge left of the labels, and the right overhang its edge.
#[test]
fn an_in_band_rule_over_outer_value_columns_restores_them_and_the_stub() {
    let lines = vec![row("Current dollars", 330.0), row("Chained dollars", 318.0)];
    let (left, right) = restored_edges(&lines, &RULES, LO, CAP.0, &[(340.0, CAP.1, CAP.2)]);
    assert_eq!(left, vec![97.0, CAP.1], "stub edge and left value column edge");
    assert_eq!(right, vec![CAP.2]);
}
