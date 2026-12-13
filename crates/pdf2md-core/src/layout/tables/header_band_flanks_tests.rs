// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Year spanners set inside their group rule (`——— 2023 ———`). Synthetic
//! page in the Fed Z.1 layout: a band between rules at 708 and 675.4 over a
//! frame 62.9..543.1, a stub column, two annual and seven quarterly value
//! columns, a line-number column; the year spanners sit on the annual labels'
//! line, each between two pieces of its group rule drawn at its mid-height.

use super::super::*;
use super::{flanking_rule, Cell};

const SIZE: f64 = 6.2;
const FRAME: (f64, f64) = (62.88, 543.12);
const TOP_RULE: f64 = 708.0;
const BOTTOM_RULE: f64 = 675.36;
const SPANNER_Y: f64 = 691.7;
const LEAF_Y: f64 = 683.5;
const BODY_Y: f64 = 659.8;
const PITCH: f64 = 7.4;
/// Height of the group-rule pieces: a little under half an em above the
/// spanners' baseline.
const PIECE_Y: f64 = 694.4;
/// Right edge of the values of the nine value columns.
const VALUE_END: [f64; 9] = [319.7, 346.1, 372.5, 398.9, 425.3, 451.7, 478.1, 504.5, 530.9];
/// The quarter labels' left edges.
const QUARTER_X: [f64; 7] = [356.7, 383.1, 409.5, 435.9, 462.3, 488.7, 515.1];
/// The pieces of the two group rules, broken around their year labels.
const PIECES: [(f64, f64, f64); 4] = [(PIECE_Y, 348.48, 391.12), (PIECE_Y, 409.04, 451.68), (PIECE_Y, 454.08, 483.52), (PIECE_Y, 501.44, 530.88)];

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64 + 0.4;
    Span { text: text.into(), x, y, size: SIZE, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

fn band() -> Vec<Vec<Span>> {
    vec![
        vec![span("2022", 301.4, SPANNER_Y), span("2023", 327.8, SPANNER_Y), span("2023", 393.8, SPANNER_Y), span("2024", 486.2, SPANNER_Y)],
        ["Q1", "Q2", "Q3", "Q4", "Q1", "Q2", "Q3"].iter().zip(QUARTER_X).map(|(t, x)| span(t, x, LEAF_Y)).collect(),
    ]
}

/// Four body rows of `value` (set flush right) in every value column.
fn body(value: &str) -> Vec<Vec<Span>> {
    (0..4)
        .map(|k| {
            let y = BODY_Y - PITCH * k as f64;
            let mut line = vec![span(&format!("{k} FA15601000{k} Item"), 63.1, y)];
            line.extend(VALUE_END.iter().map(|&end| span(value, end - (0.5 * SIZE * value.chars().count() as f64 + 0.4), y)));
            line.push(span(&k.to_string(), 539.8, y));
            line
        })
        .collect()
}

fn hit(start: usize, value: &str) -> TableHit {
    let rows = (0..4).map(|k| std::iter::once(format!("{k} FA15601000{k} Item")).chain((0..9).map(|_| value.to_string())).chain(std::iter::once(k.to_string())).collect()).collect();
    TableHit { start, end: start + 3, rows, bbox: BoundingBox::new(63.1, 630.0, 543.0, 665.0) }
}

fn rules(pieces: &[(f64, f64, f64)]) -> Vec<(f64, f64, f64)> {
    let mut out = vec![(TOP_RULE, FRAME.0, FRAME.1), (BOTTOM_RULE, FRAME.0, FRAME.1)];
    out.extend_from_slice(pieces);
    out
}

fn header(band: Vec<Vec<Span>>, value: &str, pieces: &[(f64, f64, f64)]) -> Vec<Vec<String>> {
    let n = band.len();
    let mut lines = band;
    lines.extend(body(value));
    let out = attach_rule_framed_header_bands(&lines, vec![hit(n, value)], &rules(pieces));
    assert_eq!((out[0].start, out[0].end), (0, n + 3));
    out[0].rows[..out[0].rows.len() - 4].to_vec()
}

const EXPECTED_SPANNERS: [&str; 11] = ["", "", "", "2023", "", "", "", "2024", "", "", ""];
const EXPECTED_LEAVES: [&str; 11] = ["", "2022", "2023", "Q1", "Q2", "Q3", "Q4", "Q1", "Q2", "Q3", ""];

/// Z.1 F.101: the `2023` spanner sat over `Q2` (the first column its text
/// overlaps) and `2024`, over one column only, was glued into the `Q2` leaf
/// under it. The rule pieces either side of a year state its group: each
/// year sits over the first quarter of its rule, the annual labels on its
/// line are leaves.
#[test]
fn years_set_inside_their_group_rules_span_their_quarters() {
    assert_eq!(header(band(), "22088.9", &PIECES), [EXPECTED_SPANNERS, EXPECTED_LEAVES]);
}

/// Z.1 F.5: short values narrow the columns, so no rule piece runs under two
/// column centres and the band was read one row per line (`2023` over `Q2`,
/// `2024` over the 2024 `Q2`, the annual labels in the spanner row).
#[test]
fn years_inside_short_rule_pieces_span_their_quarters() {
    assert_eq!(header(band(), "340.1", &PIECES), [EXPECTED_SPANNERS, EXPECTED_LEAVES]);
}

fn year_cell() -> Cell {
    (393.8, 406.6, "2023".into())
}

/// The two pieces either side of the label make one rule, set just under
/// the label's baseline, from the left piece's start to the right one's end.
#[test]
fn flanking_pieces_make_one_rule_under_the_label() {
    let rule = flanking_rule(&year_cell(), SPANNER_Y, SIZE, &PIECES).expect("flanked");
    assert!(rule.0 < SPANNER_Y && rule.0 > LEAF_Y, "under the label, above the leaves: {rule:?}");
    assert_eq!((rule.1, rule.2), (348.48, 451.68));
}

/// A rule on one side only (the `2023` annual label beside the spanner's
/// rule) does not flank the label.
#[test]
fn a_piece_on_one_side_does_not_flank() {
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &PIECES[1..2]), None);
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &PIECES[..1]), None);
}

