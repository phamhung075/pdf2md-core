// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the header rows read above a dot-leader table. Synthetic
//! text only.

use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 8.0;
/// Glyph advance in em.
const GLYPH_EM: f64 = 0.5;
/// Distance between two baselines.
const LINE_PITCH: f64 = 12.0;
/// Baseline of the data row (the lowest line).
const DATA_Y: f64 = 600.0;
/// Left and right edge of the two value columns.
const COLS: [(f64, f64); 2] = [(200.0, 240.0), (260.0, 300.0)];

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = GLYPH_EM * SIZE * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn cols() -> Vec<ValueColumn> {
    COLS.iter().map(|&(x0, x1)| ValueColumn { x0, x1 }).collect()
}

/// A line holding one label per value column, each set inside its column.
fn per_column(texts: [&str; 2], y: f64) -> Vec<Span> {
    COLS.iter().zip(texts).map(|(&(x0, _), t)| span(t, x0 + 4.0, y)).collect()
}

/// `top` over a "(1) (2)" column-number row over one data row; the header
/// rows read above the data row, as their per-column labels.
fn header_over_numbers(top: [&str; 2]) -> Vec<Vec<String>> {
    let lines = vec![
        per_column(top, DATA_Y + 2.0 * LINE_PITCH),
        per_column(["(1)", "(2)"], DATA_Y + LINE_PITCH),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    leader_header_rows(&lines, 2, &cols()).into_iter().map(|(_, row)| row[1..].to_vec()).collect()
}

/// A per-column row of years or words above the column-number row is part of
/// the header.
#[test]
fn year_or_word_row_above_column_numbers_is_a_header_row() {
    for top in [["2024", "2025"], ["Total", "Other"]] {
        let rows = header_over_numbers(top);
        assert_eq!(rows, [top.map(String::from).to_vec(), vec!["(1)".to_string(), "(2)".to_string()]], "{top:?}");
    }
}

/// A row of figures above the column-number row (the last row of a table
/// above) stops the header.
#[test]
fn figure_row_above_column_numbers_is_not_a_header_row() {
    let rows = header_over_numbers(["12.5", "13.0"]);
    assert_eq!(rows, [vec!["(1)".to_string(), "(2)".to_string()]]);
}

/// A stub-column label line ("Kind of Business", set vertically centred in
/// the header band, nothing over the value columns) between header lines
/// stays in the header, with every header line above it: a four-line header
/// over a ruled statistical table.
#[test]
fn stub_label_line_inside_a_header_band_is_a_header_row() {
    let centred = |t: &str, y: f64| vec![span(t, 0.5 * (COLS[0].0 + COLS[1].1) - 0.5 * GLYPH_EM * SIZE * t.len() as f64, y)];
    let y = |k: f64| DATA_Y + k * LINE_PITCH;
    let lines = vec![
        centred("Adjusted", y(5.0)),
        per_column(["2026", "2025"], y(4.0)),
        vec![span("Kind of Business", 40.0, y(3.0))],
        per_column(["Oct.", "Sep."], y(2.0)),
        per_column(["(a)", "(p)"], y(1.0)),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    let rows: Vec<(usize, Vec<String>)> = leader_header_rows(&lines, 5, &cols());
    let texts: Vec<Vec<&str>> = rows.iter().map(|(_, r)| r.iter().map(String::as_str).collect()).collect();
    assert_eq!(
        texts,
        [
            vec!["", "Adjusted", ""],
            vec!["", "2026", "2025"],
            vec!["Kind of Business", "", ""],
            vec!["", "Oct.", "Sep."],
            vec!["", "(a)", "(p)"],
        ]
    );
}

/// Guard: a label-only line with no header line above it (a caption or a
/// note over the table) is not a header row.
#[test]
fn stub_label_line_without_a_header_above_is_not_a_header_row() {
    let lines = vec![
        vec![span("Kind of Business", 40.0, DATA_Y + 2.0 * LINE_PITCH)],
        per_column(["Oct.", "Sep."], DATA_Y + LINE_PITCH),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    let rows = leader_header_rows(&lines, 2, &cols());
    assert_eq!(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1]);
}

/// The data row and the column-number row under `above` (top to bottom):
/// the line indices read as header rows.
fn header_indices(above: Vec<Vec<Span>>) -> Vec<usize> {
    let mut lines = above;
    let n = lines.len() as f64;
    for (k, l) in lines.iter_mut().enumerate() {
        for s in l.iter_mut() {
            s.y = DATA_Y + (n + 1.0 - k as f64) * LINE_PITCH;
        }
    }
    lines.push(per_column(["(a)", "(p)"], DATA_Y + LINE_PITCH));
    lines.push(vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)]);
    let first = lines.len() - 1;
    leader_header_rows(&lines, first, &cols()).into_iter().map(|(i, _)| i).collect()
}

