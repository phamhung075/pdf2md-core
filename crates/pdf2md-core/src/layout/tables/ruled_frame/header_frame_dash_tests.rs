// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The body below a header-band frame keeps a right-aligned placeholder ("-")
//! in its own column. Geometry of a labour-market annex table: fourteen
//! right-aligned value columns, column 5 holding short values or "-" a few
//! points left of column 6's wide values; year stubs, then quarter and month
//! stubs after row gaps. All values are synthetic.

use super::super::{apply_ruled_frame_model, TableHit};
use crate::glyph_data::HELVETICA_WIDTHS;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

const SIZE: f64 = 7.0;
const PITCH: f64 = 6.8;
/// Extra space of a row gap between row groups.
const GROUP_GAP: f64 = 5.0;
const TOP: f64 = 640.0;
const STUB_X: f64 = 57.5;
/// Right edges of the value columns.
const VALUE_RIGHT: [f64; 14] =
    [125.9, 167.5, 197.1, 227.5, 271.6, 299.9, 330.3, 358.6, 388.9, 417.2, 447.6, 475.8, 506.2, 536.6];
/// Column rules over the header band (the first eight value columns).
const RULES: [f64; 9] = [99.0, 127.0, 170.0, 200.0, 230.0, 274.0, 303.0, 333.0, 362.0];
/// Values of a full row, and of a monthly row (placeholders in columns 1, 2, 5, 14).
const FULL: [&str; 14] =
    ["165.064", "3.4", "12.823", "7.8", "3.2", "10.343", "6.9", "2.480", "16.9", "6.547", "7.4", "6.276", "8.2", "2.5"];
const MONTH: [&str; 14] = ["-", "-", "11.127", "6.5", "-", "8.812", "5.7", "2.314", "14.5", "5.629", "6.2", "5.498", "6.8", "-"];

fn width(s: &str) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * SIZE / 1000.0
}

fn sp(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance: width(text),
        word_advance: width(text),
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Header band (3 label lines + number row) under rules that stop below the
/// number row, then year, quarter and month row groups.
fn labour_table() -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>) {
    let mut lines: Vec<Vec<Span>> = Vec::new();
    for (r, label) in ["Labour", "force,", "millions"].iter().enumerate() {
        let y = TOP - PITCH * r as f64;
        lines.push(RULES[..8].iter().map(|&x| sp(label, x + 2.0, y)).collect());
    }
    let numbers_y = TOP - PITCH * 3.0;
    lines.push(
        VALUE_RIGHT.iter().enumerate().map(|(c, &r)| sp(&(c + 1).to_string(), r - width(&(c + 1).to_string()), numbers_y)).collect(),
    );
    let rule_bottom = numbers_y - 3.0;
    let groups: [&[&str]; 3] = [
        &["2021", "2022", "2023"],
        &["2023 Q3", "Q4", "2024 Q1", "Q2"],
        &["2024 Mar.", "Apr.", "May", "June", "July", "Aug."],
    ];
    let mut y = rule_bottom - PITCH - GROUP_GAP;
    for (g, stubs) in groups.iter().enumerate() {
        for stub in stubs.iter() {
            let mut line: Vec<Span> = Vec::new();
            let mut x = STUB_X + if stub.starts_with('2') { 0.0 } else { 17.5 };
            for w in stub.split(' ') {
                line.push(sp(w, x, y));
                x += width(w) + 2.0;
            }
            let values = if g == 2 { &MONTH } else { &FULL };
            for (v, &right) in values.iter().zip(VALUE_RIGHT.iter()) {
                line.push(sp(v, right - width(v), y));
            }
            lines.push(line);
            y -= PITCH;
        }
        y -= GROUP_GAP;
    }
    let rules = RULES.iter().map(|&x| (x, rule_bottom, TOP + PITCH)).collect();
    (lines, rules)
}

#[test]
fn placeholder_dash_keeps_its_own_column_below_a_header_frame() {
    let (lines, rules) = labour_table();
    let last = lines.len() - 1;
    let span = &lines[..];
    let x0 = span.iter().flatten().map(|s| s.x).fold(f64::INFINITY, f64::min);
    let x1 = span.iter().flatten().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max);
    // The generic hit the word-gap scan built over header and body together.
    let hit = TableHit {
        start: 0,
        end: last,
        rows: span.iter().map(|l| l.iter().map(|s| s.text.clone()).collect()).collect(),
        bbox: BoundingBox::new(x0, 0.0, x1, TOP),
    };
    let out = apply_ruled_frame_model(&lines, vec![hit], &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    let body = out.iter().find(|h| h.end == last).unwrap_or_else(|| panic!("body table, got {spans:?}"));
    let month = body.rows.last().expect("rows");
    assert!(
        month.iter().all(|c| !c.contains("- ") && !c.contains(" -")),
        "a placeholder dash is fused with a neighbouring value: {month:?}"
    );
}
