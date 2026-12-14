// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Central-bank statistical annex tables: a header band drawn with vertical
//! rules only inside the band, spanners over column groups on two levels,
//! leaf labels, a row of bare column numbers `1 2 ... n`, then an unruled
//! body whose first rows hold only no-data marks (`-`, `.`). All content is
//! synthetic placeholder text.

use super::*;
use crate::models::CELL_LINE_BREAK_PENDING;

/// Average glyph advance used to size synthetic words (em fraction).
const GLYPH_EM: f64 = 0.55;
const SIZE: f64 = 7.0;
const NOTE_SIZE: f64 = 6.0;
const CAPTION_SIZE: f64 = 10.0;
/// Right edges of the six value columns (values and numbers right-aligned).
const RIGHTS: [f64; 6] = [132.0, 167.0, 202.0, 236.0, 271.0, 306.0];
/// The stub column's right rule and each value column's right rule.
const STUB_RULE: f64 = 100.0;
const RULE_PAD: f64 = 2.5;
const STUB_X: f64 = 58.0;
const QUARTER_X: f64 = 76.0;
/// Header baselines: spanners, sub-spanners (a tier gap above the leaves
/// wider than a line gap), two leaf lines, the number row.
const SPAN_Y: f64 = 392.0;
const SPAN_TAIL_Y: f64 = 386.0;
const GROUP_Y: f64 = 362.0;
const LEAF_Y: f64 = 345.0;
const LEAF_TAIL_Y: f64 = 339.0;
const NUMBER_Y: f64 = 320.0;
const FIRST_ROW_Y: f64 = 305.0;
const ROW_PITCH: f64 = 9.0;
const BLOCK_GAP: f64 = 6.0;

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

fn centred(text: &str, centre: f64, y: f64) -> Span {
    word(text, centre - 0.5 * width(text), y, SIZE)
}

fn right(text: &str, edge: f64, y: f64) -> Span {
    word(text, edge - width(text), y, SIZE)
}

/// Right rule of value column `c` (1-based).
fn col_rule(c: usize) -> f64 {
    RIGHTS[c - 1] + RULE_PAD
}

fn mid(a: f64, b: f64) -> f64 {
    0.5 * (a + b)
}

fn row(label: &[(&str, f64)], vals: [&str; 6], y: f64) -> Vec<Span> {
    let mut l: Vec<Span> = label.iter().map(|&(t, x)| word(t, x, y, SIZE)).collect();
    l.extend(vals.iter().zip(RIGHTS).map(|(v, r)| right(v, r, y)));
    l
}

const BODY: [(&str, &str, [&str; 6]); 7] = [
    ("2021", "", ["-", "-", "-", "-", "11.1", "9.4"]),
    ("2022", "", ["-", "-", "-", "-", "3.1", "4.6"]),
    ("2023", "", ["52.0", "51.2", "49.8", "47.6", "-0.7", "-3.9"]),
    ("2023", "Q4", ["51.1", "50.8", "49.4", "47.9", "0.7", "0.8"]),
    ("", "Q2", ["53.2", "53.5", "52.1", "50.1", "1.3", "1.9"]),
    ("2024", "June", ["53.2", "54.8", "52.2", "49.3", "1.3", "1.9"]),
    ("", "July", ["53.0", "54.3", "50.2", "49.3", ".", "."]),
];

