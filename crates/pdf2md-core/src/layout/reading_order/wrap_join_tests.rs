// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Geometric line-wrap joins: a body line that fills the column measure
//! continues on the next line at body leading even when that line opens on a
//! capital, while labels, headings, list items, indented paragraph starts and
//! style/size changes stay on their own lines. All text is synthetic.

use super::*;

const SIZE: f64 = 10.0;
/// Synthetic glyph width (half an em) and inter-word space (a quarter em).
const CHAR_W: f64 = SIZE * 0.5;
const SPACE_W: f64 = SIZE * 0.25;
const LEFT: f64 = 72.0;
/// Body leading: 1.2 em baseline-to-baseline.
const PITCH: f64 = SIZE * 1.2;

fn word_span(text: &str, x: f64, y: f64, size: f64, italic: bool, bold: bool) -> Span {
    let w = text.chars().count() as f64 * size * 0.5;
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance: w,
        word_advance: w,
        is_bold: bold,
        is_italic: italic,
        is_underline: false,
        is_vertical: false,
    }
}

/// Natural width of `text` at the test size.
fn natural_width(text: &str) -> f64 {
    let words: Vec<&str> = text.split_whitespace().collect();
    let ink: f64 = words.iter().map(|w| w.chars().count() as f64 * CHAR_W).sum();
    ink + SPACE_W * (words.len().saturating_sub(1)) as f64
}

/// One visual line of one span per word, starting at `x`. With `right`, the
/// word gaps are stretched so the last word ends exactly there (justified).
fn styled_line(text: &str, x: f64, y: f64, right: Option<f64>, size: f64, italic: bool) -> Vec<Span> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let scale = size / SIZE;
    let ink: f64 = words.iter().map(|w| w.chars().count() as f64 * CHAR_W * scale).sum();
    let gap = match right {
        Some(r) if words.len() > 1 => (r - x - ink) / (words.len() - 1) as f64,
        _ => SPACE_W * scale,
    };
    let mut cx = x;
    words
        .iter()
        .map(|w| {
            let s = word_span(w, cx, y, size, italic, false);
            cx += s.advance + gap;
            s
        })
        .collect()
}

fn ragged(text: &str, x: f64, y: f64) -> Vec<Span> {
    styled_line(text, x, y, None, SIZE, false)
}

fn justified(text: &str, x: f64, y: f64, right: f64) -> Vec<Span> {
    styled_line(text, x, y, Some(right), SIZE, false)
}

/// Column right edge shared by the tests' full-measure lines.
fn measure() -> f64 {
    LEFT + natural_width("the developments in the four broad categories of vulnerabilities since the end.")
}

/// A justified paragraph that sets the column's margin, placed above `top`
/// with paragraph spacing, followed by `lines`.
fn after_preamble(top: f64, lines: Vec<Vec<Span>>) -> Vec<Vec<Span>> {
    let r = measure();
    let y0 = top + 2.5 * PITCH + 3.0 * PITCH;
    let mut all: Vec<Vec<Span>> = (0..3)
        .map(|i| justified("Coastal balance walnut spring comfort jacket margin kernel", LEFT, y0 - i as f64 * PITCH, r))
        .collect();
    all.push(ragged("region tunnel.", LEFT, y0 - 3.0 * PITCH));
    all.extend(lines);
    all
}

/// Render through the default math-aware renderer and the paragraph reflow,
/// exactly as the converter does for a page without tables.
fn convert(lines: &[Vec<Span>]) -> String {
    let md = crate::layout::latex_math::render_math(lines, &[], 792.0, false, Some(612.0));
    crate::reflow::reflow_markdown(&md)
}

/// The same lines through the plain (`render_cluster`) renderer.
fn convert_plain(lines: &[Vec<Span>]) -> String {
    crate::reflow::reflow_markdown(&render_cluster(lines, Some(612.0)))
}

#[test]
fn full_measure_wrap_joins_a_capitalised_next_line() {
    let r = measure();
    let lines = after_preamble(700.0, vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities since the", LEFT, 700.0 - PITCH, r),
        ragged("April 2024 report is as follows:", LEFT, 700.0 - 2.0 * PITCH),
    ]);
    for out in [convert(&lines), convert_plain(&lines)] {
        assert!(
            out.contains("vulnerabilities since the April 2024 report is as follows:"),
            "a full-measure wrap before a capital must join: {out:?}"
        );
    }
}

