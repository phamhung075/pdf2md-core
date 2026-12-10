// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header attachment: a header row left above a table whose first row is data
//! is put back as the table's header row(s); anything else is left alone.

use super::*;
use crate::models::BoundingBox;

/// Average glyph advance used to size synthetic words (em fraction).
const GLYPH_EM: f64 = 0.55;

fn word(text: &str, x: f64, y: f64, size: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance: GLYPH_EM * size * text.chars().count() as f64,
        word_advance: GLYPH_EM * size * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// A line of cells, each `(text, x)`; a right-aligned cell passes its right
/// edge as a negative x.
fn line(cells: &[(&str, f64)], y: f64, size: f64) -> Vec<Span> {
    cells
        .iter()
        .map(|&(t, x)| {
            let w = GLYPH_EM * size * t.chars().count() as f64;
            word(t, if x < 0.0 { -x - w } else { x }, y, size)
        })
        .collect()
}

/// `label | value…` rows: label left at `x0`, values right-aligned at `edges`.
fn data_table(rows: &[(&str, Vec<&str>)], x0: f64, edges: &[f64], top: f64, pitch: f64, size: f64) -> Vec<Vec<Span>> {
    rows.iter()
        .enumerate()
        .map(|(r, (label, vals))| {
            let mut cells = vec![(*label, x0)];
            cells.extend(vals.iter().zip(edges).map(|(v, e)| (*v, -*e)));
            line(&cells, top - r as f64 * pitch, size)
        })
        .collect()
}

fn hit_over(lines: &[Vec<Span>], start: usize, end: usize) -> TableHit {
    let rows: Vec<Vec<String>> = lines[start..=end]
        .iter()
        .map(|l| l.iter().map(|s| s.text.clone()).collect())
        .collect();
    let xs = lines[start..=end].iter().flatten();
    let x0 = xs.clone().map(|s| s.x).fold(f64::INFINITY, f64::min);
    let x1 = xs.map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max);
    TableHit { start, end, rows, bbox: BoundingBox::new(x0, lines[end][0].y, x1, lines[start][0].y) }
}

const BODY: [(&str, [&str; 3]); 3] = [
    ("Salmon Orbit", ["785.24", "158.94", "742,302.94"]),
    ("Socket Violet", ["156,000.08", "620.08", "-10,000.40"]),
    ("Simple Figure", ["99,000.45", "22,008.54", "368.68"]),
];

fn body(ncols: usize) -> Vec<(&'static str, Vec<&'static str>)> {
    BODY.iter().map(|(l, v)| (*l, v[..ncols].to_vec())).collect()
}

#[test]
fn left_aligned_header_over_right_aligned_values_is_attached() {
    // Varied geometry: (font size, row pitch, column width, value columns).
    for (size, pitch, width, ncols) in [(10.0, 17.0, 82.0, 3), (9.0, 14.0, 70.0, 2), (12.0, 20.0, 96.0, 3)] {
        let edges: Vec<f64> = (1..=ncols).map(|c| 200.0 + c as f64 * width - 4.0).collect();
        let mut header = vec![("Export", 76.0)];
        let names = ["Direct", "Signal", "Balance"];
        header.extend((0..ncols).map(|c| (names[c], 200.0 + c as f64 * width + 4.0)));
        let top = 700.0;
        let mut lines = vec![line(&[("Intro prose line of the page.", 72.0)], top + 3.0 * pitch, size)];
        lines.push(bold(line(&header, top + pitch, size)));
        lines.extend(data_table(&body(ncols), 76.0, &edges, top, pitch, size));
        let out = attach_header_rows(&lines, vec![hit_over(&lines, 2, lines.len() - 1)]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].start, 1, "header line joins the table");
        let want: Vec<String> = header.iter().map(|(t, _)| t.to_string()).collect();
        assert_eq!(out[0].rows[0], want);
        assert_eq!(out[0].rows[1][0], "Salmon Orbit");
        assert!(CanvasTable::first_row_is_header(&out[0].rows));
    }
}

#[test]
fn colspan_group_header_and_sub_labels_become_two_rows() {
    let (size, pitch) = (10.0, 17.0);
    let edges = [280.0, 362.0, 444.0, 526.0];
    let rows = vec![
        ("Status Motion", vec!["-422.56", "997.98", "76,000.51", "-1,302.19"]),
        ("Season Ocean", vec!["854.40", "514,000.03", "811.14", "-445.78"]),
    ];
    let mut lines = vec![
        bold(line(&[("Jacket", 76.0), ("Relay 2024", 255.0), ("Circle 2025", 418.0)], 700.0 + 2.0 * pitch, size)),
        bold(line(&[("Palace", 206.0), ("Simple", 288.0), ("Palace", 370.0), ("Simple", 452.0)], 700.0 + pitch, size)),
    ];
    lines.extend(data_table(&rows, 76.0, &edges, 700.0, pitch, size));
    let out = attach_header_rows(&lines, vec![hit_over(&lines, 2, 3)]);
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[0], ["Jacket", "Relay 2024", "", "Circle 2025", ""]);
    assert_eq!(out[0].rows[1], ["", "Palace", "Simple", "Palace", "Simple"]);
}

