// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;
use crate::layout::glyph_stream::InkBox;
use crate::layout::tables::value_marks::number_join;

fn sp(text: &str, x: f64, y: f64, advance: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: 10.0,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

type Rules = Vec<(f64, f64, f64)>;

/// Column rules at x = 0, 100, 200, 300 and row rules at y = 0, 20, 40, 60,
/// 80, as `(verticals, horizontals)`.
fn grid() -> (Rules, Rules) {
    let v = (0..4).map(|k| (100.0 * k as f64, 0.0, 80.0)).collect();
    let h = (0..5).map(|k| (20.0 * k as f64, 0.0, 300.0)).collect();
    (v, h)
}

/// Four rows of three words, one in each cell of [`grid`].
fn words() -> Vec<Vec<Span>> {
    let rows = [["Tool", "Use", "Place"], ["awl", "pierce", "shelf"], ["plane", "smooth", "bench"], ["saw", "cut", "wall"]];
    rows.iter()
        .enumerate()
        .map(|(r, row)| row.iter().enumerate().map(|(c, w)| sp(w, 100.0 * c as f64 + 5.0, 66.0 - 20.0 * r as f64, 30.0)).collect())
        .collect()
}

fn areas(lines: &[Vec<Span>], (v, h): &(Rules, Rules)) -> Vec<TableArea> {
    closed_table_areas(lines, v, h, &[])
}

#[test]
fn every_cell_of_words_is_read() {
    let hits = apply_closed_grid_model(&words(), Vec::new(), &areas(&words(), &grid()));
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].start, hits[0].end), (0, 3));
    assert_eq!(hits[0].rows[2], ["plane", "smooth", "bench"]);
}

#[test]
fn text_across_a_column_rule_refuses_the_grid() {
    let mut lines = words();
    lines[1][0] = sp("awl and other small pointed tools", 5.0, 46.0, 130.0);
    lines[1].remove(1);
    assert!(areas(&lines, &grid()).is_empty());
}

#[test]
fn a_word_cut_by_a_rule_refuses_the_grid() {
    let mut lines = words();
    lines[2][0] = sp("smoo", 72.0, 26.0, 28.0);
    lines[2][1] = sp("thing", 100.0, 26.0, 30.0);
    assert!(areas(&lines, &grid()).is_empty());
}

#[test]
fn text_in_an_open_square_refuses_the_grid() {
    // The right border stops above the last row: its last cell is open.
    let (mut v, h) = grid();
    v[3].1 = 20.0;
    let lines = words();
    assert!(areas(&lines, &(v.clone(), h.clone())).is_empty());
    let mut empty = lines;
    empty[3].pop();
    assert_eq!(areas(&empty, &(v, h)).len(), 1);
}

#[test]
fn text_in_one_column_or_two_rows_is_no_table() {
    let one: Vec<Vec<Span>> = words().into_iter().map(|l| l[..1].to_vec()).collect();
    assert!(areas(&one, &grid()).is_empty());
    assert!(areas(&words()[..2], &grid()).is_empty());
}

#[test]
fn only_one_of_left_and_right_may_be_drawn_without_a_stroke() {
    let (v, h) = grid();
    assert_eq!(areas(&words(), &(v[1..].to_vec(), h.clone())).len(), 1);
    assert!(areas(&words(), &(v[1..3].to_vec(), h)).is_empty());
}

#[test]
fn a_hit_with_text_beside_the_grid_stays() {
    // Row labels outside the box: the grid is a block inside a wider table.
    let mut lines = words();
    for (l, label) in lines.iter_mut().zip(["", "one", "two", "three"]) {
        l.insert(0, sp(label, -60.0, l[0].y, 20.0));
    }
    let wide = TableHit { start: 0, end: 3, rows: vec![vec![String::new(); 4]; 4], bbox: BoundingBox::new(-60.0, 6.0, 300.0, 66.0) };
    let found = areas(&lines, &grid());
    assert_eq!(found.len(), 1);
    let hits = apply_closed_grid_model(&lines, vec![wide], &found);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].rows[0].len(), 4);
}