fn body_label(year: &str, period: &str) -> String {
    [year, period].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

/// Caption; spanners `Placeholder surveys (indices)` over columns
/// 1-4 and `Imports 1)` over 5-6 (two lines); sub-spanners over 1-2 and 3-4;
/// leaf labels; the number row; the body; a source note.
fn page() -> Vec<Vec<Span>> {
    let survey = mid(STUB_RULE, col_rule(4));
    let imports = mid(col_rule(4), col_rule(6));
    let mut lines = vec![
        vec![word("1.2 Placeholder partners and indices", 55.0, 412.0, CAPTION_SIZE)],
        vec![centred("Placeholder surveys (indices)", survey, SPAN_Y), centred("Imports", imports, SPAN_Y)],
        vec![centred("1)", imports, SPAN_TAIL_Y)],
        vec![centred("Composite", mid(STUB_RULE, col_rule(2)), GROUP_Y), centred("Global", mid(col_rule(2), col_rule(4)), GROUP_Y)],
        vec![
            right("Total", RIGHTS[0], LEAF_Y),
            right("United", RIGHTS[1], LEAF_Y),
            right("Japan", RIGHTS[2], LEAF_Y),
            right("Other", RIGHTS[3], LEAF_Y),
            right("World", RIGHTS[4], LEAF_Y),
            right("Advanced", RIGHTS[5], LEAF_Y),
        ],
        vec![right("States", RIGHTS[1], LEAF_TAIL_Y), right("economies", RIGHTS[5], LEAF_TAIL_Y)],
        RIGHTS.iter().enumerate().map(|(i, r)| right(&(i + 1).to_string(), *r, NUMBER_Y)).collect(),
    ];
    let mut y = FIRST_ROW_Y;
    for (k, (year, period, vals)) in BODY.iter().enumerate() {
        if k == 3 || k == 5 {
            y -= BLOCK_GAP;
        }
        let mut label = Vec::new();
        if !year.is_empty() {
            label.push((*year, STUB_X));
        }
        if !period.is_empty() {
            label.push((*period, QUARTER_X));
        }
        lines.push(row(&label, *vals, y));
        y -= ROW_PITCH;
    }
    lines.push(vec![word("Sources: placeholder agency (col. 1-6).", 55.0, y - 6.0, NOTE_SIZE)]);
    lines
}

/// The header band's vertical rules `(x, y0, y1)`: the stub rule and every
/// column rule run from the number row to the leaves; the group rules run
/// up through the spanner tiers. No rule reaches into the body.
fn rules() -> Vec<(f64, f64, f64)> {
    let band = (NUMBER_Y - 3.0, LEAF_Y + 9.0);
    let mut segs = vec![(STUB_RULE, band.0, SPAN_Y + 10.0)];
    for c in 1..=6 {
        let top = match c {
            4 => SPAN_Y + 10.0,
            2 => GROUP_Y + 9.0,
            _ => band.1,
        };
        segs.push((col_rule(c), band.0, top));
    }
    segs
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn br(a: &str, b: &str) -> String {
    format!("{a}{CELL_LINE_BREAK_PENDING}{b}")
}

#[test]
fn bare_consecutive_numbers_state_the_columns() {
    let lines = page();
    let cols = Columns::from_number_row(&lines[6]).expect("a bare number row");
    assert_eq!(cols.ncols(), 7);
    assert_eq!(cols.number_row(), strs(&["", "1", "2", "3", "4", "5", "6"]));
    let at = |cells: &[(&str, f64)]| cells.iter().map(|&(t, x)| word(t, x, 500.0, SIZE)).collect::<Vec<_>>();
    for bad in [
        vec![("1", 100.0), ("2", 150.0)],
        vec![("1", 100.0), ("2", 150.0), ("4", 200.0)],
        vec![("2021", 50.0), ("1", 100.0), ("2", 150.0), ("3", 200.0)],
        vec![("3", 100.0), ("2", 150.0), ("1", 200.0)],
    ] {
        assert!(Columns::from_number_row(&at(&bad)).is_none(), "{bad:?} is not a bare number row");
    }
}

/// The whole table is one grid: one header row per spanner level (each
/// spanner in the first column the band's vertical rules give it), the leaf
/// row, the number row, and every body row with its no-data marks in place.
#[test]
fn ruled_band_over_bare_number_row_is_one_leveled_table() {
    let lines = page();
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    let t = &out[0];
    assert_eq!((t.start, t.end), (1, 13), "spanners through the last body row; caption and note stay out");
    assert_eq!(t.rows[0], strs(&["", "Placeholder surveys (indices)", "", "", "", &br("Imports", "1)"), ""]));
    assert_eq!(t.rows[1], strs(&["", "Composite", "", "Global", "", "", ""]));
    assert_eq!(t.rows[2], vec!["".to_string(), "Total".into(), br("United", "States"), "Japan".into(), "Other".into(), "World".into(), br("Advanced", "economies")]);
    assert_eq!(t.rows[3], strs(&["", "1", "2", "3", "4", "5", "6"]));
    let body: Vec<Vec<String>> = BODY
        .iter()
        .map(|(y, p, v)| std::iter::once(body_label(y, p)).chain(v.iter().map(|s| s.to_string())).collect())
        .collect();
    assert_eq!(t.rows[4..].to_vec(), body);
}

/// A bare number row with nothing over it is no header's number row: a line
/// of small counts over a table body is a data row.
#[test]
fn bare_number_row_without_a_header_band_is_not_a_table() {
    let lines: Vec<Vec<Span>> = page().into_iter().skip(6).collect();
    assert!(apply_column_number_model_with_rules(&lines, Vec::new(), &rules()).is_empty());
}

/// Fused no-data marks (`. .`, closer than a gutter) are still one mark per
/// column.
#[test]
fn close_no_data_marks_split_into_their_columns() {
    let cols = Columns::from_number_row(&page()[6]).unwrap();
    let l = row(&[("Q3", QUARTER_X)], ["2.4", "0.2", "711.7", ".", ".", "."], 300.0);
    assert_eq!(body_cells(&l, &cols), Some(strs(&["Q3", "2.4", "0.2", "711.7", ".", ".", "."])));
}

/// A label centred across the value columns between value rows (a block
/// title such as `12-month cumulated transactions`) is a section row of the
/// body, not the end of the table.
#[test]
fn centred_block_title_between_value_rows_is_a_section_row() {
    let mut lines = page();
    let at = lines.len() - 3;
    let y = lines[at - 1][0].y - ROW_PITCH;
    for l in lines[at..].iter_mut() {
        for s in l.iter_mut() {
            s.y -= ROW_PITCH;
        }
    }
    lines.insert(at, vec![centred("Placeholder cumulated transactions", mid(STUB_RULE, col_rule(6)), y)]);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    let section = out[0].rows.iter().position(|r| r[0] == "Placeholder cumulated transactions").unwrap_or_else(|| panic!("a section row: {:?}", out[0].rows));
    assert!(out[0].rows[section][1..].iter().all(|c| c.is_empty()), "{:?}", out[0].rows[section]);
    assert_eq!(out[0].rows.len(), 4 + BODY.len() + 1);
}

/// A fragment the generic passes cut from the last body rows and the
/// smaller source note under them does not keep the table from being
/// rebuilt: the note stays out of it.
#[test]
fn fragment_running_into_the_note_under_the_body_is_replaced() {
    let lines = page();
    let note = lines.len() - 1;
    let fragment = TableHit {
        start: note - 2,
        end: note,
        rows: vec![vec!["x".into(), "1".into()]; 3],
        bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0),
    };
    let out = apply_column_number_model_with_rules(&lines, vec![fragment], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (1, note - 1), "{out:?}");
}

/// A ruled band's tiers sit further apart than a label line's leading
/// whatever their labels: a tier holding a single column's label beside a
/// spanner (`Total` over a group, `Memo item:` over one column) stays in
/// the band.
#[test]
fn ruled_tier_with_a_single_column_label_stays_in_the_band() {
    let mut lines = page();
    let imports = col_rule(4) + 0.5 * (col_rule(5) - col_rule(4));
    lines[1][1] = centred("Imports", imports, SPAN_Y);
    lines[2] = vec![centred("1)", imports, SPAN_TAIL_Y)];
    let mut segs = rules();
    segs.retain(|s| (s.0 - col_rule(5)).abs() > 0.1);
    segs.push((col_rule(5), NUMBER_Y - 3.0, SPAN_Y + 10.0));
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &segs);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].start, 1, "{out:?}");
    assert_eq!(out[0].rows[0], strs(&["", "Placeholder surveys (indices)", "", "", "", "", ""]));
    assert_eq!(out[0].rows[2][5], format!("Imports{br}1){br}World", br = CELL_LINE_BREAK_PENDING));
}

