// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The wrapped-stub pass on synthetic visual lines: a label split by a raised
//! mark, and the regions it leaves to the other passes.

use super::*;
use crate::models::BoundingBox;

const SIZE: f64 = 8.0;
/// Average glyph advance of a synthetic word (em fraction).
const GLYPH_EM: f64 = 0.5;
const STUB_X: f64 = 50.0;
/// Right edges of three value columns.
const RIGHT: [f64; 3] = [200.0, 260.0, 320.0];
const PITCH: f64 = 9.0;
const ROW_GAP: f64 = 16.0;

fn word(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = GLYPH_EM * size * text.chars().count() as f64;
    Span { text: text.into(), x, y, size, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

fn right(text: &str, x1: f64, y: f64) -> Span {
    word(text, x1 - GLYPH_EM * SIZE * text.chars().count() as f64, y, SIZE)
}

/// A label at `x` and right-aligned cells.
fn row_at(x: f64, label: &str, values: &[&str], y: f64) -> Vec<Span> {
    let mut l = vec![word(label, x, y, SIZE)];
    l.extend(values.iter().zip(RIGHT).map(|(v, r)| right(v, r, y)));
    l
}

fn row(label: &str, values: &[&str], y: f64) -> Vec<Span> {
    row_at(STUB_X, label, values, y)
}

fn label(text: &str, y: f64) -> Vec<Span> {
    vec![word(text, STUB_X, y, SIZE)]
}

/// Heads over the three value columns.
fn heads(texts: [&str; 3], y: f64) -> Vec<Span> {
    texts.iter().zip(RIGHT).filter(|(t, _)| !t.is_empty()).map(|(t, r)| right(t, r - 1.0, y)).collect()
}

fn hit(start: usize, end: usize, rows: Vec<Vec<String>>) -> TableHit {
    TableHit { start, end, rows, bbox: BoundingBox::new(0.0, 0.0, 1.0, 1.0) }
}

fn strings(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|c| c.to_string()).collect()
}

/// A raised mark opening a row line (`er`, set small) lifted the rest of the
/// label off its figure (`1`, `2017 (au 1`), which is left a little under
/// the row line: the label reads in order, figure and mark set together.
#[test]
fn a_label_split_by_a_raised_mark_reads_in_order() {
    let mut split = |lead: &str, rest: &str, y: f64| {
        let after = STUB_X + GLYPH_EM * SIZE * lead.chars().count() as f64;
        let mut l = vec![word("er", after + 0.5, y + 2.3, 5.5), word(rest, after + 8.5, y, SIZE)];
        l.extend(["2.24", "3.06", "2.60"].iter().zip(RIGHT).map(|(v, r)| right(v, r, y)));
        [l, vec![word(lead, STUB_X, y, SIZE)]]
    };
    let mut lines = vec![heads(["Women", "Men", "All"], 460.0)];
    lines.extend(split("1", "decile (D1)", 443.7));
    lines.push(row("Median (D5)", &["16.85", "20.10", "18.45"], 443.7 - PITCH));
    lines.extend(split("2017 (au 1", "Jan.)", 443.7 - 2.0 * PITCH));
    lines.push(row("Ninth decile", &["32.64", "42.27", "37.47"], 443.7 - 3.0 * PITCH));
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert_eq!(hits.len(), 1, "one table: {hits:?}");
    let labels: Vec<&str> = hits.iter().flat_map(|h| h.rows.iter().map(|r| r[0].as_str())).collect();
    assert_eq!(labels, ["", "1er decile (D1)", "Median (D5)", "2017 (au 1er Jan.)", "Ninth decile"], "{hits:?}");
}

/// Two-line labels, then `Area N`, a labelled row the pass does not read
/// (`cells`), then more rows: no table is carved out above that row.
fn rows_around(cells: Vec<Span>) -> (Vec<Vec<Span>>, usize) {
    let mut lines = Vec::new();
    let mut y = 700.0;
    for k in 0..3 {
        lines.push(row(&format!("Output of area {k}"), &["1.0", "2.0", "3.0"], y));
        lines.push(label("(weighted)", y - PITCH));
        y -= PITCH + ROW_GAP;
    }
    let mut area = vec![word("Area N", STUB_X, y, SIZE)];
    area.extend(cells.into_iter().map(|mut s| {
        s.y = y;
        s
    }));
    lines.push(area);
    let at = lines.len() - 1;
    y -= ROW_GAP;
    lines.push(row("Output of area 9", &["1.0", "2.0", "3.0"], y));
    lines.push(label("(weighted)", y - PITCH));
    (lines, at)
}

fn ends_right_above(hits: &[TableHit], at: usize) -> bool {
    hits.iter().any(|h| h.end + 1 == at)
}

/// A text cell (`n.a.`) under a value column.
#[test]
fn a_row_with_a_text_cell_leaves_the_region() {
    let (lines, at) = rows_around(vec![right("1.0", RIGHT[0], 0.0), right("n.a.", RIGHT[1], 0.0), right("3.0", RIGHT[2], 0.0)]);
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!ends_right_above(&hits, at), "table cut above the text-cell row: {hits:?}");
}

