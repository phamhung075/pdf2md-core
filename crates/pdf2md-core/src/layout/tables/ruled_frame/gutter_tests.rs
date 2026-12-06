// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Separate ruled boxes stay separate tables: side-by-side boxes whose rules
//! chain into one frame, a frame that encloses an over-split hit, and a hit
//! the word-gap scan ran from one box into a box stacked below it.

use super::super::{apply_ruled_frame_model_with_rules, TableHit};
use super::gutter_columns;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

const SIZE: f64 = 10.0;
/// Advance of one synthetic glyph.
const GLYPH_W: f64 = 5.0;
/// Row pitch of the synthetic boxes.
const PITCH: f64 = 20.0;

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

/// One ruled box: its column rules (x), cells per row (first row is the header,
/// drawn above the rules' top as in the corpus) and the rows' baselines.
struct BoxSpec {
    rules: Vec<f64>,
    rows: Vec<Vec<&'static str>>,
}

/// Lines, vertical rules and horizontal rules for `boxes` drawn side by side
/// over the same rows: header baseline at `top`, body rows a pitch apart.
fn side_by_side(boxes: &[BoxSpec], top: f64) -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>, Vec<(f64, f64, f64)>) {
    let nrows = boxes.iter().map(|b| b.rows.len()).max().unwrap_or(0);
    let mut lines: Vec<Vec<Span>> = vec![Vec::new(); nrows];
    let (mut verticals, mut horizontals) = (Vec::new(), Vec::new());
    for b in boxes {
        for (r, row) in b.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                lines[r].push(sp(cell, b.rules[c] + 2.0, top - PITCH * r as f64));
            }
        }
        let rule_top = top - PITCH * 0.5;
        let rule_bottom = top - PITCH * (b.rows.len() as f64 - 0.5);
        for &x in &b.rules {
            verticals.push((x, rule_bottom, rule_top));
        }
        let (x0, x1) = (b.rules[0], *b.rules.last().unwrap());
        for r in 1..b.rows.len() {
            horizontals.push((top - PITCH * (r as f64 - 0.5), x0, x1));
        }
        horizontals.push((rule_bottom, x0, x1));
    }
    for line in &mut lines {
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    }
    (lines, verticals, horizontals)
}

/// The generic hit the word-gap scan builds over `lines`: one row per line,
/// `ncols` columns, spanning every word.
fn generic_hit(lines: &[Vec<Span>], ncols: usize) -> TableHit {
    let x0 = lines.iter().flatten().map(|s| s.x).fold(f64::INFINITY, f64::min);
    let x1 = lines.iter().flatten().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max);
    let y0 = lines.iter().flatten().map(|s| s.y).fold(f64::INFINITY, f64::min);
    let y1 = lines.iter().flatten().map(|s| s.y).fold(f64::NEG_INFINITY, f64::max);
    TableHit {
        start: 0,
        end: lines.len() - 1,
        rows: vec![vec![String::new(); ncols]; lines.len()],
        bbox: BoundingBox::new(x0, y0, x1, y1),
    }
}

fn owned(rows: &[Vec<&str>]) -> Vec<Vec<String>> {
    rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect()
}

#[test]
fn side_by_side_boxes_become_one_table_each_left_first() {
    // Varied column counts per box and varied gutters.
    for (left_rules, right_rules) in [
        (vec![10.0, 50.0, 90.0], vec![110.0, 150.0, 190.0]),
        (vec![10.0, 50.0, 90.0, 130.0], vec![170.0, 210.0, 250.0]),
        (vec![10.0, 60.0, 100.0], vec![124.0, 174.0, 214.0, 254.0]),
    ] {
        let width = |n: usize| (0..n).map(|c| ["H1", "H2", "H3", "H4"][c]).collect::<Vec<_>>();
        let rows = |n: usize, tag: [&'static str; 3]| {
            let mut v = vec![width(n)];
            for t in tag {
                v.push((0..n).map(|c| if c == 0 { t } else { "12.5" }).collect());
            }
            v
        };
        let left = BoxSpec { rows: rows(left_rules.len() - 1, ["aa", "bb", "cc"]), rules: left_rules };
        let right = BoxSpec { rows: rows(right_rules.len() - 1, ["dd", "ee", "ff"]), rules: right_rules };
        let (lines, verticals, horizontals) = side_by_side(&[left, right], 100.0);
        let ncols = lines[0].len();
        let hits = apply_ruled_frame_model_with_rules(
            &lines,
            vec![generic_hit(&lines, ncols)],
            &verticals,
            &horizontals,
            &[],
        );
        assert_eq!(hits.len(), 2, "two boxes must give two tables: {:?}", hits.iter().map(|h| &h.rows).collect::<Vec<_>>());
        let mut hits = hits;
        hits.sort_by(|a, b| a.bbox.x0.partial_cmp(&b.bbox.x0).unwrap());
        let (l, r) = (&hits[0].rows, &hits[1].rows);
        assert_eq!(l[0][0], "H1");
        assert_eq!(l.iter().skip(1).map(|r| r[0].as_str()).collect::<Vec<_>>(), ["aa", "bb", "cc"]);
        assert_eq!(r.iter().skip(1).map(|r| r[0].as_str()).collect::<Vec<_>>(), ["dd", "ee", "ff"]);
        assert!(l.iter().chain(r.iter()).all(|row| row.iter().all(|c| !c.is_empty())), "no empty gutter column");
    }
}

