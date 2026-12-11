// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the dense-table coverage guard of the dot-leader model.
//! Synthetic text only.

use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 8.0;
/// Glyph advance in em.
const GLYPH_EM: f64 = 0.5;
/// Left edge of the label column.
const LABEL_X: f64 = 30.0;
/// Left edge of the first value column.
const FIRST_VALUE_X: f64 = 120.0;
/// Start-to-start distance of two value columns.
const COLUMN_PITCH: f64 = 30.0;
/// Number of value columns of a dense row.
const COLUMNS: usize = 6;
/// Baseline of the first line.
const TOP_Y: f64 = 700.0;
/// Distance between two baselines.
const LINE_PITCH: f64 = 12.0;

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

/// A dense row: a label and one value in every value column.
fn dense_line(label: &str, y: f64) -> Vec<Span> {
    let mut line = vec![span(label, LABEL_X, y)];
    line.extend((0..COLUMNS).map(|k| span("12.5", FIRST_VALUE_X + k as f64 * COLUMN_PITCH, y)));
    line
}

/// A data row whose two values both fall in the first value column, so it
/// fits no dense column model.
fn misfit_line(y: f64) -> Vec<Span> {
    vec![span("Row misfit", LABEL_X, y), span("1.0", FIRST_VALUE_X, y), span("2.0", FIRST_VALUE_X + 16.0, y)]
}

fn y_of(i: usize) -> f64 {
    TOP_Y - i as f64 * LINE_PITCH
}

/// Four dense rows, a row that fits no column, then two more dense rows: a
/// dense rebuild can hold only the first four.
fn page_lines() -> Vec<Vec<Span>> {
    (0..7)
        .map(|i| match i {
            4 => misfit_line(y_of(i)),
            _ => dense_line(&format!("Row {i}"), y_of(i)),
        })
        .collect()
}

fn hit(start: usize, end: usize) -> TableHit {
    TableHit { start, end, rows: vec![vec!["generic".to_string()]; end - start + 1], bbox: BoundingBox::new(0.0, 0.0, 1.0, 1.0) }
}

