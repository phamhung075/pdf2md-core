// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;

const SIZE: f64 = 8.0;
/// Frame of the synthetic row rules.
const FRAME: (f64, f64) = (90.0, 520.0);
const PITCH: f64 = 14.0;
const TOP: f64 = 700.0;

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64;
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

/// Visual lines and the horizontal rules of a synthetic page.
type RuledPage = (Vec<Vec<Span>>, Vec<(f64, f64, f64)>);

/// One line per band: `cells[k]` drawn at the given x positions, a rule above
/// every band and one under the last.
fn ruled(rows: &[Vec<(&str, f64)>]) -> RuledPage {
    let mut lines = Vec::new();
    let mut rules = vec![(TOP, FRAME.0, FRAME.1)];
    for (k, row) in rows.iter().enumerate() {
        let y = TOP - PITCH * (k as f64 + 1.0) + 4.0;
        lines.push(row.iter().map(|&(t, x)| span(t, x, y)).collect());
        rules.push((TOP - PITCH * (k as f64 + 1.0), FRAME.0, FRAME.1));
    }
    (lines, rules)
}

fn data_row(label: &'static str, a: &'static str, b: &'static str) -> Vec<(&'static str, f64)> {
    vec![(label, 97.0), (a, 300.0), (b, 420.0)]
}

fn hit(lines: &[Vec<Span>], start: usize, end: usize) -> TableHit {
    assert!(end < lines.len());
    TableHit { start, end, rows: vec![vec!["x".into(); 3]; end - start + 1], bbox: BoundingBox::new(97.0, 0.0, 450.0, 1.0) }
}

fn body() -> Vec<Vec<(&'static str, f64)>> {
    vec![
        data_row("Alpha", "10", "1.5"),
        data_row("Beta", "20", "2.5"),
        data_row("Gamma", "30", "3.5"),
        data_row("Delta", "40", "4.5"),
    ]
}

#[test]
fn fragmented_ruled_region_becomes_one_table() {
    let (lines, rules) = ruled(&body());
    let out = apply_rule_band_model(&lines, vec![hit(&lines, 0, 1), hit(&lines, 2, 3)], &rules);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].start, out[0].end), (0, 3));
    assert_eq!(out[0].rows[3], vec!["Delta", "40", "4.5"]);
}

#[test]
fn region_already_one_table_is_left_alone() {
    let (lines, rules) = ruled(&body());
    let seed = hit(&lines, 0, 3);
    let out = apply_rule_band_model(&lines, vec![seed.clone()], &rules);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows, seed.rows, "a single covering hit keeps its own rows");
}

#[test]
fn two_column_ruled_form_is_not_a_grid() {
    let rows: Vec<Vec<(&str, f64)>> = (0..4).map(|_| vec![("Name", 97.0), ("Placeholder", 300.0)]).collect();
    let (lines, rules) = ruled(&rows);
    let out = apply_rule_band_model(&lines, vec![hit(&lines, 0, 1)], &rules);
    assert_eq!((out.len(), out[0].end), (1, 1), "a two-column ruled form is left to the generic passes");
}

#[test]
fn hit_straddling_the_region_keeps_the_generic_result() {
    let mut rows = body();
    rows.push(vec![("Note: a placeholder note line that runs right across the frame", 97.0)]);
    let (mut lines, mut rules) = ruled(&rows);
    rules.pop();
    lines.push(vec![span("A trailing line below the frame", 97.0, 600.0)]);
    let seeds = vec![hit(&lines, 0, 1), hit(&lines, 2, 5)];
    let out = apply_rule_band_model(&lines, seeds.clone(), &rules);
    assert_eq!(out.len(), 2, "a hit reaching past the ruled region is not cut");
}

#[test]
fn a_body_cell_crossing_columns_ends_the_table() {
    let mut rows = body();
    rows.push(vec![("Note: placeholder prose crossing every column of the frame", 97.0)]);
    let (lines, rules) = ruled(&rows);
    let out = apply_rule_band_model(&lines, vec![hit(&lines, 0, 1), hit(&lines, 2, 3)], &rules);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].end, 3, "the prose band is not a row");
}

#[test]
fn one_hit_with_fused_columns_is_rebuilt() {
    let (lines, rules) = ruled(&body());
    let mut fused = hit(&lines, 0, 3);
    fused.rows = vec![vec!["x".into(), "y z".into()]; 4];
    let out = apply_rule_band_model(&lines, vec![fused], &rules);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[0], vec!["Alpha", "10", "1.5"], "the bands' three columns replace the fused two");
}

#[test]
fn a_label_line_outside_a_whole_table_is_not_fragmentation() {
    let mut rows = vec![vec![("Item", 97.0), ("Amount", 300.0), ("Rate", 420.0)]];
    rows.extend(body());
    let (lines, rules) = ruled(&rows);
    let seed = hit(&lines, 1, 4);
    let out = apply_rule_band_model(&lines, vec![seed.clone()], &rules);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].start, out[0].rows.clone()), (1, seed.rows), "every value line is already in one hit");
}