#[test]
fn prose_or_distant_lines_above_are_not_attached() {
    let (size, pitch) = (10.0, 17.0);
    let edges = [280.0, 362.0, 444.0];
    // A prose sentence right above the table.
    let mut lines = vec![line(&[("The figures below are unaudited and provisional.", 76.0)], 700.0 + pitch, size)];
    lines.extend(data_table(&body(3), 76.0, &edges, 700.0, pitch, size));
    let out = attach_header_rows(&lines, vec![hit_over(&lines, 1, 3)]);
    assert_eq!(out[0].start, 1);
    // A label row three row pitches above (a separate block).
    let mut lines = vec![bold(line(&[("Export", 76.0), ("Direct", 206.0), ("Signal", 288.0)], 700.0 + 3.0 * pitch, size))];
    lines.extend(data_table(&body(3), 76.0, &edges, 700.0, pitch, size));
    let out = attach_header_rows(&lines, vec![hit_over(&lines, 1, 3)]);
    assert_eq!(out[0].start, 1);
}

#[test]
fn table_that_already_has_a_header_is_unchanged() {
    let (size, pitch) = (10.0, 17.0);
    let mut lines = vec![line(&[("Region", 76.0), ("Owner", 206.0), ("Status", 288.0)], 700.0 + 2.0 * pitch, size)];
    lines.push(line(&[("Name", 76.0), ("Team", 206.0), ("State", 288.0)], 700.0 + pitch, size));
    lines.push(line(&[("North", 76.0), ("Ada", 206.0), ("Open", 288.0)], 700.0, size));
    lines.push(line(&[("South", 76.0), ("Lin", 206.0), ("Closed", 288.0)], 700.0 - pitch, size));
    let hit = hit_over(&lines, 1, 3);
    let out = attach_header_rows(&lines, vec![hit.clone()]);
    assert_eq!(out[0].start, hit.start);
    assert_eq!(out[0].rows, hit.rows);
}

fn bold(mut l: Vec<Span>) -> Vec<Span> {
    l.iter_mut().for_each(|s| s.is_bold = true);
    l
}

#[test]
fn bold_header_over_two_column_table_is_attached_only_when_bold() {
    // Varied geometry: (font size, row pitch, value column right edge).
    for (size, pitch, edge) in [(10.0, 17.0, 280.0), (9.0, 15.0, 240.0), (12.0, 21.0, 330.0)] {
        let header = [("Jacket", 76.0), ("Yellow", 210.0)];
        let mut lines = vec![bold(line(&header, 700.0 + pitch, size))];
        lines.extend(data_table(&body(1), 76.0, &[edge], 700.0, pitch, size));
        let out = attach_header_rows(&lines, vec![hit_over(&lines, 1, 3)]);
        assert_eq!(out[0].start, 0, "bold header joins the two-column table");
        assert_eq!(out[0].rows[0], ["Jacket", "Yellow"]);
        assert_eq!(out[0].rows[1][0], "Salmon Orbit");

        // The same two labels in regular weight read as one more key/value
        // line, not a header: a two-column table is left alone.
        let mut plain = vec![line(&header, 700.0 + pitch, size)];
        plain.extend(data_table(&body(1), 76.0, &[edge], 700.0, pitch, size));
        let out = attach_header_rows(&plain, vec![hit_over(&plain, 1, 3)]);
        assert_eq!(out[0].start, 1);
    }
}

/// Body of 3 value columns (right edges 280/362/444) under one line `above`
/// set one row pitch higher; returns the attach pass's result for the table.
fn attach_over_body(above: Vec<Span>) -> (TableHit, TableHit) {
    let (size, pitch) = (10.0, 17.0);
    let mut lines = vec![above];
    lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
    let hit = hit_over(&lines, 1, 3);
    let out = attach_header_rows(&lines, vec![hit.clone()]);
    (hit, out.into_iter().next().unwrap())
}

fn assert_unchanged(above: Vec<Span>, why: &str) {
    let (hit, out) = attach_over_body(above);
    assert_eq!(out.start, hit.start, "{why} was attached as a header");
    assert_eq!(out.rows, hit.rows, "{why} changed the table rows");
}

#[test]
fn bold_line_of_values_or_long_text_is_not_a_header() {
    let at = 700.0 + 17.0;
    // A totals row: currency and percent cells are values, not labels.
    assert_unchanged(bold(line(&[("Total", 76.0), ("$1,200", -280.0), ("45%", -362.0)], at, 10.0)), "a totals row");
    // A cell of more than a few words is prose, not a column label.
    let long = [("Net amount due", 76.0), ("before any tax deduction applies", 206.0), ("Paid", 400.0)];
    assert_unchanged(bold(line(&long, at, 10.0)), "a long-text cell");
}