/// A block title set a block gap below the last row of the block above
/// (more than a row's leading) still continues the body.
#[test]
fn block_title_after_a_block_gap_continues_the_body() {
    const TITLE_GAP: f64 = 20.0;
    const AFTER_TITLE: f64 = 14.0;
    let mut lines = page();
    let at = lines.len() - 1;
    let y = lines[at - 1][0].y - TITLE_GAP;
    let mut tail = vec![row(&[("2024", STUB_X), ("Sep.", QUARTER_X)], ["38.8", "35.9", "2.8", "18.9", "16.3", "9.9"], y - AFTER_TITLE)];
    tail.push(vec![word("Sources: placeholder agency (col. 1-6).", 55.0, y - AFTER_TITLE - 12.0, NOTE_SIZE)]);
    lines.truncate(at);
    lines.push(vec![centred("Placeholder cumulated transactions", mid(STUB_RULE, col_rule(6)), y)]);
    lines.extend(tail);
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    assert_eq!(rows[rows.len() - 2][0], "Placeholder cumulated transactions", "{rows:?}");
    assert_eq!(rows[rows.len() - 1], strs(&["2024 Sep.", "38.8", "35.9", "2.8", "18.9", "16.3", "9.9"]));
}

/// Labels between the band's rules may hold numbers (`Up to 1`, `Over 5`
/// years): a ruled line of such labels is still a label line.
#[test]
fn ruled_labels_holding_numbers_stay_in_the_band() {
    // One span per word, as a PDF sets them.
    let words = |text: &str, edge: f64| {
        let mut x = edge - width(text);
        text.split(' ')
            .map(|w| {
                let s = word(w, x, LEAF_Y, SIZE);
                x += width(w) + width(" ");
                s
            })
            .collect::<Vec<_>>()
    };
    let mut lines = page();
    lines[4] = [("Total", 0), ("Up to 1", 1), ("Over 1", 2), ("Over 5", 3), ("World", 4), ("Advanced", 5)]
        .iter()
        .flat_map(|&(t, c)| words(t, RIGHTS[c]))
        .collect();
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].start, 1, "{out:?}");
    assert_eq!(out[0].rows[2][4], "Over 5", "{:?}", out[0].rows);
}

