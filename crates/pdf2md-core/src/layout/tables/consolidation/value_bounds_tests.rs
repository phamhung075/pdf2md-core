// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column bounds between right-aligned value columns. Synthetic geometry.

use super::*;
use crate::layout::tables::rulers::WordTok;

const TOL: f64 = 1.5;
/// Right edges of two adjacent value columns; their halfway bound is 251.4.
const E1: f64 = 227.2;
const E2: f64 = 275.6;

fn row(words: &[(f64, f64)]) -> RowInfo {
    let words: Vec<WordTok> = words.iter().map(|&(x0, x1)| WordTok { text: "9".into(), x0, x1 }).collect();
    RowInfo { starts: words.iter().map(|w| w.x0).collect(), ends: words.iter().map(|w| w.x1).collect(), words, size: 6.5 }
}

fn bounds(rows: &[&[(f64, f64)]]) -> Vec<f64> {
    let info: Vec<RowInfo> = rows.iter().map(|r| row(r)).collect();
    let idx: Vec<usize> = (0..info.len()).collect();
    window_bounds(&info, &idx, &[E1, E2], TOL)
}

/// A wide value of the second column starts left of the halfway bound: the
/// first column's edge is the bound, so it stays in its column.
#[test]
fn wide_value_stays_in_its_right_aligned_column() {
    let b = bounds(&[&[(210.0, E1), (246.7, E2)], &[(220.0, E1), (270.0, E2)]]);
    assert_eq!(b, vec![E1 + TOL]);
}

/// The halfway bound stays when it splits nothing (every value of the second
/// column starts right of it), when a word between the edges ends elsewhere
/// (a column without a ruler of its own), or when a word starts on a ruler
/// (a left-aligned column).
#[test]
fn halfway_bound_stays_unless_it_splits_the_column() {
    let mid = vec![0.5 * (E1 + E2)];
    assert_eq!(bounds(&[&[(210.0, E1), (260.0, E2)], &[(220.0, E1), (270.0, E2)]]), mid, "narrow values");
    assert_eq!(bounds(&[&[(210.0, E1), (246.7, E2)], &[(220.0, E1), (240.0, 248.0)], &[(220.0, E1), (270.0, E2)]]), mid, "unruled column");
    assert_eq!(bounds(&[&[(210.0, E1), (246.7, E2)], &[(E1, 240.0), (270.0, E2)]]), mid, "word starting on a ruler");
}

fn word(text: &str, x0: f64, x1: f64) -> WordTok {
    WordTok { text: text.into(), x0, x1 }
}

fn text_row(words: Vec<WordTok>) -> RowInfo {
    RowInfo { starts: words.iter().map(|w| w.x0).collect(), ends: words.iter().map(|w| w.x1).collect(), words, size: 6.5 }
}

/// UNCTAD WIR 2024 p176: a footnote letter ("c") left on a wrapped label's
/// first line starts just right of the second column's edge. It is a mark, not
/// a column start: the second ruler stays a right edge, so the bound is the
/// first edge and the wide value ("21 628") stays in its own column.
#[test]
fn stranded_footnote_letter_keeps_the_right_edge() {
    let info = vec![
        text_row(vec![word("25 390", 210.0, E1), word("21 628", 246.7, E2)]),
        text_row(vec![word("3 579", 213.0, E1), word("3 959", 260.0, E2)]),
        text_row(vec![word("c", E2 + 0.3, E2 + 1.6)]),
    ];
    let idx: Vec<usize> = (0..info.len()).collect();
    assert_eq!(window_bounds(&info, &idx, &[E1, E2], TOL), vec![E1 + TOL]);
}

/// Right edges of three adjacent value columns 37pt apart (UNCTAD WIR 2024
/// p176: 2021, 2022 and 2023), the third also a start of a left-aligned word.
const F0: f64 = 269.5;
const F1: f64 = 306.5;
const F2: f64 = 343.6;

/// The first edge is never the bound when it moves a value into a cell that
/// already holds another value of its row: there the halfway bound stays.
/// Here the third ruler is not a right edge (a word starts on it), so the
/// wide third-column value ("21 628" from 324.8) stays left of its halfway
/// bound; taking F0 as the bound of the first pair would file "25 390" into
/// that same cell ("25 390 21 628").
#[test]
fn edge_bound_never_fuses_two_values_of_a_row() {
    let info = vec![
        text_row(vec![word("21 131", 250.7, F0), word("25 390", 287.7, F1), word("21 628", 324.8, F2)]),
        text_row(vec![word("3 483", 253.9, F0), word("3 579", 290.9, F1), word("3 959", 327.9, F2)]),
        text_row(vec![word("Lao", F2, F2 + 9.0)]),
    ];
    let idx: Vec<usize> = (0..info.len()).collect();
    let b = window_bounds(&info, &idx, &[F0, F1, F2], TOL);
    assert_eq!(b, vec![0.5 * (F0 + F1), 0.5 * (F1 + F2)]);
}

/// The guard reverts an edge bound only for a word that bound moved: two
/// separate words of a row right of the second edge (a note after the last
/// column) already shared a cell under the halfway bound, and do not undo it.
#[test]
fn words_the_edge_did_not_move_keep_the_edge_bound() {
    let info = vec![
        text_row(vec![word("25 390", 210.0, E1), word("21 628", 246.7, E2)]),
        text_row(vec![word("3 579", 213.0, E1), word("3 959", 260.0, E2), word("est.", E2 + 8.0, E2 + 14.0), word("2023", E2 + 24.0, E2 + 36.0)]),
    ];
    let idx: Vec<usize> = (0..info.len()).collect();
    assert_eq!(window_bounds(&info, &idx, &[E1, E2], TOL), vec![E1 + TOL]);
}

/// A moved value followed within a word space by its own footnote letter is
/// one value, not two values fused: the edge bound stays.
#[test]
fn moved_value_with_its_mark_keeps_the_edge_bound() {
    let info = vec![
        text_row(vec![word("25 390", 210.0, E1), word("21 628", 246.7, E2), word("b", E2 + 0.3, E2 + 1.6)]),
        text_row(vec![word("3 579", 213.0, E1), word("3 959", 260.0, E2)]),
    ];
    let idx: Vec<usize> = (0..info.len()).collect();
    assert_eq!(window_bounds(&info, &idx, &[E1, E2], TOL), vec![E1 + TOL]);
}

/// UNCTAD WIR 2024 p177: the stranded footnote letter belongs to the first
/// column's value and starts just right of the first edge, between the two
/// edges. It ends on neither and opens no column: the second column is still
/// right-aligned, so the bound is the first edge.
#[test]
fn stranded_letter_between_the_edges_keeps_the_edge_bound() {
    let info = vec![
        text_row(vec![word("34 101", 210.0, E1), word("34 617", 246.7, E2)]),
        text_row(vec![word("838", 215.0, E1), word("503", 262.0, E2)]),
        text_row(vec![word("b", E1 + 0.3, E1 + 1.6)]),
    ];
    let idx: Vec<usize> = (0..info.len()).collect();
    assert_eq!(window_bounds(&info, &idx, &[E1, E2], TOL), vec![E1 + TOL]);
}