#[test]
fn full_measure_sentence_end_joins_the_next_sentence_of_the_paragraph() {
    let r = measure();
    let lines = after_preamble(700.0, vec![
        justified("Glacier signal adjust circle spring circle market needle event", LEFT, 700.0, r),
        justified("prairie native meadow palace linen tablet ribbon fossil lantern pepper.", LEFT, 700.0 - PITCH, r),
        ragged("Public summit motion balance tablet.", LEFT, 700.0 - 2.0 * PITCH),
    ]);
    let out = convert(&lines);
    assert!(
        out.contains("lantern pepper. Public summit"),
        "a filled line ending a sentence continues the paragraph: {out:?}"
    );
}

#[test]
fn ragged_right_wrap_that_could_not_fit_the_next_word_joins() {
    // Ragged-right body text: the line stops 1.5 em short of the measure, but
    // the next line's first word is longer than that gap, so it was wrapped.
    let r = measure();
    let first = "the developments in the four broad categories of vulnerabilities";
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 + 3.0 * PITCH, r),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 + 2.0 * PITCH, r),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 + PITCH, r),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        ragged(first, LEFT, 700.0 - PITCH),
        ragged("Industrialization of the report is complete.", LEFT, 700.0 - 2.0 * PITCH),
    ];
    let out = convert(&lines);
    assert!(
        out.contains("vulnerabilities Industrialization of the report"),
        "the next word could not fit the line above, so the line is a wrap: {out:?}"
    );
}

#[test]
fn short_label_lines_under_body_text_stay_separate() {
    // A name/title roster under a full paragraph: the labels are far short of
    // the measure, so each is its own line.
    let r = measure();
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities since the end.", LEFT, 700.0 - PITCH, r),
        ragged("Jeremy Example", LEFT, 700.0 - 2.0 * PITCH),
        ragged("Senior Adviser", LEFT, 700.0 - 3.0 * PITCH),
        ragged("Board of Governors of the System", LEFT, 700.0 - 4.0 * PITCH),
        ragged("Washington, DC 20551", LEFT, 700.0 - 5.0 * PITCH),
    ];
    let out = convert(&lines);
    for l in ["Jeremy Example\n", "Senior Adviser\n", "Board of Governors of the System\n"] {
        assert!(out.contains(l), "label line {l:?} was joined: {out:?}");
    }
    assert!(
        !out.contains("the end. Jeremy"),
        "a label under a paragraph must not be glued to it: {out:?}"
    );
}

#[test]
fn indented_next_line_starts_a_new_paragraph() {
    let r = measure();
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities since the", LEFT, 700.0 - PITCH, r),
        ragged("Indented paragraph opens here.", LEFT + 2.0 * SIZE, 700.0 - 2.0 * PITCH),
    ];
    let out = convert(&lines);
    assert!(!out.contains("since the Indented"), "indent marks a new paragraph: {out:?}");
}

#[test]
fn extra_leading_keeps_paragraphs_apart() {
    // 1.7 em pitch: below the 2 em blank-line threshold, above body leading.
    let r = measure();
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities since the", LEFT, 700.0 - PITCH, r),
        ragged("Another paragraph opens here.", LEFT, 700.0 - PITCH - 1.7 * SIZE),
    ];
    let out = convert(&lines);
    assert!(!out.contains("since the Another"), "paragraph spacing must break: {out:?}");
}

#[test]
fn size_or_style_change_keeps_a_caption_or_note_separate() {
    let r = measure();
    let body = |y| justified("the developments in the four broad categories of vulnerabilities since the", LEFT, y, r);
    let smaller = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        body(700.0 - PITCH),
        styled_line("Source: Example data provider.", LEFT, 700.0 - PITCH - 0.9 * PITCH, None, 8.0, false),
    ];
    let out = convert(&smaller);
    assert!(!out.contains("since the Source"), "a smaller note must not join: {out:?}");

    let italic = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        body(700.0 - PITCH),
        styled_line("Note: Example italic note.", LEFT, 700.0 - 2.0 * PITCH, None, SIZE, true),
    ];
    let out = convert(&italic);
    assert!(!out.contains("since the *Note"), "an italic note must not join: {out:?}");
}

