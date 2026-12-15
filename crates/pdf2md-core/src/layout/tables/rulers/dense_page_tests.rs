// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The scan of a page dense with numbers must not read the whole page again
//! for every window of rows it tries.

use super::tests_common::sz;
use super::*;

/// `rows` x `cols` values on a tight pitch. The first column repeats one value,
/// so no window is a table and the scan tries one from every row.
fn dense_page(rows: usize, cols: usize, value: impl Fn(usize, usize) -> String) -> Vec<Vec<Span>> {
    let cell = |row: usize, col: usize| {
        let text = if col == 0 { "0".to_string() } else { value(row, col) };
        let width = 1.5 * text.len() as f64;
        sz(&text, 30.0 + 14.0 * col as f64, 6000.0 - 8.0 * row as f64, width, 2.5)
    };
    (0..rows).map(|row| (0..cols).map(|col| cell(row, col)).collect()).collect()
}

/// The steps of [`find_tables`] on a page where it finds nothing. One step is
/// a row asked about a ruler or an edge read into a cluster.
fn steps_without_a_table(lines: &[Vec<Span>]) -> usize {
    let mut hits = Vec::new();
    let steps = work::steps_of(|| hits = find_tables(lines));
    assert!(hits.is_empty(), "the page must make the scan try every window");
    steps
}

/// Asking every row about every candidate in each of the `ROWS * ROWS / 2`
/// windows took 45 steps per edge and starting row on this page.
#[test]
fn dense_number_page_is_not_read_again_for_every_window() {
    const ROWS: usize = 40;
    const COLS: usize = 40;
    let number = |row: usize, col: usize| ((row * 7 + col * 13) % 140).to_string();
    for lines in [dense_page(ROWS, COLS, |_, _| "0".to_string()), dense_page(ROWS, COLS, number)] {
        let edges = 2 * ROWS * COLS;
        let steps = steps_without_a_table(&lines);
        assert!(steps < 20 * ROWS * edges, "{steps} steps for {edges} edges");
    }
}

/// The scan tries a window for every pair of rows, so twice the rows may cost
/// four times the steps, but not eight times: a window must not ask all its
/// rows again. The values differ in length, so both edges of a column give
/// candidates and their means move from window to window.
#[test]
fn long_number_page_costs_no_more_than_its_number_of_windows() {
    let number = |row: usize, col: usize| (7usize.pow(1 + ((row * 5 + col * 3) % 11 % 4) as u32) + row % 3).to_string();
    let steps = |rows: usize| steps_without_a_table(&dense_page(rows, 6, number));
    let (short, long) = (steps(80), steps(320));
    assert!(long < 20 * short, "{short} steps for 80 rows, {long} for 320");
}