/// Guard: without a stub-column label line in the band, at most three header
/// lines sit over the value columns; a fourth line above them is text over
/// the table, not header.
#[test]
fn a_fourth_header_line_without_a_stub_line_is_not_header() {
    let rows = header_indices(vec![per_column(["Total", "Other"], 0.0), per_column(["2026", "2025"], 0.0), per_column(["Oct.", "Sep."], 0.0)]);
    assert_eq!(rows, [1, 2, 3]);
}

/// Guard: two stub-column label lines in a row are not one header band; the
/// header ends below them.
#[test]
fn two_stub_label_lines_end_the_header() {
    let stub = |t: &str| vec![span(t, 40.0, 0.0)];
    let rows = header_indices(vec![per_column(["2026", "2025"], 0.0), stub("Kind of"), stub("Business"), per_column(["Oct.", "Sep."], 0.0)]);
    assert_eq!(rows, [3, 4]);
}

/// Guard: a label-only line directly above the body (a section label or the
/// first row's own label) is not a stub line, even under a header line.
#[test]
fn a_label_line_directly_above_the_body_is_not_a_stub_line() {
    let lines = vec![
        per_column(["Oct.", "Sep."], DATA_Y + 2.0 * LINE_PITCH),
        vec![span("Retail sales:", 40.0, DATA_Y + LINE_PITCH)],
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    assert!(leader_header_rows(&lines, 2, &cols()).is_empty());
}

/// Guard: a label-column line between header lines that carries a leader,
/// holds more words than a header cell, or runs into the value area is not a
/// stub line; the header ends below it.
#[test]
fn a_leader_long_or_wide_label_line_is_not_a_stub_line() {
    for (text, x) in [("Sales..........", 40.0), ("a b c d e f", 40.0), ("Kind of Business", 150.0)] {
        let rows = header_indices(vec![per_column(["2026", "2025"], 0.0), vec![span(text, x, 0.0)], per_column(["Oct.", "Sep."], 0.0)]);
        assert_eq!(rows, [2, 3], "{text:?} at {x}");
    }
}

/// Raised marks the line builder put on a visual line of their own above
/// the column labels (`r` / `p` on `Q2`, `Aug`, set at the labels' size) are
/// read with those labels: one header row, each mark glued to its label as
/// the cell builders glue a mark on the label's own line, starting at the
/// marks' line so they are not left above the table.
#[test]
fn a_mark_line_over_column_labels_joins_their_row() {
    let label_y = DATA_Y + LINE_PITCH;
    let labels = per_column(["Q2", "Aug"], label_y);
    let rise = 0.6 * SIZE;
    let marks = vec![span("r", labels[0].x + labels[0].advance, label_y + rise), span("p", labels[1].x + labels[1].advance, label_y + rise)];
    let lines = vec![marks, labels, vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)]];
    let rows = leader_header_rows(&lines, 2, &cols());
    assert_eq!(rows, [(0, vec![String::new(), "Q2r".to_string(), "Augp".to_string()])]);
}

/// Edges of four value columns, for spanner placement.
const WIDE_COLS: [(f64, f64); 4] = [(200.0, 240.0), (260.0, 300.0), (320.0, 360.0), (380.0, 420.0)];
/// A rule under a spanner label sits this far below its baseline.
const SPANNER_RULE_DROP: f64 = 1.2;

