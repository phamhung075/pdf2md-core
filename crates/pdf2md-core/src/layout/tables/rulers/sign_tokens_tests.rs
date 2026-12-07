// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Sign glyphs and missing-value dashes in table rows: a dash set apart in its
//! own column is a placeholder cell, never the sign of the next column's value,
//! and a real negative is never split. Synthetic geometry only.

use super::tests_common::*;
use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 9.0;
/// Helvetica advances in em: a digit, a period, a hyphen-minus, an en dash.
const DIGIT_EM: f64 = 0.556;
const PERIOD_EM: f64 = 0.278;
const HYPHEN_EM: f64 = 0.333;
const EN_DASH_EM: f64 = 0.556;
/// Value column pitch and the right padding inside a column, in em.
const COLUMN_EM: f64 = 4.0;
const PAD_EM: f64 = 0.3;
/// Right alignment edge of the first value column.
const FIRST_RIGHT: f64 = 240.0;
const Y: f64 = 500.0;

fn advance(text: &str) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            '.' | ',' => PERIOD_EM,
            '-' => HYPHEN_EM,
            '\u{2013}' | '\u{2212}' => EN_DASH_EM,
            _ => DIGIT_EM,
        })
        .sum();
    em * SIZE
}

/// `text` right-aligned in value column `c`.
fn cell(text: &str, c: usize) -> Span {
    let right = FIRST_RIGHT + c as f64 * COLUMN_EM * SIZE - PAD_EM * SIZE;
    let adv = advance(text);
    sz(text, right - adv, Y, adv, SIZE)
}

fn texts(line: &[Span]) -> Vec<String> {
    line_words(line).into_iter().map(|w| w.text).collect()
}

/// "- 503.9": a placeholder dash right-aligned in its own column just left of
/// the last column's value stays its own token; the value keeps no sign.
#[test]
fn placeholder_dash_before_last_value_is_not_a_sign() {
    for dash in ["-", "\u{2013}", "\u{2212}"] {
        let line = vec![cell("95.4", 0), cell(dash, 1), cell("503.9", 2)];
        assert_eq!(texts(&line), ["95.4", dash, "503.9"], "dash {dash:?} fused into the next value");
    }
}

/// A sign drawn as its own run a few points left of the row's final amount
/// is still that amount's sign.
#[test]
fn sign_run_a_few_points_left_of_last_value_joins_it() {
    for sign in ["-", "\u{2212}", "\u{2013}"] {
        let value = cell("93.0", 1);
        let adv = advance(sign);
        let sign_run = sz(sign, value.x - 0.4 * SIZE - adv, Y, adv, SIZE);
        let line = vec![cell("12.5", 0), sign_run, value];
        let expected = format!("{sign}93.0");
        assert_eq!(texts(&line), ["12.5", expected.as_str()], "sign {sign:?} was split from its value");
    }
}

/// A negative drawn in one run, or as a sign glyph abutting its digits,
/// stays one token: never "-" + "503.9".
#[test]
fn real_negatives_are_never_split() {
    for v in ["-503.9", "\u{2212}5.4", "\u{2013}233,617"] {
        assert_eq!(texts(&[cell("1.0", 0), cell(v, 2)]), ["1.0", v]);
        let sign: String = v.chars().take(1).collect();
        let digits: String = v.chars().skip(1).collect();
        let d = cell(&digits, 2);
        let adv = advance(&sign);
        let line = vec![cell("1.0", 0), sz(&sign, d.x - adv, Y, adv, SIZE), d];
        assert_eq!(texts(&line), ["1.0", v], "abutting sign glyph split from {v:?}");
    }
}

/// A range at the end of a row ("10 - 12", "2023 – 2024") is two numbers and
/// a separator, not a number and a negative.
#[test]
fn range_separator_is_not_a_sign() {
    for dash in ["-", "\u{2013}"] {
        let space = 0.25 * SIZE;
        let a = sz("10", 100.0, Y, advance("10"), SIZE);
        let d = sz(dash, a.x + a.advance + space, Y, advance(dash), SIZE);
        let b = sz("12", d.x + d.advance + space, Y, advance("12"), SIZE);
        assert_eq!(texts(&[a, d, b]), ["10", dash, "12"], "range with {dash:?} read as a negative");
    }
}

/// A word-spaced dash after a label ("Outlook – 2025", "Fiscal year - 2024")
/// is prose punctuation, not the sign of the trailing number.
#[test]
fn label_dash_before_trailing_number_is_not_a_sign() {
    for dash in ["-", "\u{2013}"] {
        let space = 0.25 * SIZE;
        let a = sz("Outlook", 100.0, Y, advance("Outlook"), SIZE);
        let d = sz(dash, a.x + a.advance + space, Y, advance(dash), SIZE);
        let b = sz("2025", d.x + d.advance + space, Y, advance("2025"), SIZE);
        assert_eq!(texts(&[a, d, b]), ["Outlook", dash, "2025"], "label {dash:?} read as a negative year");
    }
}

/// A placeholder dash right-aligned in its column, followed by a value wide
/// enough to leave less than a column gutter of whitespace, is still a cell.
#[test]
fn placeholder_dash_before_wide_value_is_not_a_sign() {
    for dash in ["-", "\u{2013}", "\u{2212}"] {
        let line = vec![cell("95.4", 0), cell(dash, 1), cell("1,069.2", 2)];
        assert_eq!(texts(&line), ["95.4", dash, "1,069.2"], "dash {dash:?} fused into a wide value");
    }
}

/// After a row label (no value before it), a sign run set up to a column
/// gutter left of the amount is that amount's sign: the payslip deduction
/// shape "revenu   -  93" that `merge_sign_tokens` was written for.
#[test]
fn sign_after_label_within_a_gutter_joins_the_amount() {
    let value = cell("93,00", 1);
    let sign = sz("-", value.x - 0.9 * SIZE - advance("-"), Y, advance("-"), SIZE);
    let label = sz("revenu", 100.0, Y, advance("revenu"), SIZE);
    assert_eq!(texts(&[label, sign, value]), ["revenu", "-93,00"]);
}
