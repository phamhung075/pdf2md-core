// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Map labels are not fractions. A choropleth map prints each region's code
//! centred over its value ("WA" above "14", "CA" above "96.0", "WA" above
//! "$22.0"): short, same-size, tightly stacked and centred, which is every
//! geometric test a bar-less built-up fraction passes. Synthetic spans only.

use super::*;

/// Map label size (pt) and the baseline pitch between a code and its value.
const LABEL_SIZE: f64 = 7.0;
const LABEL_PITCH: f64 = 8.5;
/// Advance of one label glyph (pt).
const GLYPH: f64 = 4.0;

fn span(text: &str, centre: f64, y: f64) -> Span {
    let advance = GLYPH * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x: centre - advance / 2.0,
        y,
        size: LABEL_SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// A code centred over its value at `centre`.
fn label(code: &str, value: &str, centre: f64) -> Vec<Vec<Span>> {
    vec![vec![span(code, centre, 500.0)], vec![span(value, centre, 500.0 - LABEL_PITCH)]]
}

#[test]
fn state_code_over_value_is_not_a_barless_fraction() {
    for (code, value) in [("WA", "14"), ("CA", "96.0"), ("NY", "93.7")] {
        let stream = label(code, value, 200.0);
        let hits = detect_stacked_fractions(&stream);
        assert!(hits.is_empty(), "{code} over {value} became a fraction: {hits:?}");
    }
}

#[test]
fn currency_value_is_never_a_fraction_side() {
    // A lowercase/one-letter top line keeps the code rule out of play: only
    // the `$` in the value can reject it.
    let stream = label("x", "$22.0", 200.0);
    let hits = detect_stacked_fractions(&stream);
    assert!(hits.is_empty(), "a currency amount became a denominator: {hits:?}");
}

#[test]
fn currency_side_with_a_rule_between_is_not_a_fraction() {
    let stream = label("x", "$22.0", 200.0);
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 185.0, 215.0)];
    let hits = detect_fractions(&stream, &bars);
    assert!(hits.is_empty(), "a ruled currency amount became a denominator: {hits:?}");
}

#[test]
fn map_label_renders_as_plain_text() {
    let mut spans = Vec::new();
    for line in label("WA", "$22.0", 200.0) {
        spans.extend(line);
    }
    let text = synthesize_spans_math(&spans, &[]);
    assert_eq!(text, "WA\n$22.0", "got {text}");
}

#[test]
fn variables_and_digits_still_stack_into_a_fraction() {
    // Guard against an over-broad rule: single-letter variables and small
    // expressions remain fractions.
    for (num, den, want) in [("a", "b", r"\frac{a}{b}"), ("2x", "3", r"\frac{2x}{3}"), ("n+1", "2", r"\frac{n+1}{2}")] {
        let stream = label(num, den, 200.0);
        let hits = detect_stacked_fractions(&stream);
        assert_eq!(hits.len(), 1, "{num} over {den} lost: {hits:?}");
        assert_eq!(hits[0].expr.to_latex(), want);
    }
}

/// Bar width (pt) and its baseline for a ruled fixture built by [`label`].
const BAR_HALF_WIDTH: f64 = 12.0;

fn ruled(num: &str, den: &str) -> Vec<FractionHit> {
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 200.0 - BAR_HALF_WIDTH, 200.0 + BAR_HALF_WIDTH)];
    detect_fractions(&label(num, den, 200.0), &bars)
}

/// Fractions whose operands carry multi-capital terms: Nernst, ideal gas,
/// ANOVA, matrix products, Gibbs energy. Two capitals in a row are a map code
/// only when the other side is a plain number or amount.
const CAPITAL_OPERANDS: [(&str, &str); 7] =
    [("RT", "nF"), ("PV", "nRT"), ("SS", "df"), ("MS", "MSE"), ("AB", "CD"), ("KE", "m"), ("ΔG", "RT")];

#[test]
fn multi_capital_operands_stay_barless_fractions() {
    for (num, den) in CAPITAL_OPERANDS {
        let hits = detect_stacked_fractions(&label(num, den, 200.0));
        assert_eq!(hits.len(), 1, "{num} over {den} lost: {hits:?}");
        assert_eq!(hits[0].expr.to_latex(), format!(r"\frac{{{num}}}{{{den}}}"));
    }
}

