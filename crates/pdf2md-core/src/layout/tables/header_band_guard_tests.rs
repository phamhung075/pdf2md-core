// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Guards and cell placement of the rule-framed header band pass. Same
//! synthetic page shape as `header_band_tests.rs`: a band between two rules
//! (700 and 670), body rows from 660 down, columns at 52 / 200 / 300.

use super::*;

const SIZE: f64 = 7.0;
const FRAME: (f64, f64) = (50.0, 400.0);
const TOP_RULE: f64 = 700.0;
const BOTTOM_RULE: f64 = 670.0;
const BODY_Y: f64 = 660.0;
const PITCH: f64 = 10.0;
/// Size of a raised footnote marker.
const MARKER_SIZE: f64 = 4.0;

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64;
    Span { text: text.into(), x, y, size: SIZE, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

fn line(cells: &[(&str, f64)], y: f64) -> Vec<Span> {
    cells.iter().map(|&(t, x)| span(t, x, y)).collect()
}

/// `band` lines, then `n` body rows with values at `value_x`.
fn page_with(band: Vec<Vec<Span>>, n: usize, value_x: [f64; 2]) -> Vec<Vec<Span>> {
    let mut lines = band;
    for k in 0..n {
        lines.push(line(&[(&format!("Row{k}"), 52.0), ("1,234", value_x[0]), ("5.6", value_x[1])], BODY_Y - PITCH * k as f64));
    }
    lines
}

fn standard_band() -> Vec<Vec<Span>> {
    vec![line(&[("Placeholder group label spanning both", 195.0)], 690.0), line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0)]
}

fn rules_at(x0: f64, x1: f64) -> Vec<(f64, f64, f64)> {
    vec![(TOP_RULE, x0, x1), (BOTTOM_RULE, x0, x1), (620.0, x0, x1)]
}

fn hit(start: usize, end: usize, rows: usize) -> TableHit {
    let rows = (0..rows).map(|k| vec![format!("r{k}"), "1,234".into(), "5.6".into()]).collect();
    TableHit { start, end, rows, bbox: BoundingBox::new(52.0, 620.0, 320.0, 665.0) }
}

/// The seed hit starts below the first value row: that row lies between the
/// band and the hit and is rebuilt from its line, values in their columns.
#[test]
fn value_row_between_band_and_seed_is_rebuilt_from_its_line() {
    let out = attach_rule_framed_header_bands(&page_with(standard_band(), 4, [200.0, 300.0]), vec![hit(3, 5, 3)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows.len(), 2 + 4, "band rows, the rebuilt row, the hit's rows");
    assert_eq!(out[0].rows[2], ["Row0", "1,234", "5.6"]);
}

/// A line above the top rule, close to the band, is not a band line.
#[test]
fn line_above_the_top_rule_stays_outside() {
    let mut band = standard_band();
    band.insert(0, line(&[("Above", 52.0), ("x", 200.0)], 706.0));
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(3, 6, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 1);
}

/// A narrow table under rules narrower than [`MIN_RULE_WIDTH_PT`]: those
/// rules are underlines, not a frame. The same table under rules just past
/// the threshold gets its band.
#[test]
fn rules_narrower_than_the_minimum_do_not_frame_the_band() {
    let band = vec![line(&[("Item", 52.0), ("Ab", 80.0), ("Cd", 115.0)], 676.0)];
    let lines = page_with(band, 4, [80.0, 115.0]);
    let narrow = attach_rule_framed_header_bands(&lines, vec![hit(1, 4, 4)], &rules_at(FRAME.0, FRAME.0 + MIN_RULE_WIDTH_PT - 5.0));
    assert_eq!(narrow[0].start, 1, "underlines");
    let wide = attach_rule_framed_header_bands(&lines, vec![hit(1, 4, 4)], &rules_at(FRAME.0, FRAME.0 + MIN_RULE_WIDTH_PT + 5.0));
    assert_eq!(wide[0].start, 0, "a frame");
}

/// The hit holds a band line but merged two of its lines into one row: its
/// rows cannot be matched to lines, so it is left alone.
#[test]
fn hit_with_merged_rows_is_left_alone() {
    let seed = hit(1, 5, 4);
    let out = attach_rule_framed_header_bands(&page_with(standard_band(), 4, [200.0, 300.0]), vec![seed.clone()], &rules_at(FRAME.0, FRAME.1));
    assert_eq!((out[0].start, out[0].rows.clone()), (1, seed.rows));
}

/// Two value columns a narrow gutter (under one em, over [`RUN_GAP_EM`])
/// apart stay two columns; a spanner whose inter-word gap (a third of an em)
/// sits over a column stays one label.
#[test]
fn narrow_gutter_splits_and_word_space_does_not() {
    let band = vec![
        vec![span("Wide", 202.0, 690.0), span("spanner", 218.5, 690.0)],
        line(&[("Item", 52.0), ("Ab", 200.0), ("Cd", 224.0)], 676.0),
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 224.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[0], ["", "Wide spanner", ""]);
    assert_eq!(out[0].rows[1], ["Item", "Ab", "Cd"]);
}

/// Two leaf labels set a word space apart, the space in the gutter between
/// their columns: one label per column, not one fused cell.
#[test]
fn labels_a_word_space_apart_across_a_gutter_are_split() {
    let band = vec![
        line(&[("Placeholder group", 200.0)], 690.0),
        vec![span("Item", 52.0, 676.0), span("Count", 200.0, 676.0), span("Sh", 219.5, 676.0)],
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 224.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[1], ["Item", "Count", "Sh"]);
}

/// A spanner whose word space falls in a gutter but whose first word lies
/// over no column is one label, not split.
#[test]
fn spanner_with_a_word_over_no_column_is_not_split() {
    let band = vec![
        vec![span("Grand", 80.0, 690.0), span("totalxxxxxxxxxxxxxxxxxxxxxxxxxx", 99.5, 690.0)],
        line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0),
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[0], ["", "Grand totalxxxxxxxxxxxxxxxxxxxxxxxxxx", ""]);
}