/// ... nor does one running on through the note into the next table's
/// caption (set larger than the table).
#[test]
fn fragment_running_into_the_next_caption_is_replaced() {
    let mut lines = page();
    let note = lines.len() - 1;
    let y = lines[note][0].y - 20.0;
    lines.push(vec![word("1.3 Placeholder next table", 55.0, y, CAPTION_SIZE)]);
    let fragment = TableHit {
        start: note - 2,
        end: note + 1,
        rows: vec![vec!["x".into(), "1".into()]; 4],
        bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0),
    };
    let out = apply_column_number_model_with_rules(&lines, vec![fragment], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (1, note - 1), "{out:?}");
}

/// Several labels between the same two rules on one line are the leaf
/// labels of the columns between them (`U` `S` under a pair ruled off
/// only around it), not each a spanner over the pair.
#[test]
fn labels_sharing_a_rule_slot_are_leaf_labels() {
    let pair = |c: usize| mid(if c == 1 { STUB_RULE } else { col_rule(c - 1) }, col_rule(c + 1));
    let mut lines = vec![
        vec![centred("Alpha", pair(1), GROUP_Y), centred("Beta", pair(3), GROUP_Y), centred("Gamma", pair(5), GROUP_Y)],
        RIGHTS.iter().enumerate().map(|(i, r)| right(if i % 2 == 0 { "U" } else { "S" }, *r, LEAF_Y)).collect(),
        page()[6].clone(),
    ];
    lines.extend(page()[7..10].iter().cloned());
    let segs: Vec<(f64, f64, f64)> = [STUB_RULE, col_rule(2), col_rule(4), col_rule(6)].iter().map(|&x| (x, NUMBER_Y - 3.0, GROUP_Y + 9.0)).collect();
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &segs);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].rows[0], strs(&["", "Alpha", "", "Beta", "", "Gamma", ""]));
    assert_eq!(out[0].rows[1], strs(&["", "U", "S", "U", "S", "U", "S"]));
}

/// The top tier of a ruled band, crossed by the stub rule alone (the frame
/// is open on the right), spans every value column.
#[test]
fn top_tier_crossed_by_the_stub_rule_alone_spans_the_table() {
    const TOP_Y: f64 = SPAN_Y + 21.0;
    let mut lines = page();
    lines.insert(1, vec![centred("Placeholder total", mid(col_rule(3), col_rule(4)), TOP_Y)]);
    let mut segs = rules();
    segs.push((STUB_RULE, SPAN_Y + 10.0, TOP_Y + 10.0));
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &segs);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].start, 1, "{out:?}");
    assert_eq!(out[0].rows[0], strs(&["", "Placeholder total", "", "", "", "", ""]), "{:?}", out[0].rows);
    assert_eq!(out[0].rows[1][1], "Placeholder surveys (indices)", "{:?}", out[0].rows);
}

