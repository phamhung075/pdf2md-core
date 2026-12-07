// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column-numbered tables: the `(1) ... (n)` row states the columns; the
//! header band above and the body below are cut on them.

use super::*;
use crate::models::BoundingBox;

/// Average glyph advance used to size synthetic words (em fraction).
const GLYPH_EM: f64 = 0.55;
const SIZE: f64 = 7.0;
const PITCH: f64 = 11.0;
const CAPTION_SIZE: f64 = 10.0;
const CENTRES: [f64; 3] = [260.0, 330.0, 400.0];

fn word(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = GLYPH_EM * size * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn width(text: &str) -> f64 {
    GLYPH_EM * SIZE * text.chars().count() as f64
}

/// A line of `(text, x)` cells; a negative x is a right edge, a value of
/// `CENTRE + k` (k < 1) centres the text on that x.
fn line(cells: &[(&str, f64)], y: f64) -> Vec<Span> {
    cells.iter().map(|&(t, x)| word(t, if x < 0.0 { -x - width(t) } else { x }, y, SIZE)).collect()
}

fn centred(text: &str, centre: f64) -> (&str, f64) {
    (text, centre - 0.5 * width(text))
}

fn numbers(y: f64) -> Vec<Span> {
    let labels = ["(1)", "(2)", "(3)"];
    line(&labels.iter().zip(CENTRES).map(|(t, c)| centred(t, c)).collect::<Vec<_>>(), y)
}

fn values(label: &str, vals: [&str; 3], y: f64) -> Vec<Span> {
    let mut cells = vec![(label, 40.0)];
    cells.extend(vals.iter().zip(CENTRES).map(|(v, c)| (*v, -(c + 15.0))));
    line(&cells, y)
}

/// Caption, header band (stub label, a group label over columns 1-2, stacked
/// labels), number row, four body rows (one label-only section row), prose.
fn page() -> Vec<Vec<Span>> {
    vec![
        vec![word("Table 9. Placeholder counts by kind", 40.0, 760.0, CAPTION_SIZE)],
        line(&[centred("Placeholder group label", 295.0)], 740.0),
        line(&[("Kind", 60.0), centred("Total", CENTRES[0]), centred("Share", CENTRES[2])], 728.0),
        line(&[centred("Part", CENTRES[1]), centred("of total", CENTRES[2])], 720.0),
        numbers(708.0),
        values("All kinds", ["1,234", "567", "10.0"], 697.0),
        line(&[("Section label:", 40.0)], 697.0 - PITCH),
        values("First kind", ["1,000", "500", "8.1"], 697.0 - 2.0 * PITCH),
        values("Second kind", ["234", "67", "1.9"], 697.0 - 3.0 * PITCH),
        line(&[("[1] This placeholder footnote runs across the page as a full sentence of prose words.", 40.0)], 697.0 - 4.0 * PITCH),
    ]
}

fn fragment(start: usize, end: usize) -> TableHit {
    TableHit { start, end, rows: vec![vec!["x".into(), "1".into()]; end - start + 1], bbox: BoundingBox::new(0.0, 0.0, 1.0, 1.0) }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn br(a: &str, b: &str) -> String {
    format!("{a}{CELL_LINE_BREAK_PENDING}{b}")
}

#[test]
fn number_row_states_the_columns() {
    let cols = Columns::from_number_row(&numbers(700.0)).expect("a number row");
    assert_eq!(cols.ncols(), 4);
    assert_eq!(cols.number_row(), strs(&["", "(1)", "(2)", "(3)"]));
    let split = Columns::from_number_row(&line(&[("(1)", 100.0), ("(2)", 150.0), ("(7)", 200.0)], 700.0)).expect("rising numbers");
    assert_eq!(split.number_row(), strs(&["", "(1)", "(2)", "(7)"]));
    for bad in [vec![("(3)", 100.0), ("(2)", 200.0)], vec![("(2)", 100.0), ("(2)", 200.0)], vec![("(1)", 100.0)], vec![("(1)", 100.0), ("x", 200.0)], vec![("(0)", 100.0), ("(1)", 200.0)]] {
        assert!(Columns::from_number_row(&line(&bad, 700.0)).is_none(), "{bad:?} is not a number row");
    }
}

#[test]
fn fragments_are_replaced_by_one_table_with_header_band_and_number_row() {
    let lines = page();
    let out = apply_column_number_model(&lines, vec![fragment(5, 5), fragment(7, 8)]);
    assert_eq!(out.len(), 1, "{out:?}");
    let t = &out[0];
    assert_eq!((t.start, t.end), (1, 8), "header band through the last value row; caption and prose stay out");
    assert_eq!(t.rows[0], strs(&["", "Placeholder group label", "", ""]));
    assert_eq!(t.rows[1], vec!["Kind".to_string(), "Total".into(), "Part".into(), br("Share", "of total")]);
    assert_eq!(t.rows[2], strs(&["", "(1)", "(2)", "(3)"]));
    assert_eq!(t.rows[3], strs(&["All kinds", "1,234", "567", "10.0"]));
    assert_eq!(t.rows[4], strs(&["Section label:", "", "", ""]));
    assert_eq!(t.rows.len(), 7);
}

#[test]
fn wrapped_stub_label_joins_the_value_row_below_it() {
    let mut lines = page();
    lines[6] = line(&[("Wrapped placeholder", 40.0)], 697.0 - 1.3 * PITCH);
    let out = apply_column_number_model(&lines, Vec::new());
    assert_eq!(out[0].rows[4], strs(&["Wrapped placeholder First kind", "1,000", "500", "8.1"]));
}

#[test]
fn fragment_reaching_outside_the_region_is_left_alone() {
    let lines = page();
    let outside = fragment(0, 5);
    let out = apply_column_number_model(&lines, vec![outside.clone()]);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].start, out[0].end), (outside.start, outside.end));
}