fn wide_cols() -> Vec<ValueColumn> {
    WIDE_COLS.iter().map(|&(x0, x1)| ValueColumn { x0, x1 }).collect()
}

/// `text` centred over the span `x0..x1`.
fn centred_over(text: &str, x0: f64, x1: f64, y: f64) -> Span {
    span(text, 0.5 * (x0 + x1) - 0.5 * GLYPH_EM * SIZE * text.chars().count() as f64, y)
}

/// Spanner labels over some of the columns only ("2025" over the second
/// column, "2026" over the last two; the first column has none), each over a
/// rule, above a per-column row and a data row: the header rows read with
/// `rules`.
fn partial_spanners(rules: impl Fn(f64) -> Vec<(f64, f64, f64)>) -> Vec<Vec<String>> {
    let top = DATA_Y + 2.0 * LINE_PITCH;
    let spanners = vec![centred_over("2025", 260.0, 300.0, top), centred_over("2026", 320.0, 420.0, top)];
    let columns: Vec<Span> = WIDE_COLS.iter().zip(["2024", "Q4", "Q1", "Q2"]).map(|(&(x0, _), t)| span(t, x0 + 4.0, DATA_Y + LINE_PITCH)).collect();
    let data: Vec<Span> = std::iter::once(span("Alpha", 40.0, DATA_Y)).chain(WIDE_COLS.iter().map(|&(x0, _)| span("10.5", x0 + 10.0, DATA_Y))).collect();
    let lines = vec![spanners, columns, data];
    ruled_leader_header_rows(&lines, 2, &wide_cols(), &rules(top - SPANNER_RULE_DROP)).into_iter().map(|(_, r)| r).collect()
}

/// A spanner label set over a drawn rule spans the columns under that rule:
/// it sits in the first of them, not in the first column of the table.
#[test]
fn a_spanner_over_a_rule_sits_at_the_first_column_under_the_rule() {
    let rows = partial_spanners(|y| vec![(y, 260.0, 300.0), (y, 320.0, 420.0)]);
    assert_eq!(rows[0], ["", "", "2025", "2026", ""]);
    assert_eq!(rows[1], ["", "2024", "Q4", "Q1", "Q2"]);
}

/// Guard: one rule under both labels says nothing about either span; the
/// labels are placed as without rules.
#[test]
fn a_rule_shared_by_spanner_labels_does_not_place_them() {
    let shared = partial_spanners(|y| vec![(y, 250.0, 420.0)]);
    assert_eq!(shared, partial_spanners(|_| Vec::new()));
}

/// Guard: the rules of a ruled grid row (one rule per cell, end to end) are
/// cell borders, not the rules of the labels above them; the labels are
/// placed as without rules.
#[test]
fn rules_broken_at_cell_edges_do_not_place_spanners() {
    let top = DATA_Y + 2.0 * LINE_PITCH;
    let labels = vec![centred_over("2025", 260.0, 360.0, top), centred_over("2026", 380.0, 420.0, top)];
    let columns: Vec<Span> = WIDE_COLS.iter().zip(["2024", "Q4", "Q1", "Q2"]).map(|(&(x0, _), t)| span(t, x0 + 4.0, DATA_Y + LINE_PITCH)).collect();
    let data: Vec<Span> = std::iter::once(span("Alpha", 40.0, DATA_Y)).chain(WIDE_COLS.iter().map(|&(x0, _)| span("10.5", x0 + 10.0, DATA_Y))).collect();
    let lines = vec![labels, columns, data];
    let y = top - SPANNER_RULE_DROP;
    let grid_row = [(y, 195.0, 255.0), (y, 255.0, 365.0), (y, 365.0, 425.0)];
    let ruled = ruled_leader_header_rows(&lines, 2, &wide_cols(), &grid_row);
    assert_eq!(ruled, ruled_leader_header_rows(&lines, 2, &wide_cols(), &[]));
}

