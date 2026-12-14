//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic *statistical annex table* in the style of a central bank's
//! bulletin: a caption, a header band drawn with vertical rules only inside
//! the band, two spanners over column groups, sub-spanners over pairs of
//! columns, leaf labels stacked over up to six lines on staggered baselines
//! (a tall stub-side label, short labels set lower beside it), a row of bare
//! column numbers `1 2 ... 12` closed by a full-width rule, then an unruled
//! body of year, quarter and month rows whose first rows hold only no-data
//! marks (`-`, `.`), and a source note. All content is synthetic placeholder
//! text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 7.0;
const NOTE_SIZE: f64 = 6.0;
/// Right edges of the twelve value columns (labels, numbers and values are
/// right-aligned on them).
const RIGHTS: [f64; 12] = [136.0, 171.0, 205.0, 244.0, 286.0, 320.0, 355.0, 390.0, 430.0, 465.0, 500.0, 534.0];
/// A column's right rule sits this far right of its right edge.
const RULE_PAD: f64 = 2.3;
const STUB_RULE: f64 = 99.1;
const FRAME_RIGHT: f64 = 536.4;
const LEFT: f64 = 55.3;
const STUB_X: f64 = 57.0;
const PERIOD_X: f64 = 75.0;
const CAPTION_Y: f64 = 690.4;
const TOP_RULE_Y: f64 = 674.7;
const SPAN_Y: f64 = 662.4;
const SPAN_TAIL_Y: f64 = 654.8;
const SPAN_RULE_Y: f64 = 645.9;
const GROUP_RULE_Y: f64 = 593.4;
const NUMBER_Y: f64 = 548.5;
const BODY_RULE_Y: f64 = 545.6;
const FIRST_ROW_Y: f64 = 527.6;
const ROW_PITCH: f64 = 9.0;
const BLOCK_GAP: f64 = 6.0;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /F1 {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn right(out: &mut String, edge: f64, y: f64, s: &str) {
    out.push_str(&text(SIZE, edge - width(s, SIZE), y, s));
}

fn centred(out: &mut String, centre: f64, y: f64, s: &str) {
    out.push_str(&text(SIZE, centre - 0.5 * width(s, SIZE), y, s));
}

fn hrule(out: &mut String, x0: f64, x1: f64, y: f64) {
    out.push_str(&format!("0.4 w {x0:.2} {y:.2} m {x1:.2} {y:.2} l S\n"));
}

fn vrule(out: &mut String, x: f64, y0: f64, y1: f64) {
    out.push_str(&format!("0.4 w {x:.2} {y0:.2} m {x:.2} {y1:.2} l S\n"));
}

/// Right rule of value column `c` (1-based).
fn col_rule(c: usize) -> f64 {
    RIGHTS[c - 1] + RULE_PAD
}

/// Leaf labels: `(column, [(baseline, line)])`, right-aligned in the column.
const LEAVES: [(usize, &[(f64, &str)]); 12] = [
    (1, &[(633.9, "Economic"), (627.9, "sentiment"), (621.9, "indicator"), (615.9, "(long-term"), (609.9, "average ="), (602.3, "100)")]),
    (2, &[(581.4, "Industrial"), (575.4, "confi-"), (569.5, "dence"), (563.5, "indicator")]),
    (3, &[(581.4, "Capacity"), (569.5, "utilisation"), (563.5, "(%)")]),
    (4, &[(621.9, "Consumer"), (615.9, "confidence"), (609.9, "indicator")]),
    (5, &[(621.9, "Construction"), (615.9, "confidence"), (609.9, "indicator")]),
    (6, &[(630.1, "Retail"), (624.1, "trade"), (618.1, "confi-"), (612.1, "dence"), (606.1, "indicator")]),
    (7, &[(581.4, "Services"), (575.4, "confi-"), (569.5, "dence"), (563.5, "indicator")]),
    (8, &[(581.4, "Capacity"), (569.5, "utilisation"), (563.5, "(%)")]),
    (9, &[(632.5, "Purchasing"), (624.1, "Managers'"), (618.1, "Index (PMI)"), (609.7, "for manu-"), (606.1, "facturing")]),
    (10, &[(624.7, "Manu-"), (618.7, "facturing"), (611.5, "output")]),
    (11, &[(627.9, "Business"), (621.9, "activity"), (615.9, "for"), (609.9, "services")]),
    (12, &[(624.7, "Overall"), (611.5, "output")]),
];
const SPAN_LEFT: (&str, &str) = ("Placeholder Commission Business and Consumer Surveys", "(percentage balances, unless otherwise indicated)");
const SPAN_RIGHT: (&str, &str) = ("Placeholder Managers' Surveys", "(diffusion indices)");
/// Sub-spanners: `(first column, last column, baseline, label)`.
const GROUPS: [(usize, usize, f64, &str); 2] = [(2, 3, 621.9, "Manufacturing industry"), (7, 8, 618.1, "Service industries")];

/// Body rows: `(year, period, values)`.
const BODY: [(&str, &str, [&str; 12]); 9] = [
    ("1999-20", "", ["99.5", "-4.3", "80.1", "-11.1", "-12.5", "-6.6", "6.4", ".", "-", "-", "-", "-"]),
    ("2022", "", ["102.1", "5.0", "82.4", "-21.9", "5.2", "-3.5", "9.2", "89.9", "-", "-", "-", "-"]),
    ("2023", "", ["96.4", "-5.6", "80.9", "-17.4", "-2.0", "-4.0", "6.7", "90.5", "45.0", "45.8", "51.2", "49.7"]),
    ("2024", "", [".", ".", "78.5", ".", ".", ".", ".", "90.2", ".", ".", ".", "."]),
    ("2024", "Q1", ["96.0", "-9.2", "79.4", "-15.4", "-5.2", "-6.2", "7.1", "90.1", "46.4", "46.7", "50.0", "49.2"]),
    ("", "Q2", ["95.9", "-10.2", "79.0", "-14.3", "-6.3", "-7.1", "6.5", "90.0", "46.2", "47.6", "53.1", "51.6"]),
    ("", "Q4", [".", ".", "77.3", ".", ".", ".", ".", "90.4", ".", ".", ".", "."]),
    ("2024", "June", ["96.0", "-10.2", ".", "-14.0", "-6.8", "-7.8", "6.5", ".", "45.8", "46.1", "52.8", "50.9"]),
    ("", "July", ["95.9", "-10.5", "78.3", "-13.0", "-6.3", "-9.0", "5.1", "90.3", "45.8", "45.6", "51.9", "50.2"]),
];
const SOURCE: &str = "Sources: Placeholder Commission (col. 1-8) and placeholder survey firm (col. 9-12).";

fn page() -> String {
    let mut out = String::new();
    out.push_str(&text(10.0, LEFT, CAPTION_Y, "2.6 Placeholder opinion surveys"));
    hrule(&mut out, STUB_RULE, FRAME_RIGHT, TOP_RULE_Y);
    let split = col_rule(8);
    centred(&mut out, 0.5 * (STUB_RULE + split), SPAN_Y, SPAN_LEFT.0);
    centred(&mut out, 0.5 * (STUB_RULE + split), SPAN_TAIL_Y, SPAN_LEFT.1);
    centred(&mut out, 0.5 * (split + FRAME_RIGHT), SPAN_Y, SPAN_RIGHT.0);
    centred(&mut out, 0.5 * (split + FRAME_RIGHT), SPAN_TAIL_Y, SPAN_RIGHT.1);
    hrule(&mut out, STUB_RULE, FRAME_RIGHT, SPAN_RULE_Y);
    for (first, last, y, label) in GROUPS {
        centred(&mut out, 0.5 * (col_rule(first - 1) + col_rule(last)), y, label);
        hrule(&mut out, col_rule(first - 1), col_rule(last), GROUP_RULE_Y);
    }
    for (c, lines) in LEAVES {
        for (y, s) in lines {
            right(&mut out, RIGHTS[c - 1], *y, s);
        }
    }
    // Vertical rules only inside the band: the stub rule and the spanner
    // split run through every tier; a rule inside a sub-spanner's group
    // starts under its group rule.
    vrule(&mut out, STUB_RULE, BODY_RULE_Y, TOP_RULE_Y);
    vrule(&mut out, split, BODY_RULE_Y, TOP_RULE_Y);
    for c in (1..12).filter(|&c| c != 8) {
        let inside_group = GROUPS.iter().any(|g| c >= g.0 && c < g.1);
        vrule(&mut out, col_rule(c), BODY_RULE_Y, if inside_group { GROUP_RULE_Y } else { SPAN_RULE_Y });
    }
    for (c, edge) in RIGHTS.iter().enumerate() {
        right(&mut out, *edge, NUMBER_Y, &(c + 1).to_string());
    }
    hrule(&mut out, LEFT, FRAME_RIGHT, BODY_RULE_Y);
    let mut y = FIRST_ROW_Y;
    for (k, (year, period, values)) in BODY.iter().enumerate() {
        if k == 1 || k == 4 || k == 7 {
            y -= BLOCK_GAP;
        }
        if !year.is_empty() {
            out.push_str(&text(SIZE, STUB_X, y, year));
        }
        if !period.is_empty() {
            out.push_str(&text(SIZE, PERIOD_X, y, period));
        }
        for (v, edge) in values.iter().zip(RIGHTS) {
            right(&mut out, edge, y, v);
        }
        y -= ROW_PITCH;
    }
    out.push_str(&text(NOTE_SIZE, LEFT, y - 6.0, SOURCE));
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn label(year: &str, period: &str) -> String {
    [year, period].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

/// The table is one grid: no header line, column number or value is left
/// outside it, and every body row carries its label and all twelve values
/// (no-data marks included) in their columns.
#[test]
fn annex_table_with_ruled_header_band_is_one_grid() {
    let md = convert(page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table, not fragments:\n{md}");
    let t = &tables[0];
    assert!(t.iter().all(|r| r.len() == 13), "13 columns:\n{md}");
    let body: Vec<Vec<String>> = BODY
        .iter()
        .map(|(y, p, v)| std::iter::once(label(y, p)).chain(v.iter().map(|s| s.to_string())).collect())
        .collect();
    let got: Vec<Vec<String>> = t[t.len() - body.len()..].to_vec();
    assert_eq!(got, body, "body rows:\n{md}");
    let numbers: Vec<String> = std::iter::once(String::new()).chain((1..=12).map(|n| n.to_string())).collect();
    assert_eq!(t[t.len() - body.len() - 1], numbers, "number row right above the body:\n{md}");
    for line in md.lines().filter(|l| !l.starts_with('|')) {
        for loose in ["Industrial", "Capacity", "Overall", "Managers'", "Surveys", "industry", "99.5"] {
            assert!(!line.contains(loose), "{loose:?} printed outside the table: {line:?}\n{md}");
        }
    }
    assert!(md.lines().any(|l| !l.starts_with('|') && l.contains("Sources: Placeholder")), "source note stays prose:\n{md}");
}

/// The header reads in levels: the two spanners on the first row, each in
/// the first column of its ruled group; the sub-spanners on the second; the
/// leaf labels, each column's stacked lines joined, on the third.
#[test]
fn annex_table_header_reads_in_levels() {
    let md = convert(page());
    let tables = parse_gfm_tables(&md);
    let t = &tables[0];
    let cell = |r: usize, c: usize| t[r][c].replace("<br>", " ");
    assert_eq!(cell(0, 1), format!("{} {}", SPAN_LEFT.0, SPAN_LEFT.1), "{md}");
    assert_eq!(cell(0, 9), format!("{} {}", SPAN_RIGHT.0, SPAN_RIGHT.1), "{md}");
    assert!((2..=8).chain(10..=12).all(|c| t[0][c].is_empty()), "spanners in their groups' first columns only:\n{md}");
    assert_eq!(cell(1, 2), "Manufacturing industry", "{md}");
    assert_eq!(cell(1, 7), "Service industries", "{md}");
    for (c, lines) in LEAVES {
        let want = lines.iter().map(|(_, s)| *s).collect::<Vec<_>>().join(" ");
        assert_eq!(cell(2, c), want, "leaf label of column {c}:\n{md}");
    }
}
