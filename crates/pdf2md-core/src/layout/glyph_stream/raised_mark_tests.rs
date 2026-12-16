// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Lines of a page whose runs open with a raised mark.

use super::page_geometry::baseline_of;
use super::*;

fn span(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = 0.5 * size * text.chars().count() as f64;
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

/// Two columns whose baselines differ by as much as a mark is raised: the mark
/// stays on the line it is raised over.
#[test]
fn a_raised_mark_stays_on_its_line_beside_another_column() {
    let spans = [
        span("from R", 27.0, 162.2, 10.0),
        span("\u{22C6}", 57.0, 165.8, 7.0),
        span(" to the rim", 61.0, 162.2, 10.0),
        span("speed l", 294.0, 158.6, 10.0),
        span("\u{22C6}", 329.0, 162.2, 7.0),
        span(" of the flow", 333.0, 158.6, 10.0),
    ];
    let lines = build_lines(&spans);
    let holding = |text: &str| lines.iter().position(|l| l.iter().any(|s| s.text == text));
    assert_eq!(holding("from R"), holding(" to the rim"));
    assert_eq!(holding("speed l"), holding(" of the flow"));
    let marks: Vec<usize> = (0..lines.len()).flat_map(|i| lines[i].iter().filter(|s| s.size < 8.0).map(move |_| i)).collect();
    assert_eq!(marks, [holding("from R").unwrap(), holding("speed l").unwrap()]);
}

/// Which line each text of `spans` is on, top to bottom.
fn line_of(spans: &[Span], text: &str) -> Option<usize> {
    build_lines(spans).iter().position(|l| l.iter().any(|s| s.text == text))
}

/// A mark with nothing but a blank behind it, over a head set between two lines
/// of its neighbour: the blank is no text to take a baseline from.
#[test]
fn a_blank_gives_no_baseline() {
    assert_eq!(baseline_of(&[span("1", 152.0, 515.0, 5.0), span(" ", 155.0, 511.0, 8.0)]), (515.0, 5.0));
    assert_eq!(baseline_of(&[span("1", 152.0, 515.0, 5.0), span("rain", 155.0, 511.0, 8.0)]), (511.0, 8.0));
}

/// Small print that runs on into larger text is no mark.
#[test]
fn small_print_before_larger_text_keeps_its_own_line() {
    let note = [span("estimates from samples", 50.0, 703.0, 7.0), span("Returns", 160.0, 700.0, 10.0)];
    assert_eq!(baseline_of(&note), (703.0, 7.0));
    // Nor is small text on the line or below it.
    assert_eq!(baseline_of(&[span("i", 50.0, 698.0, 7.0), span("Returns", 54.0, 700.0, 10.0)]), (698.0, 7.0));
}

/// A footnote number drawn before the sentence it stands in.
#[test]
fn a_sentence_behind_a_footnote_number_stays_on_its_line() {
    let spans = [
        span("in 2031.", 27.0, 162.2, 10.0),
        span("24", 67.0, 165.8, 7.0),
        span(" Incomes rose", 74.0, 162.2, 10.0),
        span("a", 294.0, 162.1, 7.0),
        span("between towns", 300.0, 158.6, 10.0),
    ];
    assert_eq!(line_of(&spans, "in 2031."), line_of(&spans, " Incomes rose"));
    assert_eq!(line_of(&spans, "24"), line_of(&spans, "in 2031."));
}