/// Guard: a rule shorter than the label over it (a cell border under part
/// of a wide label) is not that label's rule.
#[test]
fn a_rule_under_part_of_a_label_does_not_place_it() {
    let short = |y: f64| vec![(y, 276.0, 300.0), (y, 320.0, 420.0)];
    assert_eq!(partial_spanners(short), partial_spanners(|_| Vec::new()));
}

/// Guard: a lone label over a rule across every column (the header's own
/// rule under a band label) is placed as without rules.
#[test]
fn a_rule_across_every_column_does_not_place_a_lone_label() {
    let top = DATA_Y + 2.0 * LINE_PITCH;
    let band = vec![centred_over("Current prices", 300.0, 420.0, top)];
    let columns: Vec<Span> = WIDE_COLS.iter().zip(["1", "2", "3", "4"]).map(|(&(x0, _), t)| span(t, x0 + 4.0, DATA_Y + LINE_PITCH)).collect();
    let data: Vec<Span> = std::iter::once(span("Alpha", 40.0, DATA_Y)).chain(WIDE_COLS.iter().map(|&(x0, _)| span("10.5", x0 + 10.0, DATA_Y))).collect();
    let lines = vec![band, columns, data];
    let ruled = ruled_leader_header_rows(&lines, 2, &wide_cols(), &[(top - SPANNER_RULE_DROP, 190.0, 430.0)]);
    assert_eq!(ruled, ruled_leader_header_rows(&lines, 2, &wide_cols(), &[]));
}

/// Guard: a rule above the labels' baseline (a rule over the header, or one
/// struck through the labels) is not a rule under them.
#[test]
fn a_rule_above_the_labels_does_not_place_them() {
    let above = |y: f64| vec![(y + 2.0 * SPANNER_RULE_DROP, 260.0, 300.0), (y + 2.0 * SPANNER_RULE_DROP, 320.0, 420.0)];
    assert_eq!(partial_spanners(above), partial_spanners(|_| Vec::new()));
}

/// Guard: a rule more than an em below the labels (the rule under the
/// column-label row, not under the spanners) is not their rule; they are
/// placed as without rules.
#[test]
fn a_rule_far_below_the_labels_does_not_place_them() {
    let below = |y: f64| vec![(y - 1.5 * SIZE, 260.0, 300.0), (y - 1.5 * SIZE, 320.0, 420.0)];
    assert_eq!(partial_spanners(below), partial_spanners(|_| Vec::new()));
}

/// Guard: a mark raised on a word inside a header cell (`r` on `Q2` of
/// `Q2 end`) does not belong at the cell's end; the mark line is not glued.
#[test]
fn a_mark_on_a_word_inside_a_cell_is_not_glued() {
    let label_y = DATA_Y + LINE_PITCH;
    let q2 = span("Q2", COLS[0].0 + 4.0, label_y);
    let end = span("end", q2.x + q2.advance + 0.5 * SIZE, label_y);
    let mark = span("r", q2.x + q2.advance, label_y + 0.6 * SIZE);
    let row = [String::new(), "Q2 end".to_string(), String::new()];
    assert_eq!(with_marks_glued(&[mark], &[q2, end], &row, &cols()), None);
}

/// Guard: a marked label-column line with no header line above it (a
/// caption `Notes` with its raised note on a line of its own) is not a
/// header row; the mark does not make it one.
#[test]
fn marks_over_a_stub_line_without_a_header_above_do_not_keep_it() {
    let stub_y = DATA_Y + 2.0 * LINE_PITCH;
    let stub = span("Notes", 40.0, stub_y);
    let mark = span("3", stub.x + stub.advance, stub_y + 0.6 * SIZE);
    let lines = vec![
        vec![mark],
        vec![stub],
        per_column(["Oct.", "Sep."], DATA_Y + LINE_PITCH),
        vec![span("Alpha", 40.0, DATA_Y), span("10.5", 210.0, DATA_Y), span("20.5", 270.0, DATA_Y)],
    ];
    let rows = leader_header_rows(&lines, 3, &cols());
    assert_eq!(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [2]);
}