#[test]
fn multi_capital_operands_stay_ruled_fractions() {
    for (num, den) in CAPITAL_OPERANDS {
        let hits = ruled(num, den);
        assert_eq!(hits.len(), 1, "ruled {num} over {den} lost: {hits:?}");
    }
}

#[test]
fn a_drawn_bar_keeps_a_code_over_a_number_a_fraction() {
    // The bar is the strongest evidence of math (a segment length AB/2, a
    // recipe's 1/2): the code-over-value rule is for bar-less stacks only.
    for (num, den) in [("AB", "2"), ("1", "2")] {
        let hits = ruled(num, den);
        assert_eq!(hits.len(), 1, "ruled {num} over {den} lost: {hits:?}");
    }
}

#[test]
fn ruled_capital_fraction_renders_through_span_synthesis() {
    let spans: Vec<Span> = label("RT", "nF", 200.0).into_iter().flatten().collect();
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 200.0 - BAR_HALF_WIDTH, 200.0 + BAR_HALF_WIDTH)];
    let text = synthesize_spans_math(&spans, &bars);
    assert!(text.contains(r"\frac{RT}{nF}"), "got {text}");
}

#[test]
fn code_over_marked_value_is_not_a_barless_fraction() {
    for (code, value) in [("FSM", "12"), ("GU", "8.5%"), ("PR", "-3"), ("NY", "1,204")] {
        let hits = detect_stacked_fractions(&label(code, value, 200.0));
        assert!(hits.is_empty(), "{code} over {value} became a fraction: {hits:?}");
    }
}

#[test]
fn code_over_no_data_mark_is_not_a_barless_fraction() {
    // NCES maps print "—" (not available) and "‡" (reporting standards not
    // met) in place of a value: Palau's "PW" over "—" became a fraction.
    for (code, value) in [("PW", "—"), ("GU", "‡")] {
        let hits = detect_stacked_fractions(&label(code, value, 200.0));
        assert!(hits.is_empty(), "{code} over {value} became a fraction: {hits:?}");
    }
}

#[test]
fn value_over_code_is_not_a_barless_fraction() {
    let hits = detect_stacked_fractions(&label("14", "WA", 200.0));
    assert!(hits.is_empty(), "14 over WA became a fraction: {hits:?}");
}

#[test]
fn mixed_case_term_over_a_number_stays_a_barless_fraction() {
    // Equipartition kT/2, the gas term nR/3: a capital inside a term is not
    // a region code.
    for (num, den) in [("kT", "2"), ("nR", "3")] {
        let hits = detect_stacked_fractions(&label(num, den, 200.0));
        assert_eq!(hits.len(), 1, "{num} over {den} lost: {hits:?}");
    }
}

// --- Page route: `render_math` shares both detectors with span synthesis ---

/// Page height (pt) handed to the page renderer.
const PAGE_HEIGHT: f64 = 842.0;

#[test]
fn page_route_leaves_map_labels_as_plain_lines() {
    let mut stream = label("WA", "14", 200.0);
    stream.extend(label("OR", "$20.4", 300.0).into_iter().map(|l| {
        l.into_iter().map(|s| Span { y: s.y - 4.0 * LABEL_PITCH, ..s }).collect::<Vec<_>>()
    }));
    let text = render_math(&stream, &[], PAGE_HEIGHT, false, None);
    assert!(!text.contains(r"\frac"), "page route made a map label a fraction: {text}");
    for part in ["WA", "14", "OR", "$20.4"] {
        assert!(text.contains(part), "label part {part:?} lost: {text}");
    }
}

#[test]
fn page_route_keeps_capital_fractions() {
    let barless = render_math(&label("PV", "nRT", 200.0), &[], PAGE_HEIGHT, false, None);
    assert!(barless.contains(r"$\frac{PV}{nRT}$"), "bar-less PV/nRT lost: {barless}");
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 200.0 - BAR_HALF_WIDTH, 200.0 + BAR_HALF_WIDTH)];
    let ruled = render_math(&label("RT", "nF", 200.0), &bars, PAGE_HEIGHT, false, None);
    assert!(ruled.contains(r"$\frac{RT}{nF}$"), "ruled RT/nF lost: {ruled}");
}