/// A raised footnote marker read onto the line above its label (it sits
/// higher) joins the label it follows.
#[test]
fn raised_marker_joins_the_label_it_follows() {
    let mut marker = span(",2", 317.5, 679.5);
    marker.size = MARKER_SIZE;
    marker.advance = 4.0;
    let band = vec![
        vec![span("Group label", 195.0, 690.0), marker],
        line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0),
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[0], ["", "Group label", ""]);
    assert_eq!(out[0].rows[1], ["Item", "Count", "Share,2"]);
}

/// A spanner overlapping more of a later column than of its first sits in
/// the first column it overlaps (the group's first column).
#[test]
fn spanner_sits_in_the_first_column_it_overlaps() {
    let band = vec![line(&[("Group label spanning both cols", 210.0)], 690.0), line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0)];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[0], ["", "Group label spanning both cols", ""]);
}

/// Fewer than [`MIN_FULL_ROWS`] body lines state the columns: too little to
/// read columns from.
#[test]
fn two_body_rows_do_not_state_the_columns() {
    let out = attach_rule_framed_header_bands(&page_with(standard_band(), 2, [200.0, 300.0]), vec![hit(2, 3, 2)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 2);
}

/// Body rows whose cells overlap across columns do not state distinct
/// columns: the table is left alone.
#[test]
fn body_rows_whose_cells_do_not_line_up_are_left_alone() {
    let mut lines = page_with(standard_band(), 4, [200.0, 300.0]);
    lines[5] = line(&[("Row3", 52.0), ("aa", 200.0), ("bbbbbbbbbbbbbbbbbbbbbbbbbb", 212.0)], BODY_Y - 3.0 * PITCH);
    // Its third column is the ruler scan's empty artefact: two filled columns.
    let seed = TableHit { rows: (0..4).map(|k| vec![format!("r{k}"), "x".into(), String::new()]).collect(), ..hit(2, 5, 0) };
    let out = attach_rule_framed_header_bands(&lines, vec![seed], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 2);
}

/// Rules spanning only the value columns (a group's rules) do not frame the
/// body's band.
#[test]
fn rules_covering_part_of_the_body_do_not_frame_it() {
    let band = vec![line(&[("Placeholder group", 200.0)], 690.0), line(&[("Count", 200.0), ("Share", 300.0)], 676.0)];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(150.0, FRAME.1));
    assert_eq!(out[0].start, 2);
}

