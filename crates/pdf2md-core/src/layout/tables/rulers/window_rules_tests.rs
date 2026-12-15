// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The window vetoes on small hand-set rows.

use super::*;

const RULERS: [f64; 4] = [0.0, 50.0, 100.0, 150.0];

/// A row of 10 pt type from `(x0, x1)` words.
fn row(words: &[(f64, f64)]) -> RowInfo {
    let words: Vec<WordTok> = words.iter().map(|&(x0, x1)| WordTok { text: "ab".into(), x0, x1 }).collect();
    RowInfo { starts: words.iter().map(|w| w.x0).collect(), ends: words.iter().map(|w| w.x1).collect(), words, size: 10.0 }
}

#[test]
fn half_of_the_measured_boundaries_must_be_wide() {
    let wide = |rows: &[RowInfo]| has_wide_column_majority(rows, &(0..rows.len()).collect::<Vec<_>>(), &RULERS);
    // Gaps of 30, 30 and 2 points, then of 2, 2 and 30.
    assert!(wide(&[row(&[(0.0, 20.0), (50.0, 70.0), (100.0, 148.0), (150.0, 160.0)])]));
    assert!(!wide(&[row(&[(0.0, 48.0), (50.0, 98.0), (100.0, 120.0), (150.0, 160.0)])]));
    // The boundary no row measures does not count: one of two is wide.
    assert!(wide(&[row(&[(0.0, 48.0), (50.0, 70.0), (100.0, 120.0)])]));
    // A boundary is wide when half of its rows are.
    let (tight, open) = (row(&[(0.0, 48.0), (50.0, 60.0)]), row(&[(0.0, 20.0), (50.0, 60.0)]));
    assert!(wide(&[tight.clone(), open.clone()]));
    assert!(!wide(&[tight.clone(), tight, open]));
    assert!(!wide(&[row(&[(0.0, 20.0)]), row(&[(50.0, 60.0)])]), "nothing measured");
}

#[test]
fn flowing_and_multi_column_rows_are_counted_by_cell() {
    let rows = [
        row(&[(0.0, 20.0), (50.0, 60.0)]),  // two cells, wide apart
        row(&[(0.0, 45.0), (50.0, 60.0)]),  // two cells, a word space apart
        row(&[(0.0, 10.0), (12.0, 20.0)]),  // two words of one cell
        row(&[(0.0, 20.0), (100.0, 110.0)]), // two cells, none adjacent
        row(&[]),
    ];
    let all: Vec<usize> = (0..rows.len()).collect();
    assert_eq!(count_multi_col_rows(&rows, &all, &RULERS), 3);
    assert_eq!(count_flowing_rows(&rows, &all, &RULERS), 1);
}
