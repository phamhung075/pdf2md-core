// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;

const SIZE: f64 = 7.5;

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

/// A visual line of `(text, right edge)` cells: each text ends at its x.
fn right_aligned(y: f64, cells: &[(&str, f64)]) -> Vec<Span> {
    cells.iter().map(|&(t, right)| span(t, right - 0.5 * SIZE * t.chars().count() as f64, y)).collect()
}

/// A run of text set word by word with ordinary word spacing.
fn prose(x: f64, y: f64, text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = x;
    for w in text.split(' ') {
        let s = span(w, at, y);
        at += s.advance + 0.5 * SIZE;
        out.push(s);
    }
    out
}

fn generic_hit(start: usize, end: usize, ncols: usize) -> TableHit {
    TableHit { start, end, rows: vec![vec!["x".into(); ncols]; end - start + 1], bbox: BoundingBox::new(95.0, 500.0, 505.0, 640.0) }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Column edges: label, three year columns, a group of two change columns.
const EDGES: [f64; 7] = [90.0, 250.0, 305.0, 360.0, 415.0, 470.0, 520.0];

/// Header cells of the two-level grid: four full-height cells, a group cell
/// over the last two columns, and its two sub-cells.
fn two_level_rects() -> Vec<CellRect> {
    let mut r: Vec<CellRect> = (0..4).map(|c| (EDGES[c], 640.0, EDGES[c + 1], 670.0)).collect();
    r.push((EDGES[4], 654.0, EDGES[6], 670.0));
    r.push((EDGES[4], 640.0, EDGES[5], 653.9));
    r.push((EDGES[5], 640.0, EDGES[6], 653.9));
    r
}

/// Header lines (group label, centred labels, sub-column labels) and three
/// body rows whose wide values sit close to their neighbours.
fn two_level_lines() -> Vec<Vec<Span>> {
    let body = [
        ("Alpha", ["2,977,825", "3,146,474", "3,373,580", "-5.4", "-6.7"]),
        ("Beta", ["20,109,461", "18,858,315", "18,517,858", "6.6", "1.8"]),
        ("Gamma", ["209,917", "193,317", "196,052", "8.6", "-1.4"]),
    ];
    let mut lines = vec![
        vec![span("Percent change", 446.0, 658.0)],
        vec![span("Service", 160.0, 651.0), span("2024", 270.0, 651.0), span("2023", 325.0, 651.0), span("2022", 380.0, 651.0)],
        vec![span("2023-24", 428.0, 644.0), span("2022-23", 481.0, 644.0)],
    ];
    for (k, (label, v)) in body.iter().enumerate() {
        let y = 630.0 - 14.0 * k as f64;
        let mut line = vec![span(label, 97.0, y)];
        line.extend(right_aligned(y, &[(v[0], 293.0), (v[1], 348.0), (v[2], 403.0), (v[3], 458.0), (v[4], 508.0)]));
        lines.push(line);
    }
    lines
}

#[test]
fn two_level_header_and_fused_values_are_rebuilt_from_the_drawn_cells() {
    let lines = two_level_lines();
    let mut fused = generic_hit(3, 5, 6);
    fused.rows[0] = strs(&["Alpha", "2,977,825 3,146,474", "3,373,580", "", "-5.4", "-6.7"]);
    let out = apply_header_grid_model(&lines, vec![fused], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].start, out[0].end), (0, 5), "the header lines join the table");
    assert_eq!(
        out[0].rows,
        vec![
            strs(&["", "", "", "", "Percent change", ""]),
            strs(&["Service", "2024", "2023", "2022", "2023-24", "2022-23"]),
            strs(&["Alpha", "2,977,825", "3,146,474", "3,373,580", "-5.4", "-6.7"]),
            strs(&["Beta", "20,109,461", "18,858,315", "18,517,858", "6.6", "1.8"]),
            strs(&["Gamma", "209,917", "193,317", "196,052", "8.6", "-1.4"]),
        ]
    );
}