#[test]
fn number_row_without_value_rows_is_not_a_table() {
    let mut lines = page();
    lines.truncate(6);
    assert!(apply_column_number_model(&lines, Vec::new()).is_empty(), "one value row is not enough");
}

#[test]
fn body_line_of_prose_is_not_cut_into_columns() {
    let cols = Columns::from_number_row(&numbers(700.0)).unwrap();
    let prose = line(&[("[1] This placeholder footnote runs across the page as a sentence.", 40.0)], 690.0);
    assert!(body_cells(&prose, &cols).is_none());
    let fused = line(&[("Kind", 40.0), ("1,000", 236.0), ("2,000", 306.0)], 690.0);
    assert_eq!(body_cells(&fused, &cols), Some(strs(&["Kind", "1,000", "2,000", ""])));
}

#[test]
fn band_line_with_data_values_is_not_a_header_line() {
    let cols = Columns::from_number_row(&numbers(700.0)).unwrap();
    assert!(band_cells(&values("Prior row", ["1,234", "567", "10.0"], 712.0), &cols).is_none());
    let years = line(&[centred("2031", CENTRES[0]), centred("2032", CENTRES[1])], 712.0);
    assert_eq!(band_cells(&years, &cols).map(|p| p.len()), Some(2));
}

/// Two column labels set close enough to read as one gutter cell are still
/// two labels when each fits a column of its own; a single label wider than
/// a column is a group label.
#[test]
fn close_labels_each_in_one_column_are_not_a_group_label() {
    let cols = Columns::from_number_row(&numbers(700.0)).unwrap();
    // "Part A" ends just inside column 2, "Part B" starts just inside column 3,
    // closer together than a gutter.
    let close = line(&[("Part A", -(CENTRES[1] + 28.0)), ("Part B", CENTRES[1] + 33.0)], 712.0);
    let placed = band_cells(&close, &cols).expect("a label line");
    assert_eq!(placed.iter().map(|p| (p.col, p.group)).collect::<Vec<_>>(), vec![(2, false), (3, false)], "{placed:?}");
    let group = line(&[centred("Placeholder group label", 0.5 * (CENTRES[1] + CENTRES[2]))], 712.0);
    let placed = band_cells(&group, &cols).expect("a label line");
    assert_eq!(placed.iter().map(|p| (p.col, p.group)).collect::<Vec<_>>(), vec![(2, true)], "{placed:?}");
}

/// `page()` with `extra` set at the body size just above the header band.
fn page_with_line_above_band(extra: Vec<Span>) -> Vec<Vec<Span>> {
    let mut lines = page();
    lines.insert(1, extra);
    lines
}

/// A body-size line right above the band that is not a column label (a units
/// note, a short caption, a prose paragraph's last line, a previous table's
/// total row) ends the band: it stays out of the table and its header cells.
#[test]
fn line_above_the_band_that_is_not_a_label_stays_out_of_the_header() {
    let above = 750.0;
    let cases: Vec<(&str, Vec<Span>)> = vec![
        ("centred units note", line(&[centred("(In thousands of dollars)", 330.0)], above)),
        ("right-aligned units note", line(&[("[Money amounts in thousands]", -(CENTRES[2] + 15.0))], above)),
        ("short caption", line(&[("Table 9", 40.0)], above)),
        ("prose tail", line(&[("of the year.", 40.0)], above)),
        ("previous total row", line(&[("Grand total", 40.0), ("9,999", -(CENTRES[2] + 15.0))], above)),
    ];
    let header = [strs(&["", "Placeholder group label", "", ""]), vec!["Kind".to_string(), "Total".into(), "Part".into(), br("Share", "of total")]];
    let wrong: Vec<String> = cases
        .into_iter()
        .filter_map(|(what, extra)| {
            let out = apply_column_number_model(&page_with_line_above_band(extra), Vec::new());
            let ok = out.len() == 1 && out[0].start == 2 && out[0].rows[..2] == header;
            (!ok).then(|| format!("{what}: {out:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "extra line taken into the header:\n{}", wrong.join("\n"));
}

/// A short label in one column whose text is bracketed is still a column
/// label (a units line under a single column's label), not a units note.
#[test]
fn bracketed_label_inside_one_column_stays_in_the_header() {
    let lines = page_with_line_above_band(line(&[centred("Amount", CENTRES[0])], 750.0));
    let mut lines = lines;
    lines.insert(2, line(&[centred("(dollars)", CENTRES[0])], 745.0));
    let out = apply_column_number_model(&lines, Vec::new());
    assert_eq!(out[0].start, 1, "{out:?}");
    assert!(out[0].rows.iter().any(|r| r[1].contains("(dollars)")), "{out:?}");
}