/// A figure set between two value columns: a row the grid cannot place.
#[test]
fn a_row_off_the_columns_leaves_the_region() {
    let (lines, at) = rows_around(vec![right("1.0", RIGHT[0], 0.0), right("2.0", RIGHT[1] + 30.0, 0.0), right("3.0", RIGHT[2], 0.0)]);
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!ends_right_above(&hits, at), "table cut above the unplaced row: {hits:?}");
}

/// An outdented total (`North`, its share across two columns) right above
/// its member rows, no header between: the members are not carved out as a
/// table of their own.
#[test]
fn members_under_an_outdented_total_are_not_carved_out() {
    let mut lines = Vec::new();
    let mut y = 700.0;
    for group in ["North", "South"] {
        let mut total = vec![word(group, STUB_X - 8.0, y, SIZE), word("875 in all the areas", RIGHT[0] - 16.0, y, SIZE)];
        total.push(right("13.7", RIGHT[2], y));
        lines.push(total);
        for m in ["Member one", "Member two"] {
            y -= PITCH;
            lines.push(row(m, &["186", "4.2", "22.0"], y));
        }
        y -= PITCH;
    }
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(hits.is_empty(), "members carved out under a total: {hits:?}");
}

/// A label-only line set closer to the row below than to the row above leads
/// that row (bottom-aligned labels): no table ends above it.
#[test]
fn a_label_leading_the_row_below_leaves_the_region() {
    let mut lines = vec![row("Output of", &["1.0", "2.0", "3.0"], 700.0), label("area A", 700.0 - PITCH)];
    let mut y = 700.0 - PITCH - ROW_GAP;
    lines.push(row("Area B", &["1.5", "2.5", "3.5"], y));
    y -= ROW_GAP;
    let lead = lines.len();
    lines.push(label("Area N leads", y));
    y -= PITCH;
    lines.push(row("its row", &["1.5", "2.5", "3.5"], y));
    y -= ROW_GAP;
    lines.push(row("Output of", &["1.0", "2.0", "3.0"], y));
    lines.push(label("area C", y - PITCH));
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!ends_right_above(&hits, lead), "table cut above the leading label: {hits:?}");
}

/// Two head lines over a body of single-line labels the passes above already
/// hold as one table. A fragment in another grid (two columns) holds only
/// the lower head line and the upper one is loose: the pass reads the band
/// as the header rather than keep the fragments.
#[test]
fn a_head_line_held_by_a_fragment_of_another_grid_is_read() {
    let mut lines = vec![heads(["", "Primary", ""], 720.0), heads(["Coal", "Oil", "Gas"], 711.0)];
    for (k, l) in ["Area A", "Area B", "Area C"].iter().enumerate() {
        lines.push(row(l, &["1.0", "2.0", "3.0"], 690.0 - k as f64 * PITCH));
    }
    let body = (2..5).map(|i| strings(&[["Area A", "Area B", "Area C"][i - 2], "1.0", "2.0", "3.0"])).collect();
    let held = vec![hit(1, 1, vec![strings(&["Coal Oil", "Gas"])]), hit(2, 4, body)];
    let hits = apply_wrapped_stub_model(&lines, held, &[]);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].rows[0], strings(&["", "Coal", "Primary Oil", "Gas"]), "{hits:?}");
}