#[test]
fn a_header_cell_over_two_value_columns_keeps_both_columns() {
    // "2024" and "2023" each head a component column and a total column.
    let rects: Vec<CellRect> = vec![(90.0, 640.0, 270.0, 660.0), (270.0, 640.0, 395.0, 660.0), (395.0, 640.0, 520.0, 660.0)];
    let mut lines = vec![vec![span("Item", 170.0, 647.0), span("2024", 325.0, 647.0), span("2023", 450.0, 647.0)]];
    let rows: [(&str, &[(&str, f64)]); 4] = [
        ("Interest", &[("5.7", 320.0), ("1.2", 445.0)]),
        ("Sales", &[("4.5", 320.0), ("-6.9", 380.0), ("5.3", 445.0), ("-5.1", 505.0)]),
        ("Income", &[("74.1", 380.0), ("47.7", 505.0)]),
        ("Taxes", &[("14.0", 380.0), ("9.6", 505.0)]),
    ];
    for (k, (label, cells)) in rows.iter().enumerate() {
        let y = 630.0 - 14.0 * k as f64;
        let mut line = vec![span(label, 97.0, y)];
        line.extend(right_aligned(y, cells));
        lines.push(line);
    }
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 5)], &rects, &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[0], strs(&["Item", "2024", "", "2023", ""]), "a label over two columns sits in the first");
    assert_eq!(out[0].rows[1], strs(&["Interest", "5.7", "", "1.2", ""]));
    assert_eq!(out[0].rows[2], strs(&["Sales", "4.5", "-6.9", "5.3", "-5.1"]));
    assert_eq!(out[0].rows[3], strs(&["Income", "", "74.1", "", "47.7"]));
}

#[test]
fn lines_between_two_row_rules_join_into_one_row() {
    let rects: Vec<CellRect> = vec![(90.0, 640.0, 300.0, 660.0), (300.0, 640.0, 410.0, 660.0), (410.0, 640.0, 520.0, 660.0)];
    let lines = vec![
        vec![span("Item", 170.0, 647.0), span("2024", 340.0, 647.0), span("2023", 450.0, 647.0)],
        right_aligned(630.0, &[("Alpha", 130.0), ("1.0", 395.0), ("2.0", 505.0)]),
        vec![span("Total of the sample items, net", 97.0, 616.0)],
        right_aligned(607.0, &[("of placeholder claims", 200.0), ("3.0", 395.0), ("4.0", 505.0)]),
        right_aligned(593.0, &[("Beta", 120.0), ("5.0", 395.0), ("6.0", 505.0)]),
    ];
    let rules: Vec<(f64, f64, f64)> = [639.5, 625.5, 602.5, 588.5].iter().map(|&y| (y, 90.5, 519.5)).collect();
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 3)], &rects, &rules, true);
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].rows[1..].to_vec(),
        vec![
            strs(&["Alpha", "1.0", "2.0"]),
            strs(&["Total of the sample items, net of placeholder claims", "3.0", "4.0"]),
            strs(&["Beta", "5.0", "6.0"]),
        ]
    );
}

#[test]
fn three_header_levels_give_two_group_rows() {
    let rects: Vec<CellRect> = vec![
        (90.0, 600.0, 200.0, 660.0),
        (200.0, 645.0, 520.0, 660.0),
        (200.0, 630.0, 410.0, 644.9),
        (200.0, 600.0, 300.0, 629.9),
        (300.0, 600.0, 410.0, 629.9),
        (410.0, 600.0, 520.0, 644.9),
    ];
    let mut lines = vec![
        vec![span("Supplying funds", 330.0, 650.0)],
        vec![span("Bank credit", 285.0, 635.0)],
        vec![span("Period", 130.0, 620.0), span("Securities", 230.0, 615.0), span("Float", 345.0, 615.0), span("Gold", 455.0, 615.0)],
    ];
    for k in 0..3 {
        let y = 590.0 - 14.0 * k as f64;
        lines.push(right_aligned(y, &[("Jan", 110.0), ("10.0", 290.0), ("2.0", 400.0), ("3.0", 510.0)]));
    }
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 5, 4)], &rects, &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[0], strs(&["", "Supplying funds", "", ""]));
    assert_eq!(out[0].rows[1], strs(&["", "Bank credit", "", ""]));
    assert_eq!(out[0].rows[2], strs(&["Period", "Securities", "Float", "Gold"]));
    assert_eq!(out[0].rows[3], strs(&["Jan", "10.0", "2.0", "3.0"]));
}