#[test]
fn heading_and_list_items_never_join_by_geometry() {
    let r = measure();
    let mut heading = justified("A Bold Section Heading Spanning The Whole Column Width Here", LEFT, 700.0, r);
    for s in &mut heading {
        s.is_bold = true;
        s.size = SIZE * 1.4;
    }
    let lines = vec![
        heading,
        justified("Body text after the heading fills the developments of the four", LEFT, 700.0 - 1.4 * PITCH, r),
        ragged("- First item of a list", LEFT, 700.0 - 2.4 * PITCH),
        ragged("- Second item of a list", LEFT, 700.0 - 3.4 * PITCH),
    ];
    let out = convert(&lines);
    assert!(!out.contains("Here Body"), "heading glued to body: {out:?}");
    assert!(!out.contains("four - First") && !out.contains("four First"), "list glued: {out:?}");
    assert!(!out.contains("list - Second") && !out.contains("list Second"), "items merged: {out:?}");
}

#[test]
fn column_streams_never_join_across_the_gutter() {
    // Left column wraps into a capital inside itself; the right column's first
    // line must still start its own paragraph.
    let lr = LEFT + natural_width("tetur adipis elitsed eiusmod tempor the");
    let left = vec![
        justified("lorem ipsum dolor sitam amet consec", LEFT, 700.0 + 2.0 * PITCH, lr),
        justified("lorem ipsum dolor sitam amet consec", LEFT, 700.0 + PITCH, lr),
        justified("lorem ipsum dolor sitam amet consec", LEFT, 700.0, lr),
        justified("tetur adipis elitsed eiusmod tempor the", LEFT, 700.0 - PITCH, lr),
        ragged("Incidunt labore.", LEFT, 700.0 - 2.0 * PITCH),
    ];
    let rx = lr + 40.0;
    let right = vec![ragged("Magna aliqua utenim.", rx, 700.0)];
    let bands = vec![ColumnBand::Columns { left, right }];
    let mut out = String::new();
    let mut prev = None;
    let mut ls = ListRunState::default();
    push_band_lines(&mut out, &bands, &mut prev, &mut ls, SIZE, Some(612.0), render_line_text);
    let reflowed = crate::reflow::reflow_markdown(&out);
    assert!(
        reflowed.contains("tempor the Incidunt labore."),
        "a wrap inside the left column must join: {reflowed:?}"
    );
    assert!(!reflowed.contains("labore. Magna"), "columns welded: {reflowed:?}");
}

#[test]
fn dot_leader_rows_never_join() {
    let r = LEFT + natural_width("Chapter One Overview of the System ........................ 57");
    let lines = vec![
        justified("Chapter One Overview of the System ........................ 57", LEFT, 700.0, r),
        justified("Evolutions and Improvements to It ......................... 61", LEFT, 700.0 - PITCH, r),
        justified("Monetary Policy and Economic Plans ........................ 64", LEFT, 700.0 - 2.0 * PITCH, r),
    ];
    let out = convert(&lines);
    assert!(!out.contains("57 Evolutions"), "TOC rows merged: {out:?}");
    assert!(!out.contains("61 Monetary"), "TOC rows merged: {out:?}");
}

#[test]
fn numbered_note_or_label_after_a_full_sentence_line_stays_separate() {
    let r = measure();
    for next in ["[4] Population is based on resident counts.", "3. Chained values are not additive here.", "Source: Example statistical agency release."] {
        let lines = vec![
            justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
            justified("the developments in the four broad categories of vulnerabilities since the end.", LEFT, 700.0 - PITCH, r),
            ragged(next, LEFT, 700.0 - 2.0 * PITCH),
        ];
        let out = convert(&lines);
        assert!(!out.contains("the end. "), "{next:?} was glued to the note above: {out:?}");
    }
}

#[test]
fn isolated_two_line_block_needs_a_trusted_measure_for_ragged_fill() {
    // An address block alone in its column: the second line is a little wider
    // than the first, by less than its own first word. With only two lines
    // there is no trustworthy measure, so the ragged-right "would not fit"
    // test must not fire; the first line is not within 1 em of the second.
    let lines = vec![
        ragged("Board of Governors Office", LEFT, 300.0),
        ragged("Washington Avenue and Main St", LEFT, 300.0 - PITCH),
    ];
    let out = convert(&lines);
    assert!(!out.contains("Office Washington"), "address lines glued: {out:?}");
}

