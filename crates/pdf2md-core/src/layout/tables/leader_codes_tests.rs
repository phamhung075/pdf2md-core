// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for a dot-leader table keyed by classification codes, with
//! suppressed-value symbol cells (retail-trade release style). Synthetic
//! text only.

use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 7.0;
/// Glyph advance in em.
const GLYPH_EM: f64 = 0.5;
/// Leader dot advance in em.
const DOT_EM: f64 = 0.28;
/// Left edge of the code column.
const CODE_X: f64 = 20.0;
/// Left edge of the label column.
const LABEL_X: f64 = 65.0;
/// Right edge every value column aligns on, for the first column.
const FIRST_VALUE_RIGHT: f64 = 230.0;
/// Distance between two value columns' right edges.
const COLUMN_PITCH: f64 = 34.0;
/// Baseline of the first line.
const TOP_Y: f64 = 700.0;
/// Distance between two baselines.
const LINE_PITCH: f64 = 10.0;

fn span(text: &str, x: f64, y: f64, em: f64) -> Span {
    let advance = em * SIZE * text.chars().count() as f64;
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

/// One table line: an optional code, the label with `leader` dots after it,
/// and right-aligned values.
fn line(code: &str, label: &str, leader: usize, values: &[&str], y: f64) -> Vec<Span> {
    let mut out = Vec::new();
    if !code.is_empty() {
        out.push(span(code, CODE_X, y, GLYPH_EM));
    }
    let text = format!("{label} {}", ".".repeat(leader));
    out.push(span(text.trim_end(), LABEL_X, y, DOT_EM));
    for (k, v) in values.iter().enumerate() {
        let w = GLYPH_EM * SIZE * v.chars().count() as f64;
        out.push(span(v, FIRST_VALUE_RIGHT + k as f64 * COLUMN_PITCH - w, y, GLYPH_EM));
    }
    out
}

/// The fixture: (code, label, leader dots, values) top to bottom.
const ROWS: [(&str, &str, usize, [&str; 4]); 7] = [
    ("", "Retail", 20, ["6,306,386", "5.0", "665,298", "637,194"]),
    ("441", "Motor vehicle & parts dealers", 8, ["1,387,068", "1.9", "136,152", "137,375"]),
    ("4411, 4412", "Auto & other motor veh. dealers", 6, ["1,268,895", "1.6", "123,531", "125,098"]),
    ("44111", "New car dealers", 12, ["(*)", "(*)", "102,736", "(NA)"]),
    ("4422", "Home furnishings stores", 8, ["(*)", "(*)", "(S)", "(NA)"]),
    ("452311", "Warehouse clubs & supercenters", 6, ["(*)", "(*)", "64,936", "(*)"]),
    ("722", "Food services & drinking places", 6, ["903,108", "4.8", "96,080", "91,767"]),
];

fn page_lines() -> Vec<Vec<Span>> {
    ROWS.iter().enumerate().map(|(i, (c, l, d, v))| line(c, l, *d, v, TOP_Y - i as f64 * LINE_PITCH)).collect()
}

/// Every row of a code-keyed leader table lands in one table, its code in a
/// column of its own and every symbol cell kept verbatim in place.
#[test]
fn code_keyed_leader_table_keeps_codes_and_symbol_cells() {
    let out = apply_leader_table_model(&page_lines(), Vec::new());
    assert_eq!(out.len(), 1, "{out:?}");
    let want: Vec<Vec<String>> = ROWS
        .iter()
        .map(|(c, l, _, v)| [*c, *l].iter().chain(v.iter()).map(|s| s.to_string()).collect())
        .collect();
    assert_eq!(out[0].rows, want);
}

/// A leaderless row whose label ends in a lone ellipsis joins the table with
/// the ellipsis dropped from its label.
#[test]
fn ellipsis_tail_of_a_leaderless_label_is_dropped() {
    let mut lines = page_lines();
    let y = TOP_Y - lines.len() as f64 * LINE_PITCH;
    let mut tail = line("", "Total (excl. motor vehicle & parts) \u{2026}", 0, &["5,822,426", "5.8", "625,226", "591,586"], y);
    tail[0].text = tail[0].text.trim_end().to_string();
    lines.push(tail);
    let out = apply_leader_table_model(&lines, Vec::new());
    assert_eq!(out.len(), 1, "{out:?}");
    let last = out[0].rows.last().expect("rows");
    assert_eq!(last[..3], ["", "Total (excl. motor vehicle & parts)", "5,822,426"].map(String::from));
}

/// A row whose label (with a raised footnote mark) was set as a line of its
/// own, a hair above the line holding its dot leader and values, is one row:
/// the label line joins the leader line beside it.
#[test]
fn a_label_split_from_its_leader_line_on_the_same_baseline_is_one_row() {
    let mut lines = page_lines();
    let y = TOP_Y - lines.len() as f64 * LINE_PITCH;
    let mut mark = span("4", LABEL_X + 15.0, y + 3.0, GLYPH_EM);
    mark.size = 0.6 * SIZE;
    // The mark's advance runs a hair past the leader's first dot.
    let mark_end = mark.x + mark.advance;
    lines.push(vec![span("GAFO", LABEL_X, y, GLYPH_EM), mark]);
    let mut leader = line("", "", 30, &["(*)", "(*)", "130,444", "141,752"], y);
    leader[0].x = mark_end - 0.05;
    leader[0].y = y - 1.0;
    lines.push(leader);
    lines.push(line("722", "Food services & drinking places", 6, &["903,108", "4.8", "96,080", "91,767"], y - LINE_PITCH));
    let out = apply_leader_table_model(&lines, Vec::new());
    assert_eq!(out.len(), 1, "{out:?}");
    let rows = &out[0].rows;
    assert_eq!(rows.len(), ROWS.len() + 2, "{rows:?}");
    let gafo = &rows[ROWS.len()];
    assert!(gafo[1].starts_with("GAFO"), "{gafo:?}");
    assert_eq!(gafo[2..], ["(*)", "(*)", "130,444", "141,752"].map(String::from));
    assert_eq!(rows[ROWS.len() + 1][0], "722");
}

/// Guard: a label line a full line pitch above a leader line without a label
/// stays a row of its own (a section label over a row of values).
#[test]
fn a_label_line_a_line_above_a_labelless_leader_line_stays_apart() {
    let mut lines = page_lines();
    let y = TOP_Y - lines.len() as f64 * LINE_PITCH;
    lines.push(vec![span("GAFO", LABEL_X, y, GLYPH_EM)]);
    let mut leader = line("", "", 30, &["(*)", "(*)", "130,444", "141,752"], y - LINE_PITCH);
    leader[0].x = LABEL_X + 20.0;
    lines.push(leader);
    let out = apply_leader_table_model(&lines, Vec::new());
    assert!(out.iter().flat_map(|t| &t.rows).all(|r| !(r[1].starts_with("GAFO") && r[2] == "(*)")), "{out:?}");
}

/// Guard: a line on a row's baseline is joined into that row only when the
/// row has no label of its own and the line ends left of the row's start: a
/// side heading beside a labelled row, or a note set right of a labelless
/// leader line, stays out of the row.
#[test]
fn a_side_heading_or_a_note_beside_a_row_is_not_its_label() {
    let y = TOP_Y - ROWS.len() as f64 * LINE_PITCH;
    let mut leader = line("", "", 30, &["(*)", "(*)", "130,444", "141,752"], y);
    leader[0].x = LABEL_X + 20.0;
    let labelled = line("", "Retail", 20, &["(*)", "(*)", "130,444", "141,752"], y);
    let note = |x: f64| vec![span("Panel", x, y + 1.0, GLYPH_EM)];
    for (side, row) in [(note(2.0), labelled), (note(FIRST_VALUE_RIGHT + 4.0 * COLUMN_PITCH), leader)] {
        let mut lines = page_lines();
        lines.push(side);
        lines.push(row);
        let out = apply_leader_table_model(&lines, Vec::new());
        let glued = |r: &Vec<String>| r.iter().any(|c| c.contains("Panel")) && (r[1] != "Panel" || !r[2].is_empty());
        assert!(!out.iter().flat_map(|t| &t.rows).any(glued), "{out:?}");
    }
}

/// Guard: the row of a table set beside this one, on the same baseline as a
/// labelless leader line, is not that line's label: its cells stay out of the
/// row.
#[test]
fn a_row_of_a_table_beside_is_not_the_label_of_a_labelless_row() {
    let y = TOP_Y - ROWS.len() as f64 * LINE_PITCH;
    let mut leader = line("", "", 30, &["(*)", "(*)", "130,444", "141,752"], y);
    leader[0].x = LABEL_X + 20.0;
    let beside_x = FIRST_VALUE_RIGHT + 5.0 * COLUMN_PITCH;
    let beside = vec![span("Other ..........", beside_x, y, DOT_EM), span("12.5", beside_x + 40.0, y, GLYPH_EM)];
    let mut lines = page_lines();
    lines.push(beside);
    lines.push(leader);
    let out = apply_leader_table_model(&lines, Vec::new());
    let glued = |r: &Vec<String>| r.iter().any(|c| c.contains("Other") || c == "12.5") && r.iter().any(|c| c == "130,444");
    assert!(!out.iter().flat_map(|t| &t.rows).any(glued), "{out:?}");
}

/// Guard: a labelless leader line drawn twice a hair apart (a producer's fake
/// bold) is not joined into itself: no cell holds a value twice.
#[test]
fn a_labelless_line_drawn_twice_is_not_joined_into_itself() {
    let y = TOP_Y - ROWS.len() as f64 * LINE_PITCH;
    let draw = |dx: f64| {
        let mut l = line("", "", 30, &["(*)", "(*)", "130,444", "141,752"], y);
        l[0].x = LABEL_X + 20.0;
        l.iter_mut().for_each(|s| s.x += dx);
        l
    };
    let mut lines = page_lines();
    lines.push(draw(0.3));
    lines.push(draw(0.0));
    let out = apply_leader_table_model(&lines, Vec::new());
    assert!(out.iter().flat_map(|t| &t.rows).flatten().all(|c| c.matches("130,444").count() <= 1), "{out:?}");
}