#[test]
fn a_fully_boxed_grid_is_left_to_the_frame_model() {
    // Every body row is drawn as boxed cells too: the header row's cells
    // touch the row below, so this is a boxed grid, not a drawn header.
    let lines = two_level_lines();
    let mut rects = two_level_rects();
    for k in 0..3 {
        let top = 640.0 - 14.0 * k as f64;
        for c in 0..6 {
            rects.push((EDGES[c], top - 14.0, EDGES[c + 1], top));
        }
    }
    let seed = generic_hit(3, 5, 6);
    let out = apply_header_grid_model(&lines, vec![seed.clone()], &rects, &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows, seed.rows, "the generic result is kept");
}

#[test]
fn a_header_grid_without_a_table_below_is_left_alone() {
    let lines = two_level_lines();
    let out = apply_header_grid_model(&lines, Vec::new(), &two_level_rects(), &[], true);
    assert!(out.is_empty(), "no table is invented from a shaded header alone");
}

#[test]
fn a_hit_reaching_above_the_header_keeps_the_generic_result() {
    let mut lines = vec![vec![span("Alpha", 97.0, 690.0), span("1.0", 300.0, 690.0)]];
    lines.extend(two_level_lines());
    let seed = generic_hit(0, 6, 6);
    let out = apply_header_grid_model(&lines, vec![seed.clone()], &two_level_rects(), &[], true);
    assert_eq!(out[0].rows, seed.rows);
}

#[test]
fn component_and_total_columns_stay_apart_when_no_row_fills_both() {
    // Components and totals under one year are never on the same line.
    let rects: Vec<CellRect> = vec![(90.0, 640.0, 270.0, 660.0), (270.0, 640.0, 395.0, 660.0), (395.0, 640.0, 520.0, 660.0)];
    let mut lines = vec![vec![span("Item", 170.0, 647.0), span("2024", 325.0, 647.0), span("2023", 450.0, 647.0)]];
    let rows: [(&str, &[(&str, f64)]); 4] = [
        ("Cash", &[("5.7", 320.0), ("1.2", 445.0)]),
        ("Loans", &[("4.5", 320.0), ("5.3", 445.0)]),
        ("Total", &[("10.2", 380.0), ("6.5", 505.0)]),
        ("Equity", &[("14.0", 380.0), ("9.6", 505.0)]),
    ];
    for (k, (label, cells)) in rows.iter().enumerate() {
        let y = 630.0 - 14.0 * k as f64;
        let mut line = vec![span(label, 97.0, y)];
        line.extend(right_aligned(y, cells));
        lines.push(line);
    }
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 5)], &rects, &[], true);
    assert_eq!(out[0].rows[0], strs(&["Item", "2024", "", "2023", ""]));
    assert_eq!(out[0].rows[1], strs(&["Cash", "5.7", "", "1.2", ""]));
    assert_eq!(out[0].rows[3], strs(&["Total", "", "10.2", "", "6.5"]));
}

#[test]
fn a_raised_footnote_marker_in_a_header_cell_follows_its_word() {
    let rects: Vec<CellRect> = vec![(90.0, 600.0, 200.0, 640.0), (200.0, 600.0, 300.0, 640.0), (300.0, 600.0, 400.0, 640.0)];
    let mut mark = span("1", 0.0, 0.0);
    mark.size = 5.0;
    mark.advance = 2.5;
    // "Securities held" over "outright" with a raised "1" after "outright".
    let outright_x1 = 230.0 + 0.5 * SIZE * 8.0;
    let mut lines = vec![
        vec![span("Item", 130.0, 620.0), span("Securities held", 215.0, 620.0), span("Total", 330.0, 620.0)],
        vec![Span { x: outright_x1, y: 613.0, ..mark.clone() }],
        vec![span("outright", 230.0, 610.0)],
    ];
    for k in 0..2 {
        lines.push(right_aligned(590.0 - 14.0 * k as f64, &[("Jan", 120.0), ("1.0", 290.0), ("2.0", 390.0)]));
    }
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 4, 3)], &rects, &[], true);
    assert_eq!(out[0].rows[0], strs(&["Item", "Securities held outright$^{1}$", "Total"]));
    let plain = apply_header_grid_model(&lines, vec![generic_hit(3, 4, 3)], &rects, &[], false);
    assert_eq!(plain[0].rows[0][1], "Securities held outright1");
}

