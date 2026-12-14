// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A fully ruled grid (every row closed by a drawn rule) is read cell by cell:
//! the drawn rules state its columns and its rows, so a cell holding two lines
//! stays one cell, the row label sits in its own row, and the header band is
//! the first ruled row. Synthetic geometry: a four-column forecast table whose
//! stub column carries an indented inner box on every second row, double rules
//! between row groups, a nested header box over the last column, and every
//! rule drawn in pieces broken at each column joint.

use super::super::{apply_ruled_frame_model_with_rules, find_tables, TableHit};
use crate::layout::glyph_stream::Span;

const SIZE: f64 = 9.0;
/// Advance of one synthetic glyph.
const GLYPH_W: f64 = 4.0;
/// Outer left rule, stub rule (drawn double), value column rules, outer right.
const LEFT: f64 = 50.0;
const STUB: f64 = 230.0;
const STUB_DOUBLE: f64 = 231.0;
const COL2: f64 = 330.0;
const COL3: f64 = 430.0;
const RIGHT: f64 = 545.0;
/// The indented inner box's left rule on every second body row.
const INNER: f64 = 64.0;
/// Top rule, and the top of the nested header box over the last column.
const TOP: f64 = 720.0;
const NESTED_TOP: f64 = 712.0;
/// The header's double bottom rule.
const HEADER_RULE: f64 = 668.0;
/// The first body row's top and the height of a body row.
const BODY_TOP: f64 = 667.0;
const ROW_H: f64 = 42.0;
/// Gap left at each column joint when a rule is drawn in pieces.
const JOINT_GAP: f64 = 1.0;
/// Offset of the double rule's second stroke.
const DOUBLE_GAP: f64 = 1.0;

