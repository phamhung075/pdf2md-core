// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Spanner groups over a group rule that runs past them, and over columns
//! whose values are centred under their labels.

use super::*;

const SIZE: f64 = 6.0;
const FRAME: (f64, f64) = (42.0, 403.0);
/// Left edge of the values of the six value columns, values 12 wide,
/// centred under their 20-wide leaf labels.
const VALUE_X: [f64; 6] = [160.0, 203.0, 246.0, 289.0, 332.0, 375.0];

fn span(text: &str, x: f64, y: f64, width: f64) -> Span {
    Span { text: text.into(), x, y, size: SIZE, advance: width, word_advance: width, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

/// The EIA STEO 3e shape: one rule under the year spanners runs on over the
/// three annual columns after the twelve quarters, which no spanner labels.
/// Each year keeps its four quarters; the annual columns stay uncovered
/// rather than stretching the last year's group over them.
#[test]
fn group_rule_running_past_the_last_spanner_leaves_its_tail_uncovered() {
    let ends = [204.23, 229.31, 254.39, 279.47, 304.55, 329.65, 354.73, 379.81, 404.89, 429.97, 455.08, 480.16, 505.06, 530.14];
    let mut bounds = vec![182.42];
    bounds.extend(ends);
    bounds.push(558.45);
    let mut slack = vec![0.0];
    slack.extend([8.34, 8.34, 8.34, 8.34, 11.34, 8.34, 8.34, 8.34, 8.34, 8.34, 8.34, 8.34, 8.52, 8.52]);
    slack.push(0.0);
    let labels = [(226.7, 238.7), (327.1, 339.1), (427.4, 439.4)];
    assert_eq!(levels::tile(&labels, &bounds, &slack), Some(vec![0, 4, 8]));
}

/// Six columns whose values are centred under their leaf labels, three
/// spanners each centred over a pair of them above one group rule (the
/// INSEE 3.8 shape). A group's centre is that of its columns' values, not
/// of slots ending at the values' right edges: measured on slots, `C` would
/// sit nearer the centre of the last column alone, `B` taking the fifth.
#[test]
fn spanners_over_centred_columns_keep_their_pairs() {
    let mut lines = vec![
        vec![
            span("A", VALUE_X[0] + 12.5, 694.0, 30.0),
            span("B", VALUE_X[2] + 12.5, 694.0, 30.0),
            span("C", VALUE_X[4] + 12.5, 694.0, 30.0),
        ],
        std::iter::once(span("Item", 45.0, 680.0, 12.0)).chain(VALUE_X.iter().map(|&x| span("Leaf", x - 4.0, 680.0, 20.0))).collect(),
    ];
    for k in 0..4 {
        let y = 660.0 - 10.0 * k as f64;
        lines.push(std::iter::once(span(&format!("Row{k}"), 45.0, y, 15.0)).chain(VALUE_X.iter().map(|&x| span("12,3", x, y, 12.0))).collect());
    }
    let rows = (0..4).map(|k| std::iter::once(format!("r{k}")).chain((0..6).map(|_| "12,3".to_string())).collect()).collect();
    let hit = TableHit { start: 2, end: 5, rows, bbox: BoundingBox::new(45.0, 620.0, 387.0, 665.0) };
    let rules = [(700.0, FRAME.0, FRAME.1), (688.0, 145.0, FRAME.1), (674.0, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)];
    let out = attach_rule_framed_header_bands(&lines, vec![hit], &rules);
    assert_eq!(out[0].rows[0], ["", "A", "", "B", "", "C", ""]);
}
