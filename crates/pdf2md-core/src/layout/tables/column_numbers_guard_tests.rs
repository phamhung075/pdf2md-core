// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Limits of the statistical-annex reading (see the parent tests): block
//! titles, the band's rules, the table's right edge and fragments running
//! on below the body. All content is synthetic placeholder text.

use super::*;

/// `lines` with a line inserted before the source note, one row pitch below
/// the last body row, and the note moved down by a row pitch.
fn with_line_before_note(make: impl Fn(f64) -> Vec<Span>) -> (Vec<Vec<Span>>, usize) {
    let mut lines = page();
    let at = lines.len() - 1;
    let y = lines[at - 1][0].y - ROW_PITCH;
    for s in lines[at].iter_mut() {
        s.y -= ROW_PITCH;
    }
    lines.insert(at, make(y));
    (lines, at)
}

/// `lines` with `line` between the body's blocks (before the 2024 rows) and
/// the rows below it moved down by a row pitch; returns its index.
fn with_line_in_body(line: impl Fn(f64) -> Vec<Span>) -> (Vec<Vec<Span>>, usize) {
    let mut lines = page();
    let at = lines.len() - 3;
    let y = lines[at - 1][0].y - ROW_PITCH;
    for l in lines[at..].iter_mut() {
        for s in l.iter_mut() {
            s.y -= ROW_PITCH;
        }
    }
    lines.insert(at, line(y));
    (lines, at)
}

/// A one-word block title (`Transactions`) centred across the value columns
/// is a section row with its label in the stub column, as a longer one is.
#[test]
fn one_word_block_title_is_a_section_row() {
    let (lines, _) = with_line_in_body(|y| vec![centred("Placeholders", mid(STUB_RULE, col_rule(6)), y)]);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    let section = rows.iter().find(|r| r.iter().any(|c| c == "Placeholders")).unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(section, &strs(&["Placeholders", "", "", "", "", "", ""]));
    assert_eq!(rows.len(), 4 + BODY.len() + 1, "{rows:?}");
}

/// The table's text runs from the stub labels to the last column's values.
fn table_centre() -> f64 {
    mid(STUB_X, RIGHTS[5])
}

/// A one-word block title narrower than a column, centred over the table
/// (stub labels to last values), is a section row too.
#[test]
fn one_word_title_centred_over_the_table_is_a_section_row() {
    let (lines, _) = with_line_in_body(|y| vec![centred("Flows", table_centre(), y)]);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    assert!(rows.contains(&strs(&["Flows", "", "", "", "", "", ""])), "{rows:?}");
}

/// A lone no-data mark set at the table's centre is a cell of its column.
#[test]
fn lone_mark_at_the_table_centre_stays_in_its_column() {
    let (lines, _) = with_line_in_body(|y| vec![centred("-", table_centre(), y)]);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].rows.iter().any(|r| r[0].is_empty() && r[1..].iter().filter(|c| *c == "-").count() == 1 && r.iter().filter(|c| !c.is_empty()).count() == 1), "{:?}", out[0].rows);
}

/// A word in one value column alone is that column's cell, not a title.
#[test]
fn one_word_in_one_value_column_stays_in_its_column() {
    let (lines, _) = with_line_in_body(|y| vec![right("n/a", RIGHTS[2], y)]);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].rows.iter().any(|r| r[3] == "n/a" && r[0].is_empty()), "{:?}", out[0].rows);
}

/// One span per word from `x`, as a PDF sets a run of words.
fn words_from(text: &str, x: f64, y: f64) -> Vec<Span> {
    let mut x = x;
    text.split(' ')
        .map(|w| {
            let s = word(w, x, y, SIZE);
            x += width(w) + width(" ");
            s
        })
        .collect()
}

fn ends_before(lines: &[Vec<Span>], at: usize) {
    let out = apply_column_number_model_with_rules(lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].end, at - 1, "the body ends above line {at}: {:?}", out[0].rows);
}

/// A run of words longer than a title set across the value columns is
/// prose: the body ends above it.
#[test]
fn long_run_across_the_value_columns_ends_the_body() {
    const PROSE_WORDS: usize = 17;
    let text = vec!["ab"; PROSE_WORDS].join(" ");
    let (lines, at) = with_line_in_body(|y| words_from(&text, mid(STUB_RULE, col_rule(6)) - 0.5 * width(&text), y));
    ends_before(&lines, at);
}

/// A run of words opening in the stub column and set across the value
/// columns is a full-width line of text, not a block title.
#[test]
fn run_from_the_stub_column_across_the_values_ends_the_body() {
    let (lines, at) = with_line_in_body(|y| words_from("Placeholder text over values", STUB_X, y));
    ends_before(&lines, at);
}