#[test]
fn an_overlapping_hit_inside_the_grid_is_replaced_and_others_stay() {
    let hit = |start, end, x0, x1| TableHit { start, end, rows: vec![vec!["?".to_string(); 2]; 2], bbox: BoundingBox::new(x0, 0.0, x1, 80.0) };
    let before = vec![hit(1, 2, 0.0, 180.0), hit(1, 2, 320.0, 400.0)];
    let hits = apply_closed_grid_model(&words(), before, &areas(&words(), &grid()));
    let widths: Vec<usize> = hits.iter().map(|h| h.rows[0].len()).collect();
    assert_eq!(widths, [3, 2]);
}

#[test]
fn an_empty_column_stays_only_when_ruled_off_in_several_rows() {
    // A fourth column without text.
    let (mut v, mut h) = grid();
    v.push((340.0, 0.0, 80.0));
    h.iter_mut().for_each(|r| r.2 = 340.0);
    let width = |rules: &(Rules, Rules)| apply_closed_grid_model(&words(), Vec::new(), &areas(&words(), rules))[0].rows[0].len();
    assert_eq!(width(&(v.clone(), h.clone())), 4);
    // The gap of a double rule.
    v[4].0 = 306.0;
    h.iter_mut().for_each(|r| r.2 = 306.0);
    assert_eq!(width(&(v, h)), 3);
    // A box around one cell's text draws a column line in one row only.
    let (mut v, h) = grid();
    v.push((250.0, 20.0, 40.0));
    assert_eq!(width(&(v, h)), 3);
}

#[test]
fn an_area_knows_its_rules_and_its_extent() {
    let found = areas(&words(), &grid());
    let ink = |x0, y0, x1, y1| InkBox { x0, y0, x1, y1 };
    assert!(found[0].draws(&ink(0.0, 20.0, 300.0, 20.5)) && found[0].draws(&ink(100.0, 40.0, 200.0, 60.0)));
    assert!(!found[0].draws(&ink(120.0, 0.0, 140.0, 55.0)));
    assert_eq!(found[0].across(30.0), Some((0.0, 300.0)));
    assert_eq!(found[0].across(90.0), None);
}

#[test]
fn rows_of_text_in_one_cell_each_are_no_table() {
    let mut lines = words();
    for (l, c) in lines[1..].iter_mut().zip([0, 1, 2]) {
        *l = vec![l[c].clone()];
    }
    assert!(areas(&lines, &grid()).is_empty());
}

#[test]
fn a_row_without_column_rules_is_read_under_the_columns() {
    // The inner column rules stop above the last row.
    let (mut v, h) = grid();
    (v[1].1, v[2].1) = (20.0, 20.0);
    let read = |lines: &[Vec<Span>]| apply_closed_grid_model(lines, Vec::new(), &areas(lines, &(v.clone(), h.clone())))[0].rows[3].clone();
    assert_eq!(read(&words()), ["saw", "cut", "wall"]);
    // Running text there is one cell's.
    let mut lines = words();
    lines[3] = vec![sp("all tools", 5.0, 6.0, 45.0), sp("are oiled", 53.0, 6.0, 45.0), sp("in May", 101.0, 6.0, 30.0)];
    assert_eq!(read(&lines), ["all tools are oiled in May", "", ""]);
}

fn read(lines: &[Vec<Span>], rules: &(Rules, Rules)) -> Vec<Vec<String>> {
    apply_closed_grid_model(lines, Vec::new(), &areas(lines, rules)).remove(0).rows
}