#[test]
fn empty_column_crossed_by_row_rules_is_not_a_gutter() {
    // One table with an empty column: its row rules run straight across it.
    let boundaries = [10.0, 50.0, 90.0, 110.0, 150.0, 190.0];
    let lines = vec![vec![sp("a", 12.0, 70.0), sp("1", 52.0, 70.0), sp("2", 112.0, 70.0), sp("3", 152.0, 70.0)]];
    // Both boxes' edge rules are present, so only the crossing rule can veto.
    let crossing = [(60.0, 10.0, 90.0), (60.0, 110.0, 190.0), (80.0, 10.0, 190.0)];
    assert!(gutter_columns(&lines, &boundaries, 60.0, 80.0, &crossing).is_empty());
    // The same column between two boxes whose rules stop at it is a gutter ...
    let boxes = [(60.0, 10.0, 90.0), (60.0, 110.0, 190.0)];
    assert_eq!(gutter_columns(&lines, &boundaries, 60.0, 80.0, &boxes), vec![2]);
    // ... but not once a word sits inside it.
    let mut filled = lines.clone();
    filled[0].insert(2, sp("x", 98.0, 70.0));
    assert!(gutter_columns(&filled, &boundaries, 60.0, 80.0, &boxes).is_empty());
    // And without horizontal-rule evidence nothing is split.
    assert!(gutter_columns(&lines, &boundaries, 60.0, 80.0, &[]).is_empty());
}

#[test]
fn frame_enclosing_an_over_split_hit_recuts_it() {
    // Right-aligned values of varying width: the generic hit shows one column
    // too many; the frame's rules (3 columns) enclose it with one cell each.
    let rules = vec![10.0, 60.0, 110.0, 160.0];
    let rows = vec![
        vec![("Name", 12.0), ("Qty", 62.0), ("Total", 112.0)],
        vec![("aa", 12.0), ("1,250.00", 66.0), ("7.5", 142.0)],
        vec![("bb", 12.0), ("3.0", 92.0), ("12,900.00", 112.0)],
        vec![("cc", 12.0), ("44.10", 82.0), ("8.25", 137.0)],
    ];
    let lines: Vec<Vec<Span>> = rows
        .iter()
        .enumerate()
        .map(|(r, row)| row.iter().map(|&(t, x)| sp(t, x, 100.0 - PITCH * r as f64)).collect())
        .collect();
    let verticals: Vec<(f64, f64, f64)> = rules.iter().map(|&x| (x, 30.0, 90.0)).collect();
    let hits = apply_ruled_frame_model_with_rules(&lines, vec![generic_hit(&lines, 4)], &verticals, &[], &[]);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].rows,
        owned(&[
            vec!["Name", "Qty", "Total"],
            vec!["aa", "1,250.00", "7.5"],
            vec!["bb", "3.0", "12,900.00"],
            vec!["cc", "44.10", "8.25"],
        ])
    );

    // A frame column holding two separate cells is a missing rule, not an
    // over-split: the generic hit is kept.
    let mut two_cells = lines.clone();
    two_cells[1].push(sp("9", 45.0, 80.0));
    let seed = generic_hit(&two_cells, 4);
    let kept = apply_ruled_frame_model_with_rules(&two_cells, vec![seed.clone()], &verticals, &[], &[]);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].rows, seed.rows);
}

/// Lines and vertical rules of a box: header baseline `top`, rules spanning the
/// body rows, the first column holding `labels`, every other column a value.
fn stacked_box(rules: &[f64], header: &[&str], labels: &[&str], top: f64) -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>) {
    let mut lines = vec![header.iter().zip(rules).map(|(t, &x)| sp(t, x + 2.0, top)).collect::<Vec<_>>()];
    for (r, label) in labels.iter().enumerate() {
        let y = top - PITCH * (r as f64 + 1.0);
        let mut line = vec![sp(label, rules[0] + 2.0, y)];
        line.extend(rules[1..rules.len() - 1].iter().map(|&x| sp("4.5", x + 2.0, y)));
        lines.push(line);
    }
    let bottom = top - PITCH * (labels.len() as f64 + 0.5);
    (lines, rules.iter().map(|&x| (x, bottom, top - PITCH * 0.5)).collect())
}