#[test]
fn bold_label_row_wider_than_the_table_is_not_a_header() {
    // The last label lies well past the table's right edge (444).
    let row = [("Export", 76.0), ("Direct", 206.0), ("Signal", 288.0), ("Remarks", 520.0)];
    assert_unchanged(bold(line(&row, 717.0, 10.0)), "a label row past the table's x-range");
}

#[test]
fn two_labels_in_one_column_are_not_a_header() {
    // "Direct" and "Signal" both start inside the first value column.
    let row = [("Export", 76.0), ("Direct", 190.0), ("Signal", 240.0)];
    assert_unchanged(bold(line(&row, 717.0, 10.0)), "two labels over one column");
}

#[test]
fn line_owned_by_another_table_is_not_taken_as_header() {
    let (size, pitch) = (10.0, 17.0);
    // A label/label table directly above whose last row sits one pitch above
    // the data-first table below.
    let mut lines = vec![
        bold(line(&[("Region", 76.0), ("Owner", 206.0), ("Status", 288.0)], 700.0 + 2.0 * pitch, size)),
        bold(line(&[("Export", 76.0), ("Direct", 206.0), ("Signal", 288.0)], 700.0 + pitch, size)),
    ];
    lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
    let (upper, lower) = (hit_over(&lines, 0, 1), hit_over(&lines, 2, 4));
    let out = attach_header_rows(&lines, vec![upper, lower.clone()]);
    assert_eq!(out[1].start, lower.start, "a row of another table was attached");
    assert_eq!(out[1].rows, lower.rows);
}

/// Without a header style (bold, or larger than the body) a line of short
/// labels above a table is metadata or an unrecognised data row, not a
/// header: a statement period line, a text-only first data row.
#[test]
fn regular_weight_metadata_or_text_row_above_is_not_a_header() {
    for (size, pitch) in [(10.0, 17.0), (9.0, 14.0), (12.0, 20.0)] {
        for row in [
            vec![("Statement period", 76.0), ("January 2024", 220.0)],
            vec![("Opening balance", 76.0), ("brought", 206.0), ("forward", 300.0), ("nil", 400.0)],
            vec![("Account", 76.0), ("Branch", 206.0), ("Currency", 300.0)],
        ] {
            let mut lines = vec![line(&row, 700.0 + pitch, size)];
            lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
            let hit = hit_over(&lines, 1, 3);
            let out = attach_header_rows(&lines, vec![hit.clone()]);
            assert_eq!(out[0].start, hit.start, "{row:?} attached as a header at {size}pt");
            assert_eq!(out[0].rows, hit.rows);
        }
    }
}

#[test]
fn larger_regular_header_line_is_attached() {
    // A header set larger than the body is styled as one even when regular.
    let (size, pitch) = (10.0, 17.0);
    let mut lines = vec![line(&[("Export", 76.0), ("Direct", 206.0), ("Signal", 288.0), ("Balance", 370.0)], 700.0 + pitch, 1.25 * size)];
    lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
    let out = attach_header_rows(&lines, vec![hit_over(&lines, 1, 3)]);
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[0], ["Export", "Direct", "Signal", "Balance"]);
}

/// Year labels over the value columns head a statistical table even in the
/// body's own face, and may sit a little further than one pitch above it
/// (a rule under the header). The stub head may start left of the stub.
#[test]
fn regular_weight_year_row_is_attached() {
    let (size, pitch) = (10.0, 17.0);
    let years = [("Region", 60.0), ("2021", -280.0), ("2022", -362.0), ("2023", -444.0)];
    let mut lines = vec![line(&years, 700.0 + 1.8 * pitch, size)];
    lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
    let out = attach_header_rows(&lines, vec![hit_over(&lines, 1, 3)]);
    assert_eq!(out[0].start, 0, "the year row was not attached");
    assert_eq!(out[0].rows[0], ["Region", "2021", "2022", "2023"]);
}

/// A regular-weight line is a year header only when it labels the value
/// columns with years alone, two at least, and sits close above the table.
#[test]
fn lone_year_mixed_or_distant_year_row_is_not_a_header() {
    let (size, pitch) = (10.0, 17.0);
    let cases = [
        (vec![("Export", 76.0), ("2023", -280.0)], 1.0, "a lone year"),
        (vec![("Export", 76.0), ("2022", -280.0), ("2023", -362.0), ("Total", -444.0)], 1.0, "years mixed with a label"),
        (vec![("Export", 76.0), ("2022", -280.0), ("2023", -362.0)], 2.5, "a year row far above"),
    ];
    for (row, gap, why) in cases {
        let mut lines = vec![line(&row, 700.0 + gap * pitch, size)];
        lines.extend(data_table(&body(3), 76.0, &[280.0, 362.0, 444.0], 700.0, pitch, size));
        let hit = hit_over(&lines, 1, 3);
        let out = attach_header_rows(&lines, vec![hit.clone()]);
        assert_eq!(out[0].start, hit.start, "{why} was attached as a header");
        assert_eq!(out[0].rows, hit.rows, "{why}");
    }
}