#[test]
fn a_footnote_marker_sharing_a_line_with_other_labels_still_attaches() {
    let rects: Vec<CellRect> = vec![(90.0, 600.0, 200.0, 640.0), (200.0, 600.0, 300.0, 640.0), (300.0, 600.0, 400.0, 640.0)];
    let mut mark = span("2", 0.0, 0.0);
    mark.size = 5.0;
    mark.advance = 2.5;
    let days_x1 = 210.0 + 0.5 * SIZE * 5.0;
    let mut lines = vec![
        // The marker is grouped with the neighbouring cells' labels.
        vec![span("Item", 130.0, 622.0), Span { x: days_x1, y: 620.0, ..mark.clone() }, span("Total", 330.0, 622.0)],
        vec![span("days)", 210.0, 617.0)],
    ];
    for k in 0..2 {
        lines.push(right_aligned(590.0 - 14.0 * k as f64, &[("Jan", 120.0), ("1.0", 290.0), ("2.0", 390.0)]));
    }
    let out = apply_header_grid_model(&lines, vec![generic_hit(2, 3, 3)], &rects, &[], false);
    assert_eq!(out[0].rows[0], strs(&["Item", "days)2", "Total"]));
}

#[test]
fn a_table_wholly_above_the_header_does_not_block_the_rebuild() {
    // Another table ends well above this grid's header.
    let mut lines = vec![
        vec![span("Other", 97.0, 760.0), span("1.0", 300.0, 760.0)],
        vec![span("Table", 97.0, 746.0), span("2.0", 300.0, 746.0)],
        vec![span("Caption of the next table", 97.0, 700.0)],
    ];
    lines.extend(two_level_lines());
    let above = TableHit { start: 0, end: 1, rows: vec![vec!["Other".into(), "1.0".into()]], bbox: BoundingBox::new(95.0, 740.0, 505.0, 770.0) };
    let out = apply_header_grid_model(&lines, vec![above, generic_hit(6, 8, 6)], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 2);
    assert_eq!((out[1].start, out[1].end), (3, 8));
    assert_eq!(out[1].rows[0], strs(&["", "", "", "", "Percent change", ""]));
}

#[test]
fn a_section_label_line_between_two_hits_stays_in_the_table() {
    let mut lines = two_level_lines();
    let gamma = lines.pop().expect("three body rows");
    lines.push(vec![span("Section label", 97.0, 605.0)]);
    lines.push(gamma.into_iter().map(|s| Span { y: 591.0, ..s }).collect());
    lines.push(right_aligned(577.0, &[("Delta", 125.0), ("1", 293.0), ("2", 348.0), ("3", 403.0), ("0.1", 458.0), ("0.2", 508.0)]));
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 4, 6), generic_hit(6, 7, 6)], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 1, "one table across the label line");
    assert_eq!((out[0].start, out[0].end), (0, 7));
    assert_eq!(out[0].rows[4], strs(&["Section label", "", "", "", "", ""]));
}

#[test]
fn a_footnote_block_under_the_table_stays_a_separate_table() {
    // Notes set straight under the body, found by the generic passes as a
    // two-column marker/prose table of their own.
    let mut lines = two_level_lines();
    lines.push(vec![span("1", 92.0, 585.0), span("Includes cash services.", 100.0, 585.0)]);
    let mut note = vec![span("2", 92.0, 577.0)];
    note.extend(prose(100.0, 577.0, "Includes expenses of the priced services, including all of them"));
    lines.push(note);
    let notes = TableHit {
        start: 6,
        end: 7,
        rows: vec![strs(&["1", "Includes cash services."]), strs(&["2", "Includes expenses of the priced services, including all of them"])],
        bbox: BoundingBox::new(90.0, 570.0, 520.0, 590.0),
    };
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 5, 6), notes.clone()], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 2, "the notes are not pulled into the rebuilt table");
    assert_eq!((out[0].start, out[0].end), (0, 5));
    assert_eq!(out[1].rows, notes.rows);
}

#[test]
fn a_body_line_running_across_columns_stays_one_cell() {
    let mut lines = two_level_lines();
    let gamma = lines.pop().expect("three body rows");
    lines.push(prose(97.0, 605.0, "Series break: data before 2023 are not comparable with later years"));
    lines.push(gamma.into_iter().map(|s| Span { y: 591.0, ..s }).collect());
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 6, 6)], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[4], strs(&["Series break: data before 2023 are not comparable with later years", "", "", "", "", ""]));
    assert_eq!(out[0].rows[5], strs(&["Gamma", "209,917", "193,317", "196,052", "8.6", "-1.4"]));
}

