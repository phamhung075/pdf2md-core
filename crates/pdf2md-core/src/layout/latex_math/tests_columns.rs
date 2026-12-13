// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A bar chart's value labels are not fractions. Each bar prints its value at
//! its end or inside it, so the labels form a column of numbers one bar pitch
//! apart; two of them that happen to be centred over each other pass every
//! geometric test a bar-less built-up fraction does. Geometry taken from the
//! Census P60-283 Figure 10 and UNCTAD WIR 2024 Figure I.12 labels;
//! synthetic spans only.

use super::*;

fn span(text: &str, x: f64, y: f64, size: f64, advance: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Census bar totals: 8 pt, right-aligned at each bar's end, en-dash minus.
const CENSUS_SIZE: f64 = 8.0;
const CENSUS_ADVANCE: f64 = 16.224;

fn census_column() -> Vec<Vec<Span>> {
    [("–2.8", 331.267, 357.106), ("–2.5", 334.458, 339.521), ("–2.4", 336.363, 323.522), ("–1.7", 341.498, 304.889)]
        .iter()
        .map(|&(t, x, y)| vec![span(t, x, y, CENSUS_SIZE, CENSUS_ADVANCE)])
        .collect()
}

/// UNCTAD bar values: 11 pt, left-aligned inside the bars at x = 218, the
/// country names interleaved in the stream from their own column at x = 80.
const UNCTAD_SIZE: f64 = 11.0;
const UNCTAD_NAME_SIZE: f64 = 9.6855;
const UNCTAD_X: f64 = 218.0;
const UNCTAD_NAME_X: f64 = 80.44;
const UNCTAD_ADVANCE: f64 = 10.56;

fn unctad_stream() -> Vec<Vec<Span>> {
    let value = |t: &str, y: f64| vec![span(t, UNCTAD_X, y, UNCTAD_SIZE, UNCTAD_ADVANCE)];
    let name = |t: &str, y: f64| vec![span(t, UNCTAD_NAME_X, y, UNCTAD_NAME_SIZE, 91.6)];
    vec![
        value("22", 238.6),
        name("United Arab Emirates (17)", 233.515),
        value("25", 227.600),
        value("21", 211.503),
        name("Malta (18)", 206.396),
        value("25", 200.481),
    ]
}

#[test]
fn census_bar_totals_with_en_dash_minus_are_not_a_fraction() {
    let hits = detect_stacked_fractions(&census_column());
    assert!(hits.is_empty(), "bar totals became a fraction: {hits:?}");
}

#[test]
fn bar_values_in_a_column_are_not_a_fraction() {
    let hits = detect_stacked_fractions(&unctad_stream());
    assert!(hits.is_empty(), "bar values became a fraction: {hits:?}");
}

#[test]
fn bar_values_render_as_separate_plain_values() {
    let spans: Vec<Span> = unctad_stream().into_iter().flatten().collect();
    let text = synthesize_spans_math(&spans, &[]);
    assert!(!text.contains(r"\frac"), "got {text}");
    assert!(text.contains("25\n21"), "values must stay separate lines: {text}");
}

#[test]
fn a_typographic_minus_value_is_a_map_value() {
    // "-3" under a region code is a map value; so is the en-dash or the
    // U+2212 minus a typeset document prints.
    for value in ["–3", "−3", "–2.5"] {
        assert!(is_map_label("WA", value), "WA over {value} must read as a map label");
    }
}

/// Bar-less `1` over `2`, 8 pt, 14 pt apart, at x = 150.
fn one_over_two() -> Vec<Vec<Span>> {
    vec![vec![span("1", 150.0, 715.0, 8.0, 5.0)], vec![span("2", 150.0, 701.0, 8.0, 5.0)]]
}

#[test]
fn a_fraction_over_a_prose_line_stays_a_fraction() {
    let mut stream = one_over_two();
    stream.push(vec![span("where", 150.0, 687.0, 8.0, 22.0)]);
    assert_eq!(detect_stacked_fractions(&stream).len(), 1, "1 over 2 lost its fraction");
}

#[test]
fn a_term_over_a_number_keeps_its_fraction_above_another_number() {
    // Only a stack of numbers is a value column: `x` over `2` with a `3`
    // under it stays a fraction.
    let stream = vec![
        vec![span("x", 150.0, 715.0, 8.0, 5.0)],
        vec![span("2", 150.0, 701.0, 8.0, 5.0)],
        vec![span("3", 150.0, 687.0, 8.0, 5.0)],
    ];
    let hits = detect_stacked_fractions(&stream);
    assert_eq!(hits.len(), 1, "one fraction expected: {hits:?}");
    assert_eq!(hits[0].expr.to_latex(), r"\frac{x}{2}", "x over 2 lost its fraction");
}

#[test]
fn a_number_far_below_a_fraction_does_not_make_a_column() {
    // A number two stack gaps further down is a later line, not the next
    // value of a column.
    let mut stream = one_over_two();
    stream.push(vec![span("3", 150.0, 673.0, 8.0, 5.0)]);
    assert_eq!(detect_stacked_fractions(&stream).len(), 1, "1 over 2 lost its fraction");
}

#[test]
fn a_number_in_another_column_does_not_make_a_column() {
    let mut stream = one_over_two();
    stream.push(vec![span("7", 400.0, 687.0, 8.0, 5.0)]);
    stream.insert(0, vec![span("6", 400.0, 729.0, 8.0, 5.0)]);
    assert_eq!(detect_stacked_fractions(&stream).len(), 1, "1 over 2 lost its fraction");
}

#[test]
fn a_blank_spacer_line_under_a_fraction_does_not_make_a_column() {
    // A whitespace-only glyph run renders empty, which holds no figure.
    let mut stream = one_over_two();
    stream.push(vec![span("  ", 150.0, 687.0, 8.0, 5.0)]);
    assert_eq!(detect_stacked_fractions(&stream).len(), 1, "1 over 2 lost its fraction");
}
