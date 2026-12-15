// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Complementary column merging of right-aligned value columns. Synthetic
//! geometry after UNCTAD WIR 2024 annex table 1 (p177).

use super::*;

const TOL: f64 = 1.5;
/// Stub start, then the start and right edge of two value columns: the wide
/// values ("34 101") start on the start ruler, the narrow ones ("97") right of
/// the halfway point between start and edge, so each column opens two slots.
const RULERS: [f64; 5] = [56.7, 139.6, 158.5, 176.6, 195.5];

fn word(text: &str, x0: f64, x1: f64) -> WordTok {
    WordTok { text: text.into(), x0, x1 }
}

fn row(words: Vec<WordTok>) -> RowInfo {
    RowInfo { starts: words.iter().map(|w| w.x0).collect(), ends: words.iter().map(|w| w.x1).collect(), words, size: 6.5 }
}

fn merged(info: &[RowInfo]) -> Vec<Vec<String>> {
    let idx: Vec<usize> = (0..info.len()).collect();
    let cells = bucket_rows_content_aware(info, &idx, &RULERS, TOL, 7.0);
    merge_complementary_columns(cells, &idx, info, &RULERS, TOL).0
}

fn table(stranded: Vec<WordTok>) -> Vec<RowInfo> {
    vec![
        row(vec![word("Mexico", 56.7, 78.8), word("34 101", 139.6, 158.5), word("34 617", 176.6, 195.5)]),
        row(vec![word("Dominica", 56.7, 78.1), word("97", 152.7, 158.5), word("76", 186.2, 195.5)]),
        row(vec![word("Haiti", 56.7, 66.8), word("105", 146.0, 158.5), word("75", 186.2, 195.5)]),
        row(stranded),
    ]
}

/// A footnote letter left on a wrapped label's first line ("Saint Vincent and
/// the" with its "b", the value "28" on the line below) starts on the first
/// column's right edge. It marks a value, it starts no column: that edge stays
/// an edge, the column's two slots merge, and every value sits in its year.
#[test]
fn stranded_footnote_letter_does_not_split_a_value_column() {
    let out = merged(&table(vec![word("Saint Vincent and the", 56.7, 105.8), word("b", 158.7, 160.4), word("58b", 186.2, 195.6)]));
    assert!(out.iter().all(|r| r.len() == 3), "{out:?}");
    assert_eq!(out[0], vec!["Mexico", "34 101", "34 617"]);
    assert_eq!(out[1], vec!["Dominica", "97", "76"]);
    assert_eq!(out[3], vec!["Saint Vincent and the", "b", "58b"]);
}

/// A word that is not a lone footnote letter starting on that edge is a
/// column start: the two slots stay apart.
#[test]
fn word_starting_on_the_edge_still_splits_the_slots() {
    let out = merged(&table(vec![word("Saint Vincent and the", 56.7, 105.8), word("bb", 158.7, 162.0), word("58b", 186.2, 195.6)]));
    assert_eq!(out[0].len(), 4, "{out:?}");
}

/// Only a column's own words tell whether it runs into the next one: a long
/// label further left, reaching past both, merges nothing.
#[test]
fn a_long_label_left_of_a_pair_does_not_merge_it() {
    let rulers = [0.0, 50.0, 100.0, 150.0];
    let info = [
        row(vec![word("Total of all the regions", 0.0, 120.0), word("7", 150.0, 155.0)]),
        row(vec![word("North", 0.0, 25.0), word("12", 50.0, 60.0), word("8", 150.0, 155.0)]),
        row(vec![word("South", 0.0, 25.0), word("31", 100.0, 110.0), word("9", 150.0, 155.0)]),
    ];
    let cells: Vec<Vec<String>> = (0..3).map(|ri| bucket(&info, ri, &rulers)).collect();
    let (out, kept) = merge_complementary_columns(cells.clone(), &[0, 1, 2], &info, &rulers, TOL);
    assert_eq!((out, kept), (cells, rulers.to_vec()));
}