/// ... nor one running on into the next table's caption, units line and
/// header labels (lines at the table's size that hold no row of figures).
#[test]
fn fragment_running_into_the_next_header_is_replaced() {
    let mut lines = page();
    let note = lines.len() - 1;
    let y = lines[note][0].y;
    lines.push(vec![word("1.3 Placeholder next table", 55.0, y - 20.0, CAPTION_SIZE)]);
    lines.push(vec![word("(placeholder units; period averages)", 55.0, y - 28.0, SIZE)]);
    lines.push(vec![centred("Placeholder index group", mid(STUB_RULE, col_rule(6)), y - 48.0)]);
    let fragment = TableHit { start: note - 2, end: note + 3, rows: vec![vec!["x".into(), "1".into()]; 6], bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0) };
    let out = apply_column_number_model_with_rules(&lines, vec![fragment], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (1, note - 1), "{out:?}");
}

/// A fragment running on below the body into further rows of figures at
/// the table's size (a block the body did not reach) is a bigger table than
/// the one rebuilt: it is left alone.
#[test]
fn fragment_running_into_rows_of_figures_below_is_left_alone() {
    let mut lines = page();
    let note = lines.len() - 1;
    let y = lines[note - 1][0].y - 40.0;
    lines.insert(note, row(&[("2025", STUB_X)], ["1.0", "2.0", "3.0", "4.0", "5.0", "6.0"], y));
    let fragment = TableHit { start: note - 2, end: note, rows: vec![vec!["x".into(), "1".into()]; 3], bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0) };
    let out = apply_column_number_model_with_rules(&lines, vec![fragment.clone()], &rules());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].start, out[0].end), (fragment.start, fragment.end), "{out:?}");
}

/// A spanner set under the leaf labels (a units line over columns 2-4, the
/// rules between them broken around it) reads after the leaf row, not
/// above it among the spanners.
#[test]
fn spanner_under_the_leaf_labels_follows_the_leaf_row() {
    const UNITS_Y: f64 = 330.0;
    const UNITS_GAP: (f64, f64) = (UNITS_Y - 3.0, UNITS_Y + 8.0);
    let mut lines = page();
    lines.insert(6, vec![centred("Placeholder units", mid(col_rule(1), col_rule(4)), UNITS_Y)]);
    let mut segs = Vec::new();
    for (x, y0, y1) in rules() {
        if x == col_rule(2) || x == col_rule(3) {
            segs.push((x, y0, UNITS_GAP.0));
            segs.push((x, UNITS_GAP.1, y1));
        } else {
            segs.push((x, y0, y1));
        }
    }
    let out = apply_column_number_model_with_rules(&lines, Vec::new(), &segs);
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    assert_eq!(rows[2][1], "Total", "{rows:?}");
    assert_eq!(rows[3], strs(&["", "", "Placeholder units", "", "", "", ""]), "{rows:?}");
    assert_eq!(rows[4], strs(&["", "1", "2", "3", "4", "5", "6"]), "{rows:?}");
}

/// Two no-data marks either side of a column rule, closer than a gutter
/// (a dash right-aligned in one column, a dash set at the left of the
/// next), are one run of marks: each goes to its own column.
#[test]
fn no_data_marks_closer_than_a_gutter_split_at_the_rule() {
    const LEFT_SET_PAD: f64 = 1.5;
    let mut cols = Columns::from_number_row(&page()[6]).unwrap();
    let xs: Vec<f64> = std::iter::once(STUB_RULE).chain((1..=6).map(col_rule)).collect();
    cols.set_edges(&xs);
    let mut l = row(&[("Q3", QUARTER_X)], ["2.4", "0.2", "711.7", "-", "", "."], 300.0);
    l.retain(|s| !s.text.is_empty());
    l.insert(5, word("-", col_rule(4) + LEFT_SET_PAD, 300.0, SIZE));
    assert_eq!(body_cells(&l, &cols), Some(strs(&["Q3", "2.4", "0.2", "711.7", "-", "-", "."])));
}

/// Bare numbers counting up from zero are a row of counts, not column
/// numbers (columns are numbered from 1).
#[test]
fn bare_numbers_counting_from_zero_are_no_number_row() {
    let counts: Vec<Span> = ["0", "1", "2", "3"].iter().zip(RIGHTS).map(|(t, r)| right(t, r, 500.0)).collect();
    assert!(Columns::from_number_row(&counts).is_none());
}

#[path = "column_numbers_guard_tests.rs"]
mod guard_tests;