/// Pieces ending well clear of the label (more than an em) belong to other
/// labels' rules.
#[test]
fn pieces_clear_of_the_label_do_not_flank() {
    let far = [(PIECE_Y, 348.48, 384.0), (PIECE_Y, 416.0, 451.68)];
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &far), None);
}

/// A rule under the label (its baseline or below) is a group rule of the
/// usual kind, and one above the label's top is the rule under a spanner a
/// level up: neither is a rule the label is set in, broken around it or not.
#[test]
fn rules_below_or_above_the_label_do_not_flank() {
    let broken = |y: f64| [(y, 348.48, 391.12), (y, 409.04, 451.68)];
    assert!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &broken(PIECE_Y)).is_some());
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &broken(SPANNER_Y - 1.5)), None, "rule under the label");
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &broken(SPANNER_Y + 6.5)), None, "rule above the label");
}

/// A group rule running unbroken over a leaf label just under its spanner
/// (the B-4 `Margin` under `Alpha+`'s rule) is the spanner's: the label is
/// not set inside it.
#[test]
fn a_rule_running_over_the_label_does_not_flank() {
    let over = [(PIECE_Y, 348.48, 451.68)];
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &over), None);
    let over_with_pieces = [(PIECE_Y, 348.48, 391.12), (PIECE_Y, 392.0, 408.0), (PIECE_Y, 409.04, 451.68)];
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &over_with_pieces), None, "a piece over the label");
}

/// Census P60 B-2: the cell borders of a ruled header run along the
/// baseline of a label set at the bottom of its cell, broken where a cell
/// spanning two rows (`Number` / `(thousands)`) has no lower border. A rule
/// at the label's baseline is no rule it is set in.
#[test]
fn a_rule_along_the_label_baseline_does_not_flank() {
    let border = [(SPANNER_Y + 0.25, 348.48, 391.12), (SPANNER_Y + 0.25, 409.04, 451.68)];
    assert_eq!(flanking_rule(&year_cell(), SPANNER_Y, SIZE, &border), None);
}