/// A generic table that already holds every row is kept when the dense
/// rebuild would leave some of its data rows outside any table.
#[test]
fn dense_rebuild_that_drops_generic_rows_keeps_the_generic_table() {
    let out = apply_leader_table_model(&page_lines(), vec![hit(0, 6)]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    assert_eq!(spans, [(0, 6)], "the generic table over every row must be kept");
    assert_eq!(out[0].rows[0], ["generic"]);
}

/// The guard does not block a dense rebuild that keeps every data row of the
/// generic table it replaces.
#[test]
fn dense_rebuild_that_keeps_generic_rows_replaces_the_generic_table() {
    let out = apply_leader_table_model(&page_lines(), vec![hit(0, 3)]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    assert_eq!(spans, [(0, 3)]);
    assert_eq!(out[0].rows.len(), 4);
    assert_eq!(out[0].rows[0].len(), COLUMNS + 1, "label column plus one cell per value column");
    assert_eq!(out[0].rows[0][0], "Row 0");
}

/// Right alignment edge of the first value column of a leader table.
const FIRST_VALUE_RIGHT: f64 = 150.0;

/// A leader row: label, a dot leader up to the first column, then `values`
/// right-aligned one per value column.
fn leader_line(label: &str, values: &[&str], y: f64) -> Vec<Span> {
    let mut line = vec![span(label, LABEL_X, y), span("..........", LABEL_X + 50.0, y)];
    for (k, v) in values.iter().enumerate() {
        let right = FIRST_VALUE_RIGHT + k as f64 * COLUMN_PITCH;
        line.push(span(v, right - GLYPH_EM * SIZE * v.chars().count() as f64, y));
    }
    line
}

/// A `-` placeholder cell just left of the row's last value is a cell of its
/// own: the value keeps its sign, and the leader model reads the whole table
/// (the dash fused into "-503.9" bridged two columns and failed it).
#[test]
fn placeholder_dash_before_last_value_keeps_both_cells() {
    let rows: [(&str, [&str; 6]); 4] = [
        ("Winter", ["754.0", "801.2", "-", "447.3", "150.7", "422.2"]),
        ("Yellow", ["73.2", "889.4", "665.3", "626.8", "280.8", "660.2"]),
        ("Budget", ["950.6", "356.1", "887.9", "95.4", "-", "503.9"]),
        ("Region", ["91.8", "345.7", "919.9", "588.6", "458.4", "630.1"]),
    ];
    let lines: Vec<Vec<Span>> = rows.iter().enumerate().map(|(i, (l, v))| leader_line(l, v, y_of(i))).collect();
    let out = apply_leader_table_model(&lines, Vec::new());
    assert_eq!(out.len(), 1, "one leader table: {out:?}");
    for (row, (label, values)) in out[0].rows.iter().zip(rows.iter()) {
        let mut expected = vec![label.to_string()];
        expected.extend(values.iter().map(|v| v.to_string()));
        assert_eq!(row, &expected);
    }
}

/// Left edge of a band label centred over the value area.
const BAND_LABEL_X: f64 = 160.0;

/// Two dense blocks split by a centred band label ("annual percentage
/// changes"), all held by one generic table: the second block's header
/// lookup must not climb into the first block's rows, which made its rebuilt
/// table overlap the first, get discarded, and take the generic table's rows
/// below the label with it.
#[test]
fn band_label_between_dense_blocks_loses_no_rows() {
    const BLOCK: usize = 4;
    let label = BLOCK;
    let lines: Vec<Vec<Span>> = (0..2 * BLOCK + 1)
        .map(|i| match i {
            _ if i == label => vec![span("annual percentage changes", BAND_LABEL_X, y_of(i))],
            _ => dense_line(&format!("Row {i}"), y_of(i)),
        })
        .collect();
    let out = apply_leader_table_model(&lines, vec![hit(0, 2 * BLOCK)]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    for (k, a) in spans.iter().enumerate() {
        for b in &spans[k + 1..] {
            assert!(a.1 < b.0 || b.1 < a.0, "tables overlap: {spans:?}");
        }
    }
    for i in (0..2 * BLOCK + 1).filter(|&i| i != label) {
        assert!(spans.iter().any(|&(s, e)| s <= i && i <= e), "row {i} left out of every table: {spans:?}");
    }
}

/// Year spanners over some of the value columns only, each over a rule of
/// its own (`2025` over the third and fourth columns, `2026` over the last
/// two, none over the first two), then a row of column labels and dense
/// rows: the rebuilt table places each spanner at the first column under its
/// rule.
#[test]
fn spanners_over_their_rules_sit_at_the_first_column_they_span() {
    let col_x0 = |k: usize| FIRST_VALUE_X + k as f64 * COLUMN_PITCH;
    let col_x1 = |k: usize| col_x0(k) + 4.0 * GLYPH_EM * SIZE;
    let centred = |t: &str, a: usize, b: usize| span(t, 0.5 * (col_x0(a) + col_x1(b)) - 0.5 * GLYPH_EM * SIZE * t.len() as f64, y_of(0));
    let mut lines = vec![vec![centred("2025", 2, 3), centred("2026", 4, 5)]];
    lines.push((0..COLUMNS).map(|k| span(&format!("Q{}", k + 1), col_x0(k) + 4.0, y_of(1))).collect());
    lines.extend((2..6).map(|i| dense_line(&format!("Row {i}"), y_of(i))));
    let rule_y = y_of(0) - 1.2;
    let rules = [(rule_y, col_x0(2) - 2.0, col_x1(3) + 2.0), (rule_y, col_x0(4) - 2.0, col_x1(5) + 2.0)];
    let out = apply_leader_table_model_with_rules(&lines, Vec::new(), &rules);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[0], ["", "", "", "2025", "", "2026", ""]);
}