#[test]
fn several_labels_beside_values_in_one_drawn_row_are_rows() {
    let mut lines = words();
    lines[2] = vec![sp("plane", 5.0, 31.0, 30.0), sp("12", 105.0, 31.0, 10.0)];
    assert_eq!(read(&lines, &grid()).len(), 4);
    lines.insert(3, vec![sp("Rasp", 5.0, 22.0, 30.0), sp("15", 105.0, 22.0, 10.0)]);
    let rows = read(&lines, &grid());
    assert_eq!((rows.len(), &rows[2][1], &rows[3][0], &rows[3][1]), (5, &"12".to_string(), &"Rasp".to_string(), &"15".to_string()));
}

#[test]
fn cells_running_in_step_line_by_line_are_rows() {
    let band = |n: usize| {
        let (v, mut h) = grid();
        h[0].0 = -20.0;
        let mut lines = words();
        for k in 1..n {
            let y = 6.0 - 10.0 * k as f64;
            lines.push((0..3).map(|c| sp("more", 100.0 * c as f64 + 5.0, y, 30.0)).collect());
        }
        read(&lines, &(v.into_iter().map(|r| (r.0, -20.0, r.2)).collect(), h)).len()
    };
    assert_eq!((band(1), band(2), band(3)), (4, 4, 6));
}

#[test]
fn row_rules_running_past_the_last_column_rule_leave_the_grid_open() {
    let (v, mut h) = grid();
    h[1].2 = 380.0;
    assert_eq!(areas(&words(), &(v.clone(), h.clone())).len(), 1);
    h[3].2 = 360.0;
    assert!(areas(&words(), &(v, h)).is_empty());
}

#[test]
fn an_area_that_is_no_rectangle_holds_no_cell_text() {
    // Two missing sides join three squares into an L.
    let (_, h) = grid();
    let v = vec![(0.0, 0.0, 80.0), (100.0, 0.0, 40.0), (100.0, 60.0, 80.0), (200.0, 0.0, 80.0), (300.0, 0.0, 80.0)];
    let h: Rules = h.into_iter().flat_map(|r| if r.0 == 40.0 { vec![(40.0, 100.0, 300.0)] } else { vec![r] }).collect();
    let mut lines = words();
    assert!(areas(&lines, &(v.clone(), h.clone())).is_empty());
    lines[1].drain(..2);
    lines[2].remove(0);
    lines.push(vec![sp("rag", 5.0, -30.0, 20.0)]);
    let empty_corner = areas(&lines, &(v, h));
    assert_eq!(empty_corner.len(), 1);
}

#[test]
fn padded_cells_painted_on_a_larger_box_stay_cells() {
    let lines = words();
    let mut boxes = vec![(-10.0, 0.0, 310.0, 80.0)];
    for r in 0..4 {
        boxes.extend((0..3).map(|c| (100.0 * c as f64, 20.0 * r as f64, 100.0 * (c + 1) as f64, 20.0 * (r + 1) as f64)));
    }
    let found = closed_table_areas(&lines, &[], &[], &boxes);
    let hits = apply_closed_grid_model(&lines, Vec::new(), &found);
    assert_eq!(hits[0].rows[1], ["awl", "pierce", "shelf"]);
}

#[test]
fn a_closed_grid_is_not_split_into_reading_columns() {
    use crate::layout::reading_order::split_side_by_side_around;
    let prose = ["the pad was set before the", "buckle was closed by hand and", "so the frame could not move", "until both straps were cut."];
    // The first row heads the columns; every other cell is a paragraph.
    let line = |k: usize| [5.0, 215.0].into_iter().map(move |x| sp(prose[k % 4], x, 190.0 - 12.0 * k as f64 - 2.0 * (k / 4) as f64, 150.0)).collect();
    let mut lines: Vec<Vec<Span>> = (4..16).map(line).collect();
    lines.insert(0, vec![sp("What was done", 5.0, 164.0, 70.0), sp("What came of it", 215.0, 164.0, 75.0)]);
    let v = [0.0, 200.0, 400.0].map(|x| (x, 0.0, 200.0));
    let h = [0.0, 50.0, 100.0, 150.0, 200.0].map(|y| (y, 0.0, 400.0));
    let tables = closed_table_areas(&lines, &v, &h, &[]);
    assert_eq!(tables.len(), 1);
    assert!(split_side_by_side_around(&lines, 800.0, &[], &[], &[]).is_some());
    assert!(split_side_by_side_around(&lines, 800.0, &[], &[], &tables).is_none());
}