#[test]
fn two_value_lines_inside_one_ruled_band_stay_two_rows() {
    let rects: Vec<CellRect> = vec![(90.0, 640.0, 300.0, 660.0), (300.0, 640.0, 410.0, 660.0), (410.0, 640.0, 520.0, 660.0)];
    let lines = vec![
        vec![span("Item", 170.0, 647.0), span("2024", 340.0, 647.0), span("2023", 450.0, 647.0)],
        right_aligned(630.0, &[("Alpha", 130.0), ("1.0", 395.0), ("2.0", 505.0)]),
        right_aligned(616.0, &[("Beta", 120.0), ("3.0", 395.0), ("4.0", 505.0)]),
    ];
    // One band holds both lines: no rule between them.
    let rules: Vec<(f64, f64, f64)> = [639.5, 611.5].iter().map(|&y| (y, 90.5, 519.5)).collect();
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 2, 3)], &rects, &rules, true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[1..].to_vec(), vec![strs(&["Alpha", "1.0", "2.0"]), strs(&["Beta", "3.0", "4.0"])]);
}

#[test]
fn a_header_line_reaching_outside_the_grid_keeps_the_generic_result() {
    let mut lines = two_level_lines();
    lines[1].push(span("Margin", 560.0, 651.0));
    let seed = generic_hit(3, 5, 6);
    let out = apply_header_grid_model(&lines, vec![seed.clone()], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows, seed.rows, "the generic result is kept");
}

#[test]
fn label_only_notes_under_the_table_stay_out_of_it() {
    // Short notes, each inside the label column: nothing runs across the
    // columns, but no line sets a value apart from its label either.
    let mut lines = two_level_lines();
    lines.push(vec![span("1", 92.0, 585.0), span("Includes cash services.", 100.0, 585.0)]);
    lines.push(vec![span("2", 92.0, 577.0), span("Excludes the Board.", 100.0, 577.0)]);
    let notes = TableHit { start: 6, end: 7, rows: vec![strs(&["1", "a"]), strs(&["2", "b"])], bbox: BoundingBox::new(90.0, 570.0, 250.0, 590.0) };
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 5, 6), notes.clone()], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].rows, notes.rows);
}

#[test]
fn a_note_with_years_running_across_the_columns_stays_out_of_the_table() {
    // The note's years fall under value columns, but its text runs across them.
    let mut lines = two_level_lines();
    lines.push(prose(97.0, 585.0, "Note: all amounts shown in the table for the reporting years 2024 and 2023 exclude the pension costs of the Board."));
    lines.push(prose(97.0, 577.0, "Components may not sum to totals because of rounding."));
    let notes = TableHit { start: 6, end: 7, rows: vec![strs(&["Note", "a"]), strs(&["b", ""])], bbox: BoundingBox::new(90.0, 570.0, 520.0, 590.0) };
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 5, 6), notes.clone()], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].rows, notes.rows);
}

#[test]
fn close_set_negatives_and_markers_in_a_later_part_still_join_the_table() {
    // Wide negatives with an en-dash sign and "*" markers set close to their
    // neighbours are values, not text running across the columns.
    let mut lines = two_level_lines();
    let gamma = lines.pop().expect("three body rows");
    lines.push(vec![span("Section label", 97.0, 605.0)]);
    lines.push(gamma.into_iter().map(|s| Span { y: 591.0, ..s }).collect());
    lines.push(right_aligned(577.0, &[("Delta", 125.0), ("–233,617", 293.0), ("–150,680", 328.0), ("*", 403.0), ("*", 406.0), ("0.2", 508.0)]));
    let out = apply_header_grid_model(&lines, vec![generic_hit(3, 4, 6), generic_hit(6, 7, 6)], &two_level_rects(), &[], true);
    assert_eq!(out.len(), 1, "one table across the label line");
    assert_eq!((out[0].start, out[0].end), (0, 7));
    assert_eq!(out[0].rows[6][..3].to_vec(), strs(&["Delta", "–233,617", "–150,680"]));
}