/// A band line labelling two of five columns with numbers (`(1)`, `(2)`) is
/// not the first body row: under half its columns hold values.
#[test]
fn band_line_with_few_numeric_labels_is_not_a_body_row() {
    let xs = [52.0, 120.0, 190.0, 260.0, 330.0];
    let mut lines = vec![line(&[("Name", 52.0), ("A", 120.0), ("B", 190.0), ("C", 260.0), ("D", 330.0)], 690.0), line(&[("(1)", 120.0), ("(2)", 190.0)], 676.0)];
    for k in 0..4 {
        let y = BODY_Y - PITCH * k as f64;
        lines.push(vec![span(&format!("Row{k}"), xs[0], y), span("1,234", xs[1], y), span("5.6", xs[2], y), span("7.8", xs[3], y), span("9.1", xs[4], y)]);
    }
    let rows = (0..5).map(|k| vec![format!("r{k}"), "1".into(), "2".into(), "3".into(), "4".into()]).collect();
    let seed = TableHit { start: 1, end: 5, rows, bbox: BoundingBox::new(52.0, 620.0, 345.0, 680.0) };
    let out = attach_rule_framed_header_bands(&lines, vec![seed], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[1], ["", "(1)", "(2)", "", ""]);
}

/// The rebuilt table's box reaches the top rule: the band is inside it.
#[test]
fn rebuilt_table_box_covers_the_band() {
    let out = attach_rule_framed_header_bands(&page_with(standard_band(), 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert!(out[0].bbox.y1 >= TOP_RULE && out[0].bbox.x0 <= FRAME.0, "{:?}", out[0].bbox);
}

/// After a fragment before the first table is absorbed, the next table on
/// the page still gets its band.
#[test]
fn table_after_an_absorbed_fragment_is_still_rebuilt() {
    let drop = 150.0;
    let mut lines = page_with(standard_band(), 4, [200.0, 300.0]);
    for l in page_with(standard_band(), 4, [200.0, 300.0]) {
        lines.push(l.into_iter().map(|mut s| { s.y -= drop; s }).collect());
    }
    let mut rules = rules_at(FRAME.0, FRAME.1);
    rules.extend(rules_at(FRAME.0, FRAME.1).into_iter().map(|r| (r.0 - drop, r.1, r.2)));
    let fragment = TableHit { start: 1, end: 1, rows: vec![vec!["Item".into(), "Count".into(), "Share".into()]], bbox: BoundingBox::new(52.0, 674.0, 320.0, 682.0) };
    let out = attach_rule_framed_header_bands(&lines, vec![fragment, hit(2, 5, 4), hit(8, 11, 4)], &rules);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].start, 6, "the second table's band joins it");
}

/// The same two labels with the first ending a tenth of a point inside its
/// column's right edge (right-aligned label and values): the gap still lies
/// in the gutter.
#[test]
fn label_ending_at_its_column_edge_still_splits_at_the_gutter() {
    let band = vec![
        line(&[("Placeholder group", 200.0)], 690.0),
        vec![span("Item", 52.0, 676.0), span("Count", 199.9, 676.0), span("Sh", 219.4, 676.0)],
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 224.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[1], ["Item", "Count", "Sh"]);
}

/// The band of `raised_marker_joins_the_label_it_follows` with the cell
/// after the spanner replaced by `text` at `x`, set at `size`.
fn band_with_trailing_cell(text: &str, x: f64, size: f64) -> Vec<Vec<Span>> {
    let mut cell = span(text, x, 679.5);
    cell.size = size;
    cell.advance = 0.5 * size * text.chars().count() as f64;
    vec![vec![span("Group label", 195.0, 690.0), cell], line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], 676.0)]
}

/// A full-size number after a label's end is a label of its own, a small
/// word there is not a marker, and a marker far from any label's end stays.
#[test]
fn only_a_small_marker_next_to_a_label_end_joins_it() {
    for (text, x, size) in [("12", 317.5, SIZE), ("note", 317.5, MARKER_SIZE), (",2", 330.0, MARKER_SIZE)] {
        let band = band_with_trailing_cell(text, x, size);
        let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
        assert_eq!(out[0].rows[0], ["", "Group label", text], "{text} at {x}");
        assert_eq!(out[0].rows[1], ["Item", "Count", "Share"], "{text} at {x}");
    }
}