#[test]
fn a_number_joins_a_value_by_its_size_and_height() {
    let after = |text: &str, size: f64, rise: f64| {
        let next = Span { size, ..sp(text, 10.0, rise, 5.0) };
        number_join(&sp("4", 4.0, 0.0, 6.0), &next)
    };
    assert_eq!(after("13", 6.0, 4.0), Some('^'));
    assert_eq!(after("13", 10.0, 4.0), Some(' '));
    assert_eq!(after("13", 6.0, -3.0), Some(' '));
    assert_eq!(after("13", 6.0, 0.0), None);
    assert_eq!(after("th", 6.0, 4.0), None);
    // A year's note number is rendered by the footnote pass.
    let note = Span { size: 6.0, ..sp("2", 26.0, 4.0, 3.0) };
    assert_eq!(number_join(&sp("2021", 4.0, 0.0, 22.0), &note), None);
}

#[test]
fn only_one_line_of_columns_above_the_grid_is_its_header() {
    let above = |heads: Vec<Vec<Span>>| {
        let n = heads.len();
        let lines: Vec<Vec<Span>> = heads.into_iter().chain(words()).collect();
        let hit = TableHit { start: 0, end: lines.len() - 1, rows: vec![vec![String::new(); 2]; lines.len()], bbox: BoundingBox::new(0.0, 6.0, 300.0, 110.0) };
        let hits = apply_closed_grid_model(&lines, vec![hit], &areas(&lines, &grid()));
        assert_eq!(hits.len(), 1);
        (hits[0].start, hits[0].rows[0].len(), hits[0].rows.len(), n)
    };
    let row = |y: f64| vec![sp("Kind", 5.0, y, 20.0), sp("Work", 105.0, y, 20.0)];
    assert_eq!(above(vec![row(84.0)]), (0, 3, 5, 1));
    // Two header lines: the pass that read them keeps its table.
    assert_eq!(above(vec![row(96.0), row(84.0)]), (0, 2, 6, 2));
    // A title running across the columns is no row of theirs.
    assert_eq!(above(vec![vec![sp("All tools of the long shed", 5.0, 84.0, 150.0)]]), (1, 3, 4, 1));
    assert_eq!(above(vec![vec![sp("All tools of the shed", 5.0, 84.0, 130.0), sp("Page 4", 205.0, 84.0, 30.0)]]), (1, 3, 4, 1));
    // Nor is a line starting left of the grid.
    assert_eq!(above(vec![vec![sp("Kind", -40.0, 84.0, 20.0), sp("Work", 105.0, 84.0, 20.0)]]), (1, 3, 4, 1));
}

#[test]
fn an_exponent_read_as_a_line_of_its_own_returns_to_its_number() {
    // Raised far enough to be a visual line above its number's.
    let mut lines = words();
    lines[2][1] = sp("12·10", 105.0, 24.0, 28.0);
    lines[2].insert(2, sp("kg", 141.0, 24.0, 10.0));
    lines.insert(2, vec![Span { size: 6.0, ..sp("3", 133.5, 28.0, 3.3) }]);
    let read = |lines: &[Vec<Span>]| apply_closed_grid_model(lines, Vec::new(), &areas(lines, &grid()))[0].rows[2][1].clone();
    assert_eq!(read(&lines), "12·10^3 kg");
    // Blanks of the raised run part no word.
    lines[2].push(sp(" ", 110.0, 28.0, 3.0));
    assert_eq!(read(&lines), "12·10^3 kg");
    // A line of its own at a line's pitch, or over the same stretch, is one.
    lines[2] = vec![sp("over", 133.5, 35.0, 10.0)];
    assert_eq!(read(&lines), format!("over{CELL_LINE_BREAK_PENDING}12·10 kg"));
    lines[2] = vec![Span { size: 6.0, ..sp("over", 110.0, 28.0, 10.0) }];
    assert_eq!(read(&lines), format!("over{CELL_LINE_BREAK_PENDING}12·10 kg"));
}