#[test]
fn a_row_of_chart_data_labels_is_not_a_fraction_side() {
    // A line chart prints each point's value above it; where two series meet,
    // "66" sits just above "64 64" (two labels on one baseline). Two values on
    // one side are two data points, never a numerator or a denominator.
    let num = vec![span("66", 200.0, 500.0)];
    let den = vec![span("64", 196.0, 500.0 - LABEL_PITCH), span("64", 206.0, 500.0 - LABEL_PITCH)];
    let hits = detect_stacked_fractions(&[num, den]);
    assert!(hits.is_empty(), "stacked data labels became a fraction: {hits:?}");
    let num = vec![span("55", 195.0, 500.0), span("46", 205.0, 500.0)];
    let den = vec![span("42", 195.0, 500.0 - LABEL_PITCH), span("48", 205.0, 500.0 - LABEL_PITCH)];
    let hits = detect_stacked_fractions(&[num, den]);
    assert!(hits.is_empty(), "stacked data labels became a fraction: {hits:?}");
}

#[test]
fn a_single_short_term_over_another_is_still_a_barless_fraction() {
    let stream = label("x", "2", 200.0);
    assert_eq!(detect_stacked_fractions(&stream).len(), 1, "x over 2 must stay a fraction");
}

#[test]
fn a_chart_line_under_a_data_label_is_not_a_fraction_bar() {
    // The series line of a line chart runs flat between "66" above it and
    // "64 64" below it: a drawn rule, but the side holding two values is a
    // row of data points, not a denominator.
    let num = vec![span("66", 200.0, 500.0)];
    let den = vec![span("64", 196.0, 500.0 - LABEL_PITCH), span("64", 206.0, 500.0 - LABEL_PITCH)];
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 185.0, 215.0)];
    let hits = detect_fractions(&[num, den], &bars);
    assert!(hits.is_empty(), "a chart line over data labels became a fraction bar: {hits:?}");
    // One term over the same rule is still a fraction.
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 197.0, 203.0)];
    let hits = detect_fractions(&label("x", "2", 200.0), &bars);
    assert_eq!(hits.len(), 1, "x over a rule over 2 must stay a fraction");
}

#[test]
fn a_data_label_row_over_a_chart_line_is_not_a_fraction_numerator() {
    // Two series' labels "64 64" sit above the flat series line and one label
    // under it: the row above is two data points, not a numerator.
    let num = vec![span("64", 196.0, 500.0), span("64", 206.0, 500.0)];
    let den = vec![span("66", 200.0, 500.0 - LABEL_PITCH)];
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 185.0, 215.0)];
    let hits = detect_fractions(&[num, den], &bars);
    assert!(hits.is_empty(), "data labels over a chart line became a fraction: {hits:?}");
}

/// Numerators with a spaced binary minus: ASCII hyphen, U+2212 (the typeset
/// math minus) and an en dash. The lone sign token is an operator, not a
/// printed value, so the side is one term and not a row of values.
const SPACED_MINUS_NUMERATORS: [&str; 3] = ["3 - 1", "3 − 1", "1 – 2"];

#[test]
fn a_spaced_minus_numerator_stays_a_ruled_fraction() {
    for num in SPACED_MINUS_NUMERATORS {
        let hits = ruled(num, "2");
        assert_eq!(hits.len(), 1, "{num} over a rule over 2 lost its fraction: {hits:?}");
        assert_eq!(hits[0].expr.to_latex(), format!(r"\frac{{{num}}}{{2}}"));
    }
}

#[test]
fn a_spaced_minus_numerator_stays_a_barless_fraction() {
    for num in SPACED_MINUS_NUMERATORS {
        let hits = detect_stacked_fractions(&label(num, "2", 200.0));
        assert_eq!(hits.len(), 1, "{num} over 2 lost its fraction: {hits:?}");
    }
}

#[test]
fn a_row_holding_a_no_data_mark_is_still_a_row_of_values() {
    // "64 —": a value and a "not available" mark side by side are two data
    // points, like "64 64".
    let num = vec![span("66", 200.0, 500.0)];
    let den = vec![span("64", 196.0, 500.0 - LABEL_PITCH), span("—", 206.0, 500.0 - LABEL_PITCH)];
    let hits = detect_stacked_fractions(&[num.clone(), den.clone()]);
    assert!(hits.is_empty(), "a value row with a no-data mark became a fraction: {hits:?}");
    let bars: Vec<RuleSeg> = vec![(500.0 - LABEL_PITCH / 2.0, 185.0, 215.0)];
    let hits = detect_fractions(&[num, den], &bars);
    assert!(hits.is_empty(), "a value row with a no-data mark became a fraction bar: {hits:?}");
}