/// A frame holding more than [`MAX_BAND_LINES`] stacked label lines is not a
/// header band (a framed text box or a second table): left alone.
#[test]
fn frame_with_too_many_label_lines_is_left_alone() {
    let n = 13;
    assert!(n > MAX_BAND_LINES, "the frame holds more lines than a band");
    let top = BOTTOM_RULE + PITCH * (n as f64 + 1.0);
    let band: Vec<Vec<Span>> = (0..n).map(|k| line(&[("Item", 52.0), ("Count", 200.0), ("Share", 300.0)], top - PITCH * (k as f64 + 1.0))).collect();
    let rules = vec![(top, FRAME.0, FRAME.1), (BOTTOM_RULE, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 300.0]), vec![hit(n, n + 3, 4)], &rules);
    assert_eq!(out[0].start, n);
}

/// A spanner's words a space span apart with almost no gap left between
/// them (`Sexe en` + ` ` + `%`): the gap is not a gutter between two labels,
/// even where it falls between two columns.
#[test]
fn words_a_hair_apart_over_a_gutter_stay_one_label() {
    let band = vec![
        vec![span("Group", 200.0, 690.0), span(" ", 217.5, 690.0), span("pct", 218.0, 690.0)],
        line(&[("Item", 52.0), ("Count", 200.0), ("Sh", 224.0)], 676.0),
    ];
    let out = attach_rule_framed_header_bands(&page_with(band, 4, [200.0, 224.0]), vec![hit(2, 5, 4)], &rules_at(FRAME.0, FRAME.1));
    assert_eq!(out[0].rows[0], ["", "Group pct", ""]);
}

/// A boxed table of `above_cols` columns stacked over the fixture's table,
/// its last row right over the rule at 700, then the `band` lines between
/// that rule and the next box's top rule (670): the two hits.
fn stacked(above_cols: usize, band: Vec<Vec<Span>>) -> (Vec<Vec<Span>>, Vec<TableHit>, Vec<(f64, f64, f64)>) {
    let mut lines: Vec<Vec<Span>> = (0..4).map(|k| line(&[(&format!("Above{k}"), 52.0), ("1,234", 200.0), ("5.6", 300.0)], 732.0 - PITCH * k as f64)).collect();
    let n = band.len();
    lines.extend(band);
    let lines = page_with(lines, 4, [200.0, 300.0]);
    let mut above = hit(0, 3, 4);
    above.rows = (0..4).map(|k| (0..above_cols).map(|c| format!("a{k}{c}")).collect()).collect();
    above.bbox = BoundingBox::new(52.0, 702.0, 320.0, 732.0);
    let mut rules = rules_at(FRAME.0, FRAME.1);
    rules.push((750.0, FRAME.0, FRAME.1));
    (lines, vec![above, hit(4 + n, 7 + n, 4)], rules)
}

fn title_line() -> Vec<Span> {
    line(&[("Panel title", 52.0), ("per cent change", 300.0)], 682.0)
}

/// BoJ Tankan p8: boxed tables of the same columns stacked in a column, each
/// under its panel title and unit note. The rule closing the table above
/// (its last row right over it) is no band's top: the title line between it
/// and the next box's top rule stays outside the next table.
#[test]
fn a_rule_closing_the_table_above_is_no_band_top() {
    let (lines, hits, rules) = stacked(3, vec![title_line()]);
    let out = attach_rule_framed_header_bands(&lines, hits, &rules);
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(out[1].start, 5, "title attached as a header band: {:?}", out[1].rows);
}

/// Under a table of other columns the line is the next table's own header.
#[test]
fn a_band_under_a_table_of_other_columns_is_attached() {
    let (lines, hits, rules) = stacked(4, vec![title_line()]);
    let out = attach_rule_framed_header_bands(&lines, hits, &rules);
    assert_eq!(out[1].start, 4, "{:?}", out[1].rows);
}

/// A band of two lines under the same columns is a header, not a title.
#[test]
fn a_two_line_band_under_a_stacked_table_is_attached() {
    let (lines, hits, rules) = stacked(3, vec![line(&[("Group", 200.0)], 690.0), title_line()]);
    let out = attach_rule_framed_header_bands(&lines, hits, &rules);
    assert_eq!(out[1].start, 4, "{:?}", out[1].rows);
}
