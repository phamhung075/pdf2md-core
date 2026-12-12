// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Page body-size vote: short chart data labels must not outvote the
//! running prose, while numeric tables and map labels keep their vote.

use super::*;
use super::structural_tests_common::*;

/// A prose line of about one full text-column width.
const PROSE: &str = "Differences in well-being across groups also persisted in the latest survey year";

/// A line-chart page: 40 baselines of 7pt data labels (one or a few values
/// each), an 8pt year axis, and 15 full 10pt prose lines.
fn chart_page() -> Vec<Vec<Span>> {
    let mut lines: Vec<Vec<Span>> = Vec::new();
    for i in 0..40 {
        let label = if i % 3 == 0 { "87 87 87".to_string() } else { format!("{}", 40 + i) };
        lines.push(one_span_line(&label, 7.0, false));
    }
    lines.push(one_span_line("2013 2014 2015 2016 2017 2018 2019 2020 2021 2022 2023 2024", 8.0, false));
    for _ in 0..15 {
        lines.push(one_span_line(PROSE, BODY, false));
    }
    lines
}

#[test]
fn chart_data_labels_do_not_become_the_body_size() {
    let body = body_size_for(&chart_page());
    assert!((body - BODY).abs() < 0.5, "body must be the 10pt prose, not the 7pt labels: got {body}");
    assert_eq!(detect_heading_level(&one_span_line(PROSE, BODY, false), body), None);
    // A 14pt section title is an H2 against the prose, not an H1.
    assert_eq!(detect_heading_level(&one_span_line("Promotions and New Jobs", 14.0, true), body), Some(2));
}

#[test]
fn numeric_table_rows_keep_their_vote() {
    // A table of figures has no words in its rows either, and small counts
    // make each row as short as a chart label, but a row carries a figure per
    // column: it is the page's body, not a run of chart labels, so a
    // three-line 9pt note under it does not take over the body size.
    let row = "13 8 0 14 11 1 13 8 0";
    let mut lines: Vec<Vec<Span>> = (0..20).map(|_| one_span_line(row, 7.0, false)).collect();
    for _ in 0..3 {
        lines.push(one_span_line("Note: figures are in millions of dollars and may not add", 9.0, false));
    }
    let body = body_size_for(&lines);
    assert!((body - 7.0).abs() < 0.5, "body must be the 7pt table rows, not the note: got {body}");
}

#[test]
fn a_title_and_short_note_over_figures_do_not_become_the_body() {
    // Thirty short figures and a table title over a two-line note: too few
    // worded lines to be running text, so the figures stay the body and the
    // title stays a heading.
    let mut lines: Vec<Vec<Span>> = (0..30).map(|i| one_span_line(&format!("{}.{}", 100 + i, i % 10), 7.0, false)).collect();
    lines.push(one_span_line("Table 4. Receipts by source", 10.0, true));
    lines.push(one_span_line("Source: synthetic agency records", 8.0, false));
    lines.push(one_span_line("Note: figures may not add", 8.0, false));
    let body = body_size_for(&lines);
    assert!((body - 7.0).abs() < 0.5, "got {body}");
    assert!(detect_heading_level(&one_span_line("Table 4. Receipts by source", 10.0, true), body).is_some());
}

#[test]
fn large_map_value_labels_are_not_graded_against_the_caption() {
    // A page holding two maps: eighteen 14pt value labels (`15%`) and, as its
    // only words, a running header and two 9pt figure titles. The labels may
    // raise the body above the captions; they must not become headings.
    let mut lines: Vec<Vec<Span>> = (0..18).map(|i| one_span_line(&format!("{}%", 5 + i), 14.0, false)).collect();
    lines.push(one_span_line("68 Economic Well-Being of Households", 9.0, false));
    lines.push(one_span_line("Figure 32. Financially affected by natural disaster", 9.0, true));
    lines.push(one_span_line("Figure 33. Share with no homeowners insurance", 9.0, true));
    let body = body_size_for(&lines);
    assert!((body - 14.0).abs() < 0.5, "got {body}");
    assert_eq!(detect_heading_level(&one_span_line("15%", 14.0, false), body), None);
}

#[test]
fn a_page_number_label_does_not_shift_the_body_within_its_class() {
    // A table page: 6.24pt rows with stub words, a 6pt page number (one size
    // class with the rows; the class's anchor is its smallest member) and
    // 8.04pt section titles. The page number is a figure with no word, but
    // dropping it from the vote must not nudge the body up inside the same
    // class and push the titles under the H2 bar.
    let mut lines: Vec<Vec<Span>> = (0..20).map(|_| one_span_line("Manufacturing 13 8 0 14 11 1", 6.24, false)).collect();
    lines.push(one_span_line("2", 6.0, false));
    let body = body_size_for(&lines);
    assert!((body - 6.0).abs() < 0.01, "got {body}");
    assert_eq!(detect_heading_level(&one_span_line("1. Business Conditions (Continued)", 8.04, false), body), Some(2));
}

#[test]
fn glyph_split_figures_count_as_one_label_each() {
    // Producers draw one figure as several abutting glyph runs (`7`|`3`); two
    // labels on one baseline are two tokens, not four, so the line is still a
    // run of chart labels.
    let label = |x: f64, a: &str, b: &str| vec![word(a, x, 7.0, false), word(b, x + a.len() as f64 * 4.2, 7.0, false)];
    let mut lines: Vec<Vec<Span>> = Vec::new();
    for _ in 0..40 {
        let mut l = label(100.0, "7", "3");
        l.extend(label(140.0, "7", "4"));
        lines.push(l);
    }
    for _ in 0..15 {
        lines.push(one_span_line(PROSE, BODY, false));
    }
    let body = body_size_for(&lines);
    assert!((body - BODY).abs() < 0.5, "got {body}");
}

#[test]
fn an_explicit_space_run_separates_figures_however_tight() {
    // A table row drawn figure by figure, each run carrying its own space
    // glyph (`1 `,`2 `,...) or followed by a space run (`3`,` `), with the next
    // figure tighter than an inter-word gap: the space is a token boundary
    // however close the next run starts, so the row keeps its figure per
    // column and stays the page's body.
    let row = || {
        let mut l = Vec::new();
        let mut x = 100.0;
        for d in ["1 ", "2 ", "3 "] {
            l.push(word(d, x, 7.0, false));
            x += 8.4 + 0.5;
        }
        for d in ["4", "5", "6"] {
            l.push(word(d, x, 7.0, false));
            l.push(word(" ", x + 4.2, 7.0, false));
            x += 5.0;
        }
        l
    };
    let mut lines: Vec<Vec<Span>> = (0..20).map(|_| row()).collect();
    for _ in 0..3 {
        lines.push(one_span_line("Note: figures are in millions of dollars and may not add", 9.0, false));
    }
    let body = body_size_for(&lines);
    assert!((body - 7.0).abs() < 0.5, "body must be the 7pt table rows, not the note: got {body}");
}

#[test]
fn block_list_agrees_with_markdown_on_a_chart_page() {
    let mut lines = chart_page();
    for (i, l) in lines.iter_mut().enumerate() {
        for s in l.iter_mut() {
            s.y = 760.0 - i as f64 * 12.0;
        }
    }
    let blocks = build_doc_blocks(&lines, 792.0, Some(612.0));
    let graded: Vec<&str> =
        blocks.iter().filter(|b| b.kind == "heading" || b.kind == "title").map(|b| b.text.as_str()).collect();
    assert!(graded.iter().all(|t| !t.contains("Differences")), "prose graded as a heading: {graded:?}");
}