/// One line of `texts`, each at its x, 5 pt to the character.
fn line(y: f64, texts: &[(f64, &str)]) -> Vec<Span> {
    texts.iter().map(|&(x, t)| sp(t, x, y, 5.0 * t.chars().count() as f64)).collect()
}

/// Two columns parted at x = 200, with row rules at `ys`.
fn two_columns(ys: &[f64]) -> (Rules, Rules) {
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    ([0.0, 200.0, 400.0].map(|x| (x, bottom, top)).to_vec(), ys.iter().map(|&y| (y, 0.0, 400.0)).collect())
}

#[test]
fn a_tall_row_of_many_records_is_a_table_and_one_of_many_lines_is_not() {
    let rules = two_columns(&[520.0, 500.0, 0.0]);
    let head = line(505.0, &[(5.0, "Tool"), (205.0, "Use")]);
    let mut records = vec![head.clone()];
    records.extend((0..30).map(|k| line(485.0 - 14.0 * k as f64, &[(5.0, "Oak plane"), (205.0, "12")])));
    let found = areas(&records, &rules);
    assert_eq!(apply_closed_grid_model(&records, Vec::new(), &found)[0].rows.len(), 31);
    // Names beside paragraphs: a framed page of text.
    let mut texts = vec![head];
    for k in 0..8 {
        let y = 485.0 - 56.0 * k as f64;
        texts.push(line(y, &[(5.0, "Oak plane"), (205.0, "Set the blade low and take thin")]));
        texts.extend((1..4).map(|l| line(y - 14.0 * l as f64, &[(205.0, "shavings off the board as you go")])));
    }
    assert!(areas(&texts, &rules).is_empty());
}

#[test]
fn columns_set_without_rules_are_no_evidence_of_a_drawn_table() {
    let (_, h) = grid();
    let v = vec![(0.0, 0.0, 80.0), (300.0, 0.0, 80.0)];
    // One drawn column; its last cell holds a stack of two open columns.
    let mut lines = vec![line(66.0, &[(5.0, "Tool"), (105.0, "Place")]), line(50.0, &[(5.0, "awl"), (105.0, "shelf")])];
    lines.extend((0..3).map(|k| line(13.0 - 5.0 * k as f64, &[(5.0, "plane"), (105.0, "bench")])));
    let drawn = drawn_grids(&h, &v, &[]).remove(0);
    let parted = with_inner_columns(&lines, drawn);
    assert_eq!((parted.ncols(), parted.drawn_col.clone()), (2, vec![0, 0]));
    assert!(areas(&lines, &(v, h)).is_empty());
}

#[test]
fn a_table_ends_with_the_last_line_joined_to_its_cells() {
    let mut lines = words();
    // The unit is set a little lower: a visual line of its own.
    lines.push(vec![sp("mm", 240.0, 3.0, 10.0)]);
    let hits = apply_closed_grid_model(&lines, Vec::new(), &areas(&lines, &grid()));
    assert_eq!((hits[0].end, hits[0].rows.len(), hits[0].rows[3][2].as_str()), (4, 4, "wall mm"));
}

#[test]
fn only_a_text_over_the_whole_width_is_left_out_as_a_description() {
    let rules = two_columns(&[160.0, 140.0, 120.0, 100.0, 40.0]);
    let mut lines: Vec<Vec<Span>> = [145.0, 125.0, 105.0].iter().map(|&y| line(y, &[(5.0, "Oak plane"), (205.0, "shelf")])).collect();
    lines.extend([85.0, 71.0, 57.0].map(|y| line(y, &[(205.0, "Keep the blade out of damp")])));
    let hits = apply_closed_grid_model(&lines, Vec::new(), &areas(&lines, &rules));
    assert_eq!((hits[0].rows.len(), hits[0].end), (4, 5));
}