fn sp(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance: GLYPH_W * text.chars().count() as f64,
        word_advance: GLYPH_W * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

const LABELS: [&str; 6] = [
    "Fiscal 2024",
    "Forecasts made in July 2024",
    "Fiscal 2025",
    "Forecasts made in July 2024",
    "Fiscal 2026",
    "Forecasts made in July 2024",
];
const RANGES: [[&str; 3]; 6] = [
    ["+0.5 to +0.7", "+2.4 to +2.5", "+1.9 to +2.1"],
    ["+0.5 to +0.7", "+2.5 to +2.6", "+1.8 to +2.0"],
    ["+1.0 to +1.2", "+1.7 to +2.1", "+1.8 to +2.0"],
    ["+0.9 to +1.1", "+2.0 to +2.3", "+1.8 to +2.0"],
    ["+0.8 to +1.1", "+1.8 to +2.0", "+1.9 to +2.2"],
    ["+0.8 to +1.0", "+1.8 to +2.0", "+1.9 to +2.2"],
];
const MEDIANS: [[&str; 3]; 6] = [
    ["[+0.6]", "[+2.5]", "[+2.0]"],
    ["[+0.6]", "[+2.5]", "[+1.9]"],
    ["[+1.1]", "[+1.9]", "[+1.9]"],
    ["[+1.0]", "[+2.1]", "[+1.9]"],
    ["[+1.0]", "[+1.9]", "[+2.1]"],
    ["[+1.0]", "[+1.9]", "[+2.1]"],
];

/// A horizontal rule from `x0` to `x1` at `y`, drawn in pieces broken at every
/// vertical rule it crosses.
fn pieces(y: f64, x0: f64, x1: f64, joints: &[f64], out: &mut Vec<(f64, f64, f64)>) {
    let mut from = x0;
    for &j in joints.iter().filter(|&&j| j > x0 + JOINT_GAP && j < x1 - JOINT_GAP) {
        out.push((y, from, j - 0.5 * JOINT_GAP));
        from = j + 0.5 * JOINT_GAP;
    }
    out.push((y, from, x1));
}

struct Grid {
    lines: Vec<Vec<Span>>,
    verticals: Vec<(f64, f64, f64)>,
    horizontals: Vec<(f64, f64, f64)>,
}

fn ruled_grid() -> Grid {
    let mut lines: Vec<Vec<Span>> = vec![
        vec![sp("CPI (all items less", COL2 + 10.0, 700.0), sp("(Reference)", COL3 + 20.0, 700.0)],
        vec![sp("Real GDP", STUB + 20.0, 694.0)],
        vec![sp("fresh food)", COL2 + 20.0, 688.0), sp("CPI (all items less", COL3 + 10.0, 688.0)],
        vec![sp("fresh food and energy)", COL3 + 10.0, 676.0)],
    ];
    let mut verticals = Vec::new();
    let mut horizontals = Vec::new();
    let joints = [LEFT, INNER, STUB, STUB_DOUBLE, COL2, COL3, RIGHT];
    let bottom = BODY_TOP - ROW_H * LABELS.len() as f64;
    for r in 0..LABELS.len() {
        let top = BODY_TOP - ROW_H * r as f64;
        let row = |c: usize, text: &str, y: f64| sp(text, [STUB, COL2, COL3][c] + 20.0, y);
        lines.push((0..3).map(|c| row(c, RANGES[r][c], top - 12.0)).collect());
        let indented = r % 2 == 1;
        lines.push(vec![sp(LABELS[r], if indented { INNER + 8.0 } else { LEFT + 10.0 }, top - 18.0)]);
        lines.push((0..3).map(|c| row(c, MEDIANS[r][c], top - 25.0)).collect());
        let below = top - ROW_H;
        if indented {
            verticals.push((INNER, below, top));
            // A row group ends on a double rule across the whole grid.
            if r + 1 < LABELS.len() {
                pieces(below, LEFT, RIGHT, &joints, &mut horizontals);
                pieces(below - DOUBLE_GAP, LEFT, RIGHT, &joints, &mut horizontals);
            }
        } else {
            // The inner box's top rule starts at the inner box, not the frame.
            pieces(below, INNER, RIGHT, &joints, &mut horizontals);
        }
    }
    for x in [LEFT, STUB, STUB_DOUBLE, COL2, RIGHT] {
        verticals.push((x, bottom, TOP));
    }
    verticals.push((COL3, bottom, NESTED_TOP));
    pieces(TOP, LEFT, RIGHT, &joints, &mut horizontals);
    pieces(NESTED_TOP, COL3, RIGHT, &joints, &mut horizontals);
    pieces(HEADER_RULE, LEFT, RIGHT, &joints, &mut horizontals);
    pieces(HEADER_RULE - DOUBLE_GAP, LEFT, RIGHT, &joints, &mut horizontals);
    pieces(bottom, LEFT, RIGHT, &joints, &mut horizontals);
    Grid { lines, verticals, horizontals }
}

fn run(grid: &Grid) -> Vec<TableHit> {
    let hits = find_tables(&grid.lines);
    apply_ruled_frame_model_with_rules(&grid.lines, hits, &grid.verticals, &grid.horizontals, &[])
}

fn shown(hits: &[TableHit]) -> Vec<Vec<Vec<String>>> {
    hits.iter()
        .map(|h| h.rows.iter().map(|r| r.iter().map(|c| c.replace('\u{2028}', "<br>")).collect()).collect())
        .collect()
}

fn expected_rows() -> Vec<Vec<String>> {
    let mut rows = vec![vec![
        String::new(),
        "Real GDP".to_string(),
        "CPI (all items less<br>fresh food)".to_string(),
        "(Reference)<br>CPI (all items less<br>fresh food and energy)".to_string(),
    ]];
    for r in 0..LABELS.len() {
        let mut row = vec![LABELS[r].to_string()];
        row.extend((0..3).map(|c| format!("{}<br>{}", RANGES[r][c], MEDIANS[r][c])));
        rows.push(row);
    }
    rows
}

#[test]
fn fully_ruled_grid_is_one_table_read_cell_by_cell() {
    let grid = ruled_grid();
    let hits = run(&grid);
    assert_eq!(shown(&hits), vec![expected_rows()], "one table, one row per ruled row");
    assert_eq!(hits[0].start, 0, "the header band is the table's first ruled row");
    assert_eq!(hits[0].end, grid.lines.len() - 1);
}

/// The grid's frame alone, for the row-rule unit tests.
fn frame() -> super::Frame {
    let boundaries = vec![LEFT, STUB, COL2, COL3, RIGHT];
    let bottom = BODY_TOP - ROW_H * LABELS.len() as f64;
    super::Frame {
        rule_spans: vec![(bottom, TOP); boundaries.len()],
        boundaries,
        lo: bottom,
        hi: NESTED_TOP,
        gutters: Vec::new(),
        open: false,
        restored: (Vec::new(), Vec::new()),
    }
}

#[test]
fn row_rule_drawn_in_pieces_is_one_rule() {
    let mut rules = Vec::new();
    pieces(600.0, LEFT, RIGHT, &[LEFT, INNER, STUB, STUB_DOUBLE, COL2, COL3, RIGHT], &mut rules);
    assert!(rules.len() > 1, "the rule is drawn in pieces");
    assert_eq!(super::ruled_grid::grid_row_rules(&frame(), &rules), vec![600.0]);
}

#[test]
fn indented_stub_rule_closes_a_row() {
    let rules = [(600.0, INNER, RIGHT)];
    assert_eq!(super::ruled_grid::grid_row_rules(&frame(), &rules), vec![600.0]);
}

#[test]
fn rule_under_part_of_the_columns_closes_no_row() {
    // A group underline under the value columns, and a rule stopping short of
    // the right rule, separate no row of the grid.
    let rules = [(600.0, STUB, RIGHT), (580.0, LEFT, COL3)];
    assert!(super::ruled_grid::grid_row_rules(&frame(), &rules).is_empty());
}

/// The grid with only some of its rules: `keep(y, x0)` selects the horizontal
/// rules kept.
fn grid_keeping(keep: impl Fn(f64, f64) -> bool) -> Grid {
    let mut grid = ruled_grid();
    grid.horizontals.retain(|&(y, x0, _)| keep(y, x0));
    grid
}

#[test]
fn grid_closing_too_few_rows_keeps_the_generic_hits() {
    // Only the top, header and bottom rules: the body is one ruled band, so
    // the rules do not state the rows and the generic hits are kept.
    let bottom = BODY_TOP - ROW_H * LABELS.len() as f64;
    let grid = grid_keeping(|y, _| y >= HEADER_RULE - DOUBLE_GAP || y <= bottom);
    let generic = find_tables(&grid.lines);
    assert!(!generic.is_empty());
    let hits = run(&grid);
    assert_eq!(shown(&hits), shown(&generic));
}

#[test]
fn ruled_band_holding_several_labelled_rows_is_not_read_as_one_row() {
    // A statement section under one rule: each line is a whole row (a label
    // beside its values), two rows per ruled band. The band is not one row.
    let mut lines = vec![vec![
        sp("Item", LEFT + 10.0, 700.0),
        sp("Q1", STUB + 20.0, 700.0),
        sp("Q2", COL2 + 20.0, 700.0),
        sp("Q3", COL3 + 20.0, 700.0),
    ]];
    let mut horizontals = vec![(TOP, LEFT, RIGHT), (690.0, LEFT, RIGHT)];
    let mut y = 680.0;
    for band in 0..4 {
        for row in 0..2 {
            let label = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta"][band * 2 + row];
            lines.push(vec![
                sp(label, LEFT + 10.0, y),
                sp("1.5", STUB + 20.0, y),
                sp("2.5", COL2 + 20.0, y),
                sp("3.5", COL3 + 20.0, y),
            ]);
            y -= 14.0;
        }
        horizontals.push((y + 7.0, LEFT, RIGHT));
    }
    let bottom = y + 7.0;
    let verticals: Vec<(f64, f64, f64)> = [LEFT, STUB, COL2, COL3, RIGHT].iter().map(|&x| (x, bottom, TOP)).collect();
    let grid = Grid { lines, verticals, horizontals };
    let hits = run(&grid);
    let rows: Vec<Vec<String>> = hits.iter().flat_map(|h| h.rows.clone()).collect();
    assert!(rows.iter().flatten().all(|c| !c.contains('\u{2028}') && !c.contains("<br>")), "no row joined: {rows:?}");
    assert_eq!(rows.len(), grid.lines.len(), "one row per line: {rows:?}");
}

/// A fully ruled frame of `ncols` columns: a header row, then `bands` ruled
/// bands of three fully valued lines each, the row label on the first line
/// only (a label over its sub-rows, not one wrapped cell).
fn valued_bands(ncols: usize, bands: usize) -> Grid {
    const COL_W: f64 = 60.0;
    const LINE_H: f64 = 12.0;
    let bounds: Vec<f64> = (0..=ncols).map(|c| LEFT + COL_W * c as f64).collect();
    let cell = |c: usize, text: &str, y: f64| sp(text, bounds[c] + 6.0, y);
    let mut lines = vec![(0..ncols)
        .map(|c| cell(c, &if c == 0 { "Item".to_string() } else { format!("Q{c}") }, 700.0))
        .collect::<Vec<_>>()];
    let right = bounds[ncols];
    let mut horizontals = vec![(TOP, LEFT, right), (694.0, LEFT, right)];
    let mut y = 684.0;
    for band in 0..bands {
        for sub in 0..3 {
            let mut line = Vec::new();
            if sub == 0 {
                line.push(cell(0, ["Exports", "Imports", "Balance", "Reserves"][band % 4], y));
            }
            line.extend((1..ncols).map(|c| cell(c, &format!("{c}.{band}{sub}"), y)));
            lines.push(line);
            y -= LINE_H;
        }
        horizontals.push((y + 0.5 * LINE_H, LEFT, right));
    }
    let bottom = y + 0.5 * LINE_H;
    let verticals = bounds.iter().map(|&x| (x, bottom, TOP)).collect();
    Grid { lines, verticals, horizontals }
}

fn assert_one_row_per_line(grid: &Grid, hits: &[TableHit]) {
    let rows: Vec<Vec<String>> = hits.iter().flat_map(|h| h.rows.clone()).collect();
    assert!(rows.iter().flatten().all(|c| !c.contains('\u{2028}') && !c.contains("<br>")), "no row joined: {rows:?}");
    assert_eq!(rows.len(), grid.lines.len(), "one row per line: {rows:?}");
}

#[test]
fn ruled_grid_as_wide_as_its_hit_keeps_one_row_per_line() {
    // The first pass already found every drawn column: the ruled-row reading
    // is only for a grid wider than its hits, so the line-per-row re-cut stays.
    let grid = valued_bands(4, 4);
    let generic = find_tables(&grid.lines);
    assert!(generic.iter().any(|h| h.rows.iter().all(|r| r.len() == 4)), "hit as wide as the frame: {:?}", shown(&generic));
    assert_one_row_per_line(&grid, &run(&grid));
}

#[test]
fn ruled_grid_no_hit_fed_keeps_one_row_per_line() {
    // A wide grid built from its rules alone is not read as ruled rows.
    let grid = valued_bands(7, 4);
    let hits = apply_ruled_frame_model_with_rules(&grid.lines, Vec::new(), &grid.verticals, &grid.horizontals, &[]);
    assert!(!hits.is_empty(), "the grid is built from its rules");
    assert_one_row_per_line(&grid, &hits);
}

/// Gap (pt) between a tight value and the rule it sits against.
const TIGHT_GAP: f64 = 1.5;

#[test]
fn ruled_band_of_labelled_rows_in_a_grid_wider_than_its_hit_is_not_one_row() {
    // Two value columns set tight against their shared rule: the word-gap
    // pass reads them as one column, so the frame is wider than its hit and
    // the ruled-row reading is considered. Each ruled band still holds two
    // whole rows (a label beside values), so no band is joined into one row.
    let tight = |text: &str, before: bool, y: f64| {
        let w = GLYPH_W * text.chars().count() as f64;
        sp(text, if before { COL2 - TIGHT_GAP - w } else { COL2 + TIGHT_GAP }, y)
    };
    let mut lines = vec![vec![
        sp("Item", LEFT + 10.0, 700.0),
        tight("Q1", true, 700.0),
        tight("Q2", false, 700.0),
        sp("Q3", COL3 + 20.0, 700.0),
    ]];
    let mut horizontals = vec![(TOP, LEFT, RIGHT), (690.0, LEFT, RIGHT)];
    let mut y = 680.0;
    for band in 0..4 {
        for row in 0..2 {
            let label = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta"][band * 2 + row];
            lines.push(vec![
                sp(label, LEFT + 10.0, y),
                tight("1.5", true, y),
                tight("2.5", false, y),
                sp("3.5", COL3 + 20.0, y),
            ]);
            y -= 14.0;
        }
        horizontals.push((y + 7.0, LEFT, RIGHT));
    }
    let bottom = y + 7.0;
    let verticals: Vec<(f64, f64, f64)> = [LEFT, STUB, COL2, COL3, RIGHT].iter().map(|&x| (x, bottom, TOP)).collect();
    let grid = Grid { lines, verticals, horizontals };
    let generic = find_tables(&grid.lines);
    let widest = generic.iter().flat_map(|h| h.rows.iter().map(|r| r.len())).max().unwrap_or(0);
    assert!(widest > 0 && widest < 4, "the hit is narrower than the frame: {:?}", shown(&generic));
    assert_one_row_per_line(&grid, &run(&grid));
}
