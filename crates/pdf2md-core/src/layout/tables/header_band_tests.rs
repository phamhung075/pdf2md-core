// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;

const SIZE: f64 = 7.0;
const FRAME: (f64, f64) = (50.0, 400.0);
const TOP_RULE: f64 = 700.0;
const BOTTOM_RULE: f64 = 670.0;

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64;
    Span { text: text.into(), x, y, size: SIZE, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

fn line(cells: &[(&str, f64)], y: f64) -> Vec<Span> {
    cells.iter().map(|&(t, x)| span(t, x, y)).collect()
}

/// A spanner line and a leaf-label line inside the band, then four body rows.
fn page() -> Vec<Vec<Span>> {
    let mut lines = vec![
        line(&[("Placeholder group label spanning both", 195.0)], 690.0),
        line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0),
    ];
    for (k, label) in ["Alpha", "Beta", "Gamma", "Delta"].iter().enumerate() {
        lines.push(line(&[(label, 52.0), ("1,234", 200.0), ("5.6", 300.0)], 660.0 - 10.0 * k as f64));
    }
    lines
}

fn rules() -> Vec<(f64, f64, f64)> {
    vec![(TOP_RULE, FRAME.0, FRAME.1), (BOTTOM_RULE, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)]
}

fn body_hit(start: usize, rows: usize) -> TableHit {
    let rows = (0..rows).map(|k| vec![format!("r{k}"), "1,234".into(), "5.6".into()]).collect();
    TableHit { start, end: 5, rows, bbox: BoundingBox::new(52.0, 630.0, 320.0, 665.0) }
}

#[test]
fn band_above_the_body_becomes_the_header() {
    let out = attach_rule_framed_header_bands(&page(), vec![body_hit(2, 4)], &rules());
    assert_eq!((out[0].start, out[0].end), (0, 5));
    assert_eq!(out[0].rows[0], ["", "Placeholder group label spanning both", ""], "a spanner is its own row");
    assert_eq!(out[0].rows[1], ["Item", "Count", "Share"]);
    assert_eq!(out[0].rows[2][0], "r0", "body rows kept");
}

#[test]
fn band_already_inside_the_table_is_left_alone() {
    let seed = TableHit { start: 0, ..body_hit(0, 6) };
    let out = attach_rule_framed_header_bands(&page(), vec![seed.clone()], &rules());
    assert_eq!(out[0].rows, seed.rows);
}

#[test]
fn band_without_a_rule_above_is_left_alone() {
    let rules = vec![(BOTTOM_RULE, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)];
    let out = attach_rule_framed_header_bands(&page(), vec![body_hit(2, 4)], &rules);
    assert_eq!(out[0].start, 2);
}

#[test]
fn band_line_reaching_past_the_frame_is_left_alone() {
    let mut lines = page();
    lines[0].push(span("sidebar", 420.0, 690.0));
    let out = attach_rule_framed_header_bands(&lines, vec![body_hit(2, 4)], &rules());
    assert_eq!(out[0].start, 2, "a line running past the rules is not band-only");
}

#[test]
fn short_rules_do_not_frame_the_band() {
    let rules = vec![(TOP_RULE, FRAME.0, 150.0), (BOTTOM_RULE, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)];
    let out = attach_rule_framed_header_bands(&page(), vec![body_hit(2, 4)], &rules);
    assert_eq!(out[0].start, 2);
}

/// The generic passes made a band line a small table of its own: that
/// fragment is absorbed, not left in front of the rebuilt table.
#[test]
fn header_fragment_hit_inside_the_band_is_absorbed() {
    let fragment = TableHit { start: 1, end: 1, rows: vec![vec!["Item".into(), "Count".into(), "Share".into()]], bbox: BoundingBox::new(52.0, 674.0, 320.0, 682.0) };
    let out = attach_rule_framed_header_bands(&page(), vec![fragment, body_hit(2, 4)], &rules());
    assert_eq!(out.len(), 1, "the fragment is part of the band");
    assert_eq!((out[0].start, out[0].end), (0, 5));
}

/// A hit reaching from above the band into it is a different table: left alone.
#[test]
fn hit_straddling_the_band_top_is_left_alone() {
    let mut lines = page();
    lines.insert(0, line(&[("Above", 52.0), ("9", 200.0), ("9", 300.0)], 720.0));
    let above = TableHit { start: 0, end: 1, rows: vec![vec!["x".into(); 3]; 2], bbox: BoundingBox::new(52.0, 680.0, 320.0, 725.0) };
    let mut body = body_hit(3, 4);
    body.end = 6;
    let out = attach_rule_framed_header_bands(&lines, vec![above, body], &rules());
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].start, 3);
}