#[test]
fn records_of_columns_no_gutter_parts_refuse_the_grid() {
    let rules = two_columns(&[100.0, 80.0, 0.0]);
    let read = |second: f64| {
        let mut lines = vec![line(85.0, &[(5.0, "Dose"), (205.0, "Sleep")])];
        lines.extend([("Low", 66.0), ("Mid", 52.0), ("High", 38.0)].map(|(t, y)| line(y, &[(5.0, t), (205.0, "1.82"), (second, "0.01")])));
        // A wide line stands in the way of the gutter.
        lines.push(line(24.0, &[(205.0, "(1.68, 4.72, 5.11)")]));
        areas(&lines, &rules).len()
    };
    assert_eq!((read(250.0), read(229.0)), (0, 1));
}

#[test]
fn text_in_columns_set_without_rules_goes_by_its_centre() {
    let drawn = drawn_grids(&grid().1, &[(0.0, 0.0, 80.0), (300.0, 0.0, 80.0)], &[]).remove(0);
    let parted = drawn.with_columns(&[(0, 100.0), (0, 200.0)]);
    let cols = |texts: &[(f64, &str)]| -> Vec<(usize, String)> {
        runs_by_column(&line(66.0, texts), &parted, &parted.cells[0]).into_iter().map(|(c, run)| (c, joined(&run))).collect()
    };
    let at = |c: usize, t: &str| (c, t.to_string());
    // A header wider than its column starts over the column before it.
    assert_eq!(cols(&[(5.0, "Tool"), (90.0, "Days of use"), (205.0, "Place")]), [at(0, "Tool"), at(1, "Days of use"), at(2, "Place")]);
    // A text alone is no header of a column: it starts in the first.
    assert_eq!(cols(&[(5.0, "All the tools of the long shed by the old harbour")]), [at(0, "All the tools of the long shed by the old harbour")]);
}

#[test]
fn labels_in_a_tall_cell_label_their_rows_however_they_start() {
    // No rules between the labels; each would also read as running on.
    let (v, _) = grid();
    let mut h: Rules = [0.0, 60.0, 80.0].map(|y| (y, 0.0, 300.0)).to_vec();
    h.extend([20.0, 40.0].map(|y| (y, 100.0, 300.0)));
    let mut lines = words();
    for (k, label) in ["boring of hulls", "bracing of hulls", "caulking of hulls"].into_iter().enumerate() {
        lines[k + 1][0] = sp(label, 5.0, 46.0 - 20.0 * k as f64, 85.0);
    }
    let hits = apply_closed_grid_model(&lines, Vec::new(), &areas(&lines, &(v, h)));
    assert_eq!((hits[0].rows[1][0].as_str(), hits[0].rows[3][0].as_str(), hits[0].rows.len()), ("boring of hulls", "caulking of hulls", 4));
}

/// A box inside a larger one is a highlight when it starts with its text,
/// whether the page holds more text than boxes or more boxes than text.
#[test]
fn a_box_hugging_its_text_inside_a_larger_box_is_a_highlight() {
    let (cell, hugging, padded) = ((0.0, 0.0, 100.0, 20.0), (10.0, 2.0, 40.0, 18.0), (54.0, 2.0, 90.0, 18.0));
    let alone = (200.0, 0.0, 240.0, 20.0);
    let boxes = [cell, hugging, padded, alone];
    let text = vec![sp("awl", 10.0, 7.0, 30.0), sp("saw", 60.0, 7.0, 25.0), sp("oak", 200.0, 7.0, 30.0)];
    let kept = vec![cell, padded, alone];
    assert_eq!(without_highlights(std::slice::from_ref(&text), &boxes), kept);
    let more = vec![sp("elm", 300.0, 7.0, 30.0); 4];
    assert_eq!(without_highlights(&[text, more], &boxes), kept);
}