/// A run of words reaching past the table's right edge is no block title.
#[test]
fn run_past_the_right_edge_ends_the_body() {
    const PAST_RIGHT_PT: f64 = 30.0;
    let text = "Placeholder text beyond";
    let (lines, at) = with_line_in_body(|y| words_from(text, col_rule(6) + PAST_RIGHT_PT - width(text), y));
    ends_before(&lines, at);
}

/// The rules crossing the number row state the table's right edge: a label
/// reaching past the last column's rule is no label of the band, though it
/// ends within half a column of the last marker.
#[test]
fn label_past_the_right_rule_is_no_band_label() {
    const PAST_RULE_PT: f64 = 8.0;
    let mut cols = Columns::from_number_row(&page()[6]).unwrap();
    let xs: Vec<f64> = std::iter::once(STUB_RULE).chain((1..=6).map(col_rule)).collect();
    cols.set_edges(&xs);
    let label = |edge: f64| vec![right("Placeholder", edge, LEAF_Y)];
    assert!(band_cells(&label(col_rule(6)), &cols).is_some(), "a label inside the frame");
    assert!(band_cells(&label(col_rule(6) + PAST_RULE_PT), &cols).is_none(), "a label past the frame");
}

/// A units note bracketed whole over the band, crossed by one rule that is
/// not the stub rule (a stray frame line), is no ruled tier: it stays out
/// of the band as a units note does.
#[test]
fn units_note_crossed_by_a_lone_rule_stays_out_of_the_band() {
    const NOTE_Y: f64 = SPAN_Y + 12.0;
    const NOTE_RULE_TOP: f64 = NOTE_Y + 10.0;
    let mut lines = page();
    lines.insert(1, vec![centred("(placeholder units)", mid(STUB_RULE, col_rule(6)), NOTE_Y)]);
    let mut segs = rules();
    segs.push((col_rule(6), SPAN_Y + 10.0, NOTE_RULE_TOP));
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &segs);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].start, 2, "{:?}", out[0].rows);
}

fn fragment(start: usize, end: usize) -> TableHit {
    TableHit { start, end, rows: vec![vec!["x".into(), "1".into()]; end - start + 1], bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0) }
}

/// A fragment running on into a note line of figures set smaller than the
/// table is a piece of this table: the table is rebuilt.
#[test]
fn fragment_running_into_a_smaller_line_of_figures_is_replaced() {
    let (lines, at) = with_line_before_note(|y| {
        RIGHTS.iter().map(|&r| word("1.0", r - GLYPH_EM * NOTE_SIZE * 3.0, y, NOTE_SIZE)).collect()
    });
    let out = apply_column_number_model_with_rules(&lines, vec![fragment(at - 2, at)], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (1, at - 1), "{out:?}");
}

/// ... and so is one running on into a line at the table's size holding a
/// single figure (the next table's year label): it is no row of figures.
#[test]
fn fragment_running_into_a_lone_figure_is_replaced() {
    const NEXT_GAP: f64 = 3.0 * SIZE;
    let mut lines = page();
    let note = lines.len() - 1;
    let y = lines[note][0].y - NEXT_GAP;
    lines.push(vec![right("2024", RIGHTS[3], y)]);
    let out = apply_column_number_model_with_rules(&lines, vec![fragment(note - 2, note + 1)], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (1, note - 1), "{out:?}");
}

/// Without rules a spanner states only the first column it overlaps, which
/// may be a neighbour it overhangs: a spanner overhanging a column whose
/// label is set above it (top-aligned) is still read above the leaf row.
#[test]
fn unruled_spanner_overhanging_a_top_label_stays_above_the_leaf_row() {
    const TOP_Y: f64 = 365.0;
    const SPANNER_Y: f64 = 352.0;
    let spanner = "Placeholder spanner group";
    let mut lines = vec![
        vec![right("Total", RIGHTS[0], TOP_Y)],
        vec![centred(spanner, mid(col_rule(1), col_rule(3)), SPANNER_Y)],
        RIGHTS[1..].iter().zip(["Alpha", "Beta", "Gamma", "Delta", "Omega"]).map(|(&r, t)| right(t, r, LEAF_TAIL_Y)).collect(),
    ];
    lines.extend(page()[6..10].iter().cloned());
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &[]);
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    assert!(rows[0].contains(&spanner.to_string()), "{rows:?}");
    assert_eq!(rows[1], strs(&["", "Total", "Alpha", "Beta", "Gamma", "Delta", "Omega"]), "{rows:?}");
}