#[test]
fn caption_title_is_not_glued_to_its_note() {
    // A figure title set in the body face (only its colour differs) fills the
    // measure; the note under it is a separate paragraph.
    let r = measure();
    let lines = vec![
        justified("Figure 4.1. Ratio of example liabilities to output remained around its", LEFT, 700.0, r),
        ragged("The striped area denotes the period of the program.", LEFT, 700.0 - PITCH),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 - 2.0 * PITCH, r),
    ];
    let out = convert(&lines);
    assert!(!out.contains("around its The striped"), "caption glued to note: {out:?}");
}

#[test]
fn larger_name_line_is_not_wrapped_into_its_smaller_title() {
    // Roster entry: a 10pt bold name with a small 8pt term year, then the
    // 8pt title lines. The wrap-point spans match, but the line above is set
    // in a larger face: it is a separate field, not a wrapped line.
    let small = |t: &str, x: f64, y: f64| styled_line(t, x, y, None, 8.0, false);
    let mut name = styled_line("Nishan Example Person,", LEFT, 300.0, None, SIZE, false);
    for s in &mut name {
        s.is_bold = true;
    }
    let after_name = name.last().map_or(LEFT, |s| s.x + s.advance) + 2.0;
    name.extend(small("2024", after_name, 300.0));
    let col = vec![
        name,
        small("Chairman of the Board, Example Safety", LEFT, 300.0 - 11.0),
        small("Incorporated, Cranberry Township, PA", LEFT, 300.0 - 22.0),
        small("Chief Executive Officer, Example Corp,", LEFT, 300.0 - 33.0),
    ];
    // One roster column of a page whose body text is 10pt.
    let bands = vec![ColumnBand::Stacks(vec![col])];
    let mut md = String::new();
    let mut ls = ListRunState::default();
    push_band_lines(&mut md, &bands, &mut None, &mut ls, SIZE, Some(612.0), render_line_text);
    let out = crate::reflow::reflow_markdown(&md);
    assert!(!out.contains("2024 Chairman"), "name line glued to its title: {out:?}");
}

#[test]
fn one_wide_outlier_line_does_not_set_the_measure() {
    // A running header set wider than the text block must not move the
    // measure: the body wrap below still fills the real column.
    let r = measure();
    let lines = vec![
        ragged("Annual Report of the Example Board", r - 60.0, 760.0 + 40.0),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities since the", LEFT, 700.0 - PITCH, r),
        ragged("Reserve Banks.", LEFT, 700.0 - 2.0 * PITCH),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 - 4.0 * PITCH, r),
    ];
    let mut wide = lines;
    wide[0] = ragged("Annual Report of the Example Board 2024", r - 40.0, 800.0);
    let out = convert(&wide);
    assert!(out.contains("since the Reserve Banks."), "outlier moved the measure: {out:?}");
}

#[test]
fn hanging_footnote_continuation_joins_its_numbered_first_line() {
    let r = measure();
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0 - PITCH, r),
        ragged("of them.", LEFT, 700.0 - 2.0 * PITCH),
        justified("12 See Example Author, Notes on the developments (Washington: Board of", LEFT, 700.0 - 4.0 * PITCH, r),
        ragged("Governors of the System, January 2024).", LEFT + SIZE, 700.0 - 5.0 * PITCH),
    ];
    let out = convert(&lines);
    assert!(out.contains("Board of Governors of the System"), "hanging note continuation split: {out:?}");
}

#[test]
fn bold_caption_title_wrap_joins() {
    let r = measure();
    let bold = |t: &str, y: f64, right: Option<f64>| {
        let mut l = styled_line(t, LEFT, y, right, SIZE, false);
        for s in &mut l {
            s.is_bold = true;
        }
        l
    };
    let lines = vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 760.0, r),
        justified("A summary of the developments in the four broad categories of", LEFT, 760.0 - PITCH, r),
        ragged("of them.", LEFT, 760.0 - 2.0 * PITCH),
        bold("Figure 1.2. An estimate of the developments in the four broad nominal", 700.0, Some(r)),
        bold("Treasury premium was near the top of its range.", 700.0 - PITCH, None),
    ];
    let out = convert(&lines);
    assert!(out.contains("broad nominal Treasury premium"), "bold caption title split: {out:?}");
}