/// Header cells of a four-column grid (label, definition, count, total)
/// whose body is unruled text set against the drawn column edges.
fn definition_rects() -> Vec<CellRect> {
    [90.0, 233.0, 377.0, 449.0, 521.0].windows(2).map(|e| (e[0], 640.0, e[1], 660.0)).collect()
}

/// A label that runs out half an em before the definition column, whose
/// definition starts on that column's text edge (234), as every other row's
/// definition does: two cells, not one run of text across the column edge.
#[test]
fn a_cell_starting_on_its_column_text_edge_is_not_text_running_across() {
    let lines = vec![
        vec![span("Portfolio", 140.0, 650.0), span("Definition", 290.0, 650.0), span("Number", 400.0, 650.0), span("Total", 470.0, 650.0)],
        [prose(97.0, 630.0, "Regional banking"), prose(234.0, 630.0, "Total assets between"), right_aligned(630.0, &[("105*", 420.0), ("2.9", 490.0)])].concat(),
        [prose(104.0, 616.0, "State member banks"), prose(234.5, 616.0, "SMBs within RBO"), right_aligned(616.0, &[("42", 420.0), ("1.1", 490.0)])].concat(),
        [vec![span("savings and loan", 170.9, 602.0)], prose(234.0, 602.0, "SLHCs primarily"), right_aligned(602.0, &[("5", 420.0), ("0.5", 490.0)])].concat(),
        [prose(97.0, 592.0, "holding companies"), prose(234.2, 592.0, "activities")].concat(),
    ];
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 4)], &definition_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[3], strs(&["savings and loan", "SLHCs primarily", "5", "0.5"]), "{:?}", out[0].rows);
    assert_eq!(out[0].rows[4], strs(&["holding companies", "activities", "", ""]));
}

/// A note running across the columns whose word after the edge does not start
/// on the column's text edge stays one cell.
#[test]
fn text_crossing_off_the_column_text_edge_stays_one_cell() {
    let lines = vec![
        vec![span("Portfolio", 140.0, 650.0), span("Definition", 290.0, 650.0), span("Number", 400.0, 650.0), span("Total", 470.0, 650.0)],
        [prose(97.0, 630.0, "Regional banking"), prose(234.0, 630.0, "Total assets between"), right_aligned(630.0, &[("105*", 420.0), ("2.9", 490.0)])].concat(),
        [prose(104.0, 616.0, "State member banks"), prose(234.5, 616.0, "SMBs within RBO"), right_aligned(616.0, &[("42", 420.0), ("1.1", 490.0)])].concat(),
        [vec![span("savings and loan", 172.9, 602.0)], prose(237.0, 602.0, "SLHCs primarily"), right_aligned(602.0, &[("5", 420.0), ("0.5", 490.0)])].concat(),
        [prose(97.0, 592.0, "holding companies"), prose(234.2, 592.0, "activities")].concat(),
    ];
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 4)], &definition_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[3], strs(&["savings and loan SLHCs primarily", "", "5", "0.5"]), "{:?}", out[0].rows);
}

/// One other line starting where the crossing word starts is no text edge:
/// the edge is a start the column's lines share.
#[test]
fn one_line_starting_there_is_no_column_text_edge() {
    let lines = vec![
        vec![span("Portfolio", 140.0, 650.0), span("Definition", 290.0, 650.0), span("Number", 400.0, 650.0), span("Total", 470.0, 650.0)],
        [prose(97.0, 630.0, "Regional banking"), prose(234.0, 630.0, "Total assets between"), right_aligned(630.0, &[("105*", 420.0), ("2.9", 490.0)])].concat(),
        [prose(104.0, 616.0, "State member banks"), prose(234.5, 616.0, "SMBs within RBO"), right_aligned(616.0, &[("42", 420.0), ("1.1", 490.0)])].concat(),
        [vec![span("savings and loan", 172.9, 602.0)], prose(237.0, 602.0, "SLHCs primarily"), right_aligned(602.0, &[("5", 420.0), ("0.5", 490.0)])].concat(),
        [prose(97.0, 592.0, "holding companies"), prose(237.0, 592.0, "activities")].concat(),
    ];
    let out = apply_header_grid_model(&lines, vec![generic_hit(1, 4, 4)], &definition_rects(), &[], true);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rows[3], strs(&["savings and loan SLHCs primarily", "", "5", "0.5"]), "{:?}", out[0].rows);
}