/// A head with a raised note mark no pass sets (`19/20¹`) over the lower
/// head line: the band stops under it, and the lower line alone is not
/// taken as the whole header.
#[test]
fn a_band_stopped_under_a_marked_head_is_not_the_whole_header() {
    let mut upper = heads(["", "19/20", ""], 720.0);
    upper.push(word("1", RIGHT[1] + 0.5, 723.0, 5.0));
    let mut lines = vec![upper, heads(["Coal", "Oil", "Gas"], 711.0)];
    lines.extend([row("Output of", &["1.0", "2.0", "3.0"], 690.0), label("area A", 690.0 - PITCH)]);
    lines.push(row("Area B", &["1.5", "2.5", "3.5"], 690.0 - PITCH - ROW_GAP));
    lines.push(row("Area C", &["1.6", "2.6", "3.6"], 690.0 - PITCH - 2.0 * ROW_GAP));
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!hits.iter().any(|h| h.rows[0] == strings(&["", "Coal", "Oil", "Gas"])), "header cut under the marked head: {hits:?}");
}

/// Five staggered head lines, one more than the band reads: the four lower
/// ones are not taken as the whole header, leaving the top head loose.
#[test]
fn a_band_cut_at_the_line_cap_is_not_the_whole_header() {
    let mut lines = vec![heads(["Top", "", ""], 747.0), heads(["", "Second", ""], 738.0), heads(["", "", "Third"], 729.0)];
    lines.push(heads(["Fourth", "", ""], 720.0));
    lines.push(heads(["Coal", "Oil", "Gas"], 711.0));
    lines.extend([row("Output of", &["1.0", "2.0", "3.0"], 690.0), label("area A", 690.0 - PITCH)]);
    lines.push(row("Area B", &["1.5", "2.5", "3.5"], 690.0 - PITCH - ROW_GAP));
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    let heads_of = |h: &TableHit| h.rows[0].join(" ");
    assert!(!hits.iter().any(|h| heads_of(h).contains("Coal") && !heads_of(h).contains("Top")), "header cut at the line cap: {hits:?}");
}

/// An infographic grid: a figure per column (`54%`) with its caption wrapped
/// under it (`of contacts`), a label on two lines. The row's cells go on
/// below, which the pass does not read: no table ends under the first line.
#[test]
fn cells_wrapped_under_a_row_leave_the_region() {
    let mut lines = vec![heads(["Coal", "Oil", "Gas"], 720.0)];
    let mut y = 700.0;
    let mut first = Vec::new();
    for (month, values) in [("October", ["54%", "46%", "38%"]), ("April", ["40%", "32%", "60%"])] {
        first.push(lines.len());
        lines.push(row(month, &values, y));
        lines.push(RIGHT.iter().map(|r| right("of contacts", r + 8.0, y - PITCH)).collect());
        let mut tail = vec![word("2024", STUB_X, y - 2.0 * PITCH, SIZE)];
        tail.extend(RIGHT.iter().map(|r| right("surveyed", r + 4.0, y - 2.0 * PITCH)));
        lines.push(tail);
        y -= 2.0 * PITCH + ROW_GAP;
    }
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!hits.iter().any(|h| first.contains(&h.end)), "table cut under a row's first line: {hits:?}");
}

/// A lowered subscript (`CO` + `2`) left on a line of its own a fraction of
/// an em under its row line, right of where the label starts: not a label
/// start split off by a raised mark, so it is not set in front of the label.
#[test]
fn a_lowered_subscript_is_not_a_split_label_start() {
    let mut lines = vec![heads(["Coal", "Oil", "Gas"], 720.0), row("CO emissions", &["1.0", "2.0", "3.0"], 700.0)];
    lines.push(vec![word("2", STUB_X + 8.5, 698.0, 5.0)]);
    lines.push(row("Area B", &["1.5", "2.5", "3.5"], 700.0 - ROW_GAP));
    let hits = apply_wrapped_stub_model(&lines, Vec::new(), &[]);
    assert!(!hits.iter().flat_map(|h| &h.rows).any(|r| r[0].starts_with('2')), "subscript set before the label: {hits:?}");
}