/// A group rule under a spanner starts after the stub column: it does not
/// close the band, the rule with the bottom rule's extent does.
#[test]
fn group_rule_inside_the_band_does_not_close_it() {
    let mut rules = rules();
    rules.push((683.0, 70.0, FRAME.1));
    let out = attach_rule_framed_header_bands(&page(), vec![body_hit(2, 4)], &rules);
    assert_eq!(out[0].start, 0, "the spanner above the group rule belongs to the band");
}

/// A caption framed by the same rules as the column labels: the band is not
/// a pure header band and the table is left as the generic passes built it.
#[test]
fn band_holding_a_caption_is_left_alone() {
    let mut lines = page();
    lines.insert(0, line(&[("Table 9. Placeholder caption of the synthetic table, sample years", 52.0)], 695.0));
    let mut body = body_hit(3, 4);
    body.end = 6;
    let out = attach_rule_framed_header_bands(&lines, vec![body], &rules());
    assert_eq!(out[0].start, 3);
}

/// A band line set larger than the body is a heading: left alone.
#[test]
fn band_holding_a_larger_heading_is_left_alone() {
    let mut lines = page();
    for s in &mut lines[0] {
        s.size = SIZE * 1.12;
    }
    let out = attach_rule_framed_header_bands(&lines, vec![body_hit(2, 4)], &rules());
    assert_eq!(out[0].start, 2);
}

/// A short caption in a title bar inside the frame, well above the stacked
/// labels: not a band line.
#[test]
fn caption_far_above_the_labels_is_not_a_band_line() {
    let mut lines = page();
    lines[0] = line(&[("Table 9—continued", 52.0)], 698.0);
    lines[1] = line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 674.0);
    let out = attach_rule_framed_header_bands(&lines, vec![body_hit(1, 5)], &rules());
    assert_eq!(out[0].start, 1, "the caption stays outside the table");
}

/// The band's bottom line labels its columns with years, and the generic
/// passes put it in the table: the body still starts at the first row of
/// values, so the spanner above the years joins the header.
#[test]
fn year_label_line_is_not_the_first_body_row() {
    let mut lines = page();
    lines[1] = line(&[("Item", 52.0), ("2030", 200.0), ("2031", 300.0)], 676.0);
    let seed = body_hit(1, 5);
    let out = attach_rule_framed_header_bands(&lines, vec![seed], &rules());
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[1], ["Item", "2030", "2031"]);
}

/// A band holding one lone label (a caption line right under the top rule)
/// is not a header band.
#[test]
fn band_of_one_lone_label_is_left_alone() {
    let mut lines = page();
    lines.remove(1);
    let mut seed = body_hit(1, 4);
    seed.end = 4;
    let out = attach_rule_framed_header_bands(&lines, vec![seed], &rules());
    assert_eq!(out[0].start, 1);
}

/// The ruler scan read a gutter as an empty first column: the body lines'
/// three columns still match the hit's three filled ones.
#[test]
fn empty_artefact_column_is_dropped() {
    let mut seed = body_hit(2, 4);
    for row in &mut seed.rows {
        row.insert(0, String::new());
    }
    let out = attach_rule_framed_header_bands(&page(), vec![seed], &rules());
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[2], ["r0", "1,234", "5.6"]);
}

/// The hit's columns disagree with the body lines' (it split a value column
/// the lines state as one): the hit is left as it is, not re-read.
#[test]
fn hit_with_other_columns_is_left_alone() {
    let mut seed = body_hit(2, 4);
    for row in &mut seed.rows {
        row.push("x".into());
    }
    let out = attach_rule_framed_header_bands(&page(), vec![seed.clone()], &rules());
    assert_eq!(out[0].rows, seed.rows);
}

/// A table above, holding the band and the first body rows, ends where the
/// next hit starts: the next hit's band is that table's, not a fragment.
#[test]
fn table_reaching_below_the_band_is_not_a_fragment() {
    let above = TableHit { start: 0, end: 3, rows: vec![vec!["x".into(); 3]; 4], bbox: BoundingBox::new(52.0, 640.0, 320.0, 700.0) };
    let below = TableHit { start: 4, end: 5, rows: vec![vec!["y".into(); 3]; 2], bbox: BoundingBox::new(52.0, 620.0, 320.0, 640.0) };
    let out = attach_rule_framed_header_bands(&page(), vec![above.clone(), below.clone()], &rules());
    assert_eq!(out.len(), 2, "both tables kept");
    assert_eq!((out[1].start, out[1].rows.clone()), (4, below.rows));
}

#[test]
fn only_a_dot_leader_is_trimmed_off_a_label() {
    assert_eq!(without_leader("Alpha units . . . . ."), "Alpha units");
    assert_eq!(without_leader("Nondefense. . ."), "Nondefense");
    assert_eq!(without_leader("Real Consumption Expend."), "Real Consumption Expend.");
    assert_eq!(without_leader("Item"), "Item");
}