#[test]
fn hit_running_into_a_separately_ruled_box_below_is_cut() {
    for (upper_rules, lower_rules) in [
        (vec![10.0, 50.0, 90.0, 130.0], vec![10.0, 50.0, 90.0]),
        (vec![10.0, 60.0, 100.0, 140.0, 180.0], vec![10.0, 60.0, 100.0, 140.0]),
    ] {
        let (mut lines, mut rules) =
            stacked_box(&upper_rules, &["H1", "H2", "H3", "H4"], &["aa", "bb", "cc"], 228.0);
        // A gap wider than a row step separates the lower box from the upper.
        let (lower_lines, lower) = stacked_box(&lower_rules, &["K1", "K2", "K3"], &["dd", "ee", "ff"], 146.0);
        let upper_len = lines.len();
        lines.extend(lower_lines);
        rules.extend(lower);
        let hits =
            apply_ruled_frame_model_with_rules(&lines, vec![generic_hit(&lines, upper_rules.len() - 1)], &rules, &[], &[]);
        assert!(
            hits.iter().all(|h| h.end < upper_len || h.start >= upper_len),
            "a table straddles the two boxes: {:?}",
            hits.iter().map(|h| (h.start, h.end, &h.rows)).collect::<Vec<_>>()
        );
        let lower_hit = hits.iter().find(|h| h.start >= upper_len).expect("lower box table");
        let labels: Vec<&str> = lower_hit.rows.iter().map(|r| r[0].as_str()).collect();
        assert!(labels.ends_with(&["dd", "ee", "ff"]), "lower table rows: {labels:?}");
    }
}

/// Two side-by-side ruled boxes, the left one holding a description cell that
/// wraps onto a second line inside its row (no rule between the two lines).
/// `scale` varies font size, pitch and widths together.
fn side_by_side_with_wrapped_cell(scale: f64) -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>, Vec<(f64, f64, f64)>) {
    let s = |v: f64| v * scale;
    let w = |t: &str, x: f64, y: f64| Span { size: s(SIZE), advance: s(GLYPH_W) * t.chars().count() as f64, word_advance: s(GLYPH_W) * t.chars().count() as f64, ..sp(t, s(x), s(y)) };
    let lines = vec![
        vec![w("H1", 12.0, 100.0), w("H2", 72.0, 100.0), w("K1", 132.0, 100.0), w("K2", 172.0, 100.0)],
        vec![w("aa", 12.0, 82.0), w("12.5", 72.0, 82.0), w("dd", 132.0, 82.0), w("4.5", 172.0, 82.0)],
        vec![w("wrapped", 12.0, 70.0)],
        vec![w("bb", 12.0, 54.0), w("3.0", 72.0, 54.0), w("ee", 132.0, 54.0), w("7.5", 172.0, 54.0)],
        vec![w("cc", 12.0, 38.0), w("8.1", 72.0, 38.0), w("ff", 132.0, 38.0), w("1.2", 172.0, 38.0)],
    ];
    let mut verticals = Vec::new();
    let mut horizontals = Vec::new();
    for rules in [[10.0, 70.0, 110.0], [130.0, 170.0, 210.0]] {
        verticals.extend(rules.iter().map(|&x| (s(x), s(30.0), s(90.0))));
        for y in [90.0, 64.0, 46.0, 30.0] {
            horizontals.push((s(y), s(rules[0]), s(rules[2])));
        }
    }
    (lines, verticals, horizontals)
}

/// A cell that wraps inside one box of a side-by-side pair is still one cell:
/// splitting the boxes must not turn its second line into a row of its own.
#[test]
fn wrapped_cell_inside_side_by_side_box_stays_one_row() {
    for scale in [1.0, 0.9, 1.2] {
        let (lines, verticals, horizontals) = side_by_side_with_wrapped_cell(scale);
        let seeds = crate::layout::tables::rulers::find_tables(&lines);
        let mut hits = apply_ruled_frame_model_with_rules(&lines, seeds, &verticals, &horizontals, &[]);
        hits.sort_by(|a, b| a.bbox.x0.partial_cmp(&b.bbox.x0).unwrap());
        let dump = hits.iter().map(|h| &h.rows).collect::<Vec<_>>();
        assert_eq!(hits.len(), 2, "two boxes must give two tables: {dump:?}");
        let (l, r) = (&hits[0].rows, &hits[1].rows);
        assert_eq!(l.len(), 4, "left box rows (wrap must not open a row): {dump:?}");
        assert!(l[1][0].contains("aa") && l[1][0].contains("wrapped"), "wrapped cell not joined: {dump:?}");
        assert_eq!(l.iter().map(|r| r[0].as_str()).skip(2).collect::<Vec<_>>(), ["bb", "cc"]);
        assert_eq!(r, &owned(&[vec!["K1", "K2"], vec!["dd", "4.5"], vec!["ee", "7.5"], vec!["ff", "1.2"]]), "{dump:?}");
    }
}