#[test]
fn label_column_of_a_table_is_not_running_text() {
    // Row labels of a statistics table: most lines stop far short of the
    // widest ones, so the column is not prose and the ragged "next word would
    // not fit" test must not glue one label to the next.
    let labels = [
        "Gross total yield from unpaid assessments",
        "Less credit transfers in total",
        "Equals net total amount collected",
        "Number in beginning inventory",
        "Number of new accounts",
        "Number of accounts closed",
        "Balance of assessed tax and interest",
        "Amount of offers accepted here",
        "Gross total yield from unpaid assessments",
    ];
    let lines: Vec<Vec<Span>> = labels
        .iter()
        .enumerate()
        .map(|(i, t)| ragged(t, LEFT, 700.0 - i as f64 * PITCH))
        .collect();
    let out = convert(&lines);
    assert!(!out.contains("inventory Number"), "table labels glued: {out:?}");
    assert_eq!(out.lines().count(), labels.len(), "labels merged: {out:?}");
}

#[test]
fn wrap_after_an_en_or_em_dash_joins_without_a_space() {
    let r = measure();
    for (dash, tail) in [("\u{2013}", "March 1991, and later."), ("\u{2014}", "Treasury yields rose.")] {
        let first = format!("the developments in the four broad categories of vulnerabilities in 1990{dash}");
        let lines = after_preamble(700.0, vec![
            justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
            justified(&first, LEFT, 700.0 - PITCH, r),
            ragged(tail, LEFT, 700.0 - 2.0 * PITCH),
        ]);
        let out = convert(&lines);
        assert!(out.contains(&format!("1990{dash}{tail}")), "dash wrap spacing: {out:?}");
    }
}

#[test]
fn wrap_on_a_non_breaking_hyphen_is_left_to_the_dehyphenation_rule() {
    // A justified French line ending in U+2011 (`prin‑` / `cipe`) is a word
    // wrap like ASCII `-`: never glued with a space before the reflow decides.
    let r = measure();
    let lines = after_preamble(700.0, vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified("the developments in the four broad categories of vulnerabilities prin\u{2011}", LEFT, 700.0 - PITCH, r),
        ragged("cipe of the report.", LEFT, 700.0 - 2.0 * PITCH),
    ]);
    for out in [convert(&lines), convert_plain(&lines)] {
        assert!(out.contains("vulnerabilities principe of the report."), "U+2011 wrap: {out:?}");
    }
}

#[test]
fn footnote_wrap_under_a_label_column_still_joins() {
    // Short table labels (body size) above full-width 7pt footnotes share one
    // column context; the labels must not make the footnotes read as non-prose.
    let mut lines: Vec<Vec<Span>> = ["Number in beginning inventory", "Number of new accounts", "Number of accounts closed", "Ending inventory of the year", "Amount of offers accepted", "Number of seizures in the year", "Number of notices of liens"]
        .iter()
        .enumerate()
        .map(|(i, t)| ragged(t, LEFT, 700.0 - i as f64 * PITCH))
        .collect();
    let note = |t: &str, y: f64, right: Option<f64>| styled_line(t, LEFT, y, right, 7.0, false);
    let r = LEFT + 7.0 * 0.5 * "the developments in the four broad categories of vulnerabilities since the end of the year".chars().count() as f64;
    let y0 = 600.0;
    lines.push(note("Reinstated with an exemption as part of the developments in the four broad Tax", y0, Some(r)));
    lines.push(note("Relief, Unemployment Insurance Reauthorization, and Job Creation Act of 2010.", y0 - 8.4, None));
    lines.push(note("Includes the many developments in the four broad categories of vulnerabilities since", y0 - 16.8, Some(r)));
    lines.push(note("the end of the year and other amounts reported by the developments in the four broad", y0 - 25.2, Some(r)));
    lines.push(note("categories of vulnerabilities.", y0 - 33.6, None));
    let out = convert(&lines);
    assert!(out.contains("broad Tax Relief, Unemployment"), "footnote wrap split: {out:?}");
    assert!(!out.contains("inventory Number"), "labels glued: {out:?}");
}

#[path = "wrap_join_hyphen_tests.rs"]
mod hyphen_tests;
