// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Footnote letters raised on table values. Synthetic geometry only.

use super::*;

const SIZE: f64 = 6.5;
const Y: f64 = 600.0;

fn base(text: &str) -> PlacedWord<'_> {
    PlacedWord { text, x0: 200.0, x1: 227.2, y: Y, size: SIZE }
}

fn mark(text: &str, gap: f64, rise: f64, size: f64) -> PlacedWord<'_> {
    PlacedWord { text, x0: 227.2 + gap, x1: 228.5 + gap, y: Y + rise, size }
}

#[test]
fn raised_small_letter_after_digits_is_a_value_mark() {
    assert!(is_value_mark(&mark("b", 0.4, 2.1, 3.0), &base("1 990")));
}

/// Not a value mark: a letter on the baseline, set at the body size, two
/// letters, after a word, or set apart from the value.
#[test]
fn baseline_full_size_word_or_distant_letters_are_not_value_marks() {
    let value = base("1 990");
    assert!(!is_value_mark(&mark("b", 0.4, 0.0, 3.0), &value), "on the baseline");
    assert!(!is_value_mark(&mark("b", 0.4, 2.1, SIZE), &value), "full size");
    assert!(!is_value_mark(&mark("bc", 0.4, 2.1, 3.0), &value), "two letters");
    assert!(!is_value_mark(&mark("B", 0.4, 2.1, 3.0), &value), "a capital");
    assert!(!is_value_mark(&mark("b", 0.4, 2.1, 3.0), &base("World")), "after a word");
    assert!(!is_value_mark(&mark("b", 4.0, 2.1, 3.0), &value), "set apart");
    assert!(!is_value_mark(&mark("b", 0.4, 6.0, 3.0), &value), "a line above");
}

fn span(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = 0.556 * size * text.chars().count() as f64;
    Span { text: text.into(), x, y, size, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

/// A raised letter on a value cell becomes a plain marker; one after the
/// number of an ordinal label ("3e quartile") is left as it reads.
#[test]
fn only_value_cells_take_the_plain_marker() {
    let ordinal = vec![span("3", 40.0, Y, SIZE), span("e", 43.6, Y + 2.1, 3.0), span(" quartile", 45.4, Y, SIZE), span("1 990", 200.0, Y, SIZE)];
    let value = vec![span("Jamaika", 40.0, Y - 10.0, SIZE), span("1 990", 200.0, Y - 10.0, SIZE), span("b", 218.2, Y - 7.9, 3.0)];
    let rows = vec![vec!["3e quartile".to_string(), "1 990".to_string()], vec!["Jamaika".to_string(), "1 990b".to_string()]];
    let hit = TableHit { start: 0, end: 1, rows, bbox: crate::models::BoundingBox::new(40.0, Y - 10.0, 230.0, Y) };
    let out = mark_value_footnotes(&[ordinal, value], vec![hit]);
    assert_eq!(out[0].rows[0][0], "3e quartile");
    assert_eq!(out[0].rows[1][1], "1 990^b");
}
