//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Projection tables of a central-bank report layout: a dark filled header
//! band of short column heads (two-line "Average / 1998–2007" heads beside
//! single years), a light filled body, no vertical rules, and row labels that
//! wrap over several lines in a narrow stub column with the row's values on
//! the label's *first* line. Values are fractions and bracketed previous
//! figures (`2 (1¾)`). The year heads must not read as a chart axis, each
//! wrapped label must join its own row, and the header band must head the
//! table. All content is synthetic.

use super::regression_tests_common::*;
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

/// Body font size and the pitch of a wrapped label's lines.
pub(crate) const SIZE: f64 = 9.5;
pub(crate) const LINE_PITCH: f64 = 14.6;
/// Baseline gap from a row's last label line to the next row's first line.
pub(crate) const ROW_GAP: f64 = 25.0;
/// Gap from the header band's last line to the first row.
const HEADER_GAP: f64 = 27.0;
pub(crate) const STUB_X: f64 = 52.0;
pub(crate) const COLS: [f64; 7] = [124.0, 186.0, 249.0, 312.0, 374.0, 437.0, 500.0];
/// Header labels sit this far right of the values' left edge.
const HEAD_INSET: f64 = 2.8;
const BAND_X0: f64 = 48.0;
const BAND_X1: f64 = 560.0;

/// Raw content stream with WinAnsi escapes for the fraction and dash glyphs.
#[derive(Default)]
pub(crate) struct Sheet {
    ops: Vec<String>,
}

fn win_ansi(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            '¼' => out.push_str("\\274"),
            '½' => out.push_str("\\275"),
            '¾' => out.push_str("\\276"),
            '–' => out.push_str("\\226"),
            _ => out.push(c),
        }
    }
    out
}

impl Sheet {
    pub(crate) fn text(&mut self, size: f64, x: f64, y: f64, s: &str) {
        self.ops.push(format!("BT /F1 {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET", win_ansi(s)));
    }
    pub(crate) fn fill(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, gray: f64) {
        self.ops.push(format!("q {gray} g {x0:.2} {y0:.2} {:.2} {:.2} re f Q", x1 - x0, y1 - y0));
    }
    pub(crate) fn rule(&mut self, x0: f64, x1: f64, y: f64) {
        self.ops.push(format!("q 0.6 G 0.5 w {x0:.2} {y:.2} m {x1:.2} {y:.2} l S Q"));
    }
    pub(crate) fn convert(&self) -> String {
        let bytes = synth_pages_pdf(&[self.ops.join("\n")]);
        convert_pdf_bytes_to_markdown(&bytes, &ConversionOptions::default()).expect("synthetic page converts").markdown
    }
}

/// One row: its wrapped label lines and its values (on the first line).
pub(crate) type Row<'a> = (&'a [&'a str], [&'a str; 7]);

pub(crate) const ROWS: [Row; 6] = [
    (&["Output of", "region A (UK-", "weighted) (c)"], ["3", "2½", "2 (1¾)", "2 (2)", "2 (2¼)", "2¼ (2¼)", "2¼"]),
    (&["Output of", "region A", "(PPP-", "weighted) (d)"], ["4", "3¾", "3¼ (3¼)", "3 (3)", "3 (3)", "3¼ (3)", "3"]),
    (&["Area B", "output (e)"], ["2½", "1½", "½ (½)", "¾ (¾)", "1¼ (1½)", "1¾ (1½)", "1¾"]),
    (&["Area C (f)"], ["3", "2½", "3 (2½)", "2¾ (2½)", "2 (2)", "2 (2)", "2"]),
    (&["Emerging", "area output", "(PPP-", "weighted) (g)"], ["5½", "5", "4½ (4¼)", "4 (4¼)", "4 (4)", "4 (4)", "4"]),
    (&["Household", "spending", "(j)"], ["3¼", "2", "¾ (¼)", "¾ (½)", "1¾ (1½)", "2 (1¾)", "1½"]),
];

/// The joined labels of [`ROWS`].
pub(crate) const LABELS: [&str; 6] = [
    "Output of region A (UK-weighted) (c)",
    "Output of region A (PPP-weighted) (d)",
    "Area B output (e)",
    "Area C (f)",
    "Emerging area output (PPP-weighted) (g)",
    "Household spending (j)",
];

/// Draw `rows` from baseline `y` down; a thin rule under every `rule_every`
/// rows. Returns the baseline of the last line drawn.
pub(crate) fn body(s: &mut Sheet, mut y: f64, rows: &[Row], rule_every: usize) -> f64 {
    let mut last = y;
    for (k, (label, values)) in rows.iter().enumerate() {
        for (c, v) in values.iter().enumerate() {
            s.text(SIZE, COLS[c], y, v);
        }
        for (l, piece) in label.iter().enumerate() {
            last = y - l as f64 * LINE_PITCH;
            s.text(SIZE, STUB_X, last, piece);
        }
        if rule_every > 0 && (k + 1) % rule_every == 0 {
            s.rule(BAND_X0, BAND_X1, last - 0.45 * ROW_GAP);
        }
        y = last - ROW_GAP;
    }
    last
}

/// Caption, dark header band with two-line heads, light body fill, body.
fn projection_page(values: &[Row]) -> Sheet {
    let mut s = Sheet::default();
    s.text(11.0, 49.0, 760.0, "Table 9.Z: Indicative projections of the synthetic forecast (a) (b)");
    let head = 727.0;
    let band_bottom = head - LINE_PITCH - 12.0;
    s.fill(BAND_X0, band_bottom, BAND_X1, head + 18.0, 0.1);
    let first = head - LINE_PITCH - HEADER_GAP;
    let height = values.iter().map(|r| r.0.len() as f64 * LINE_PITCH + ROW_GAP - LINE_PITCH).sum::<f64>();
    s.fill(BAND_X0, first - height, BAND_X1, band_bottom, 0.95);
    for (c, h) in ["Average", "Average", "2023", "2024", "2025", "2026", "2027"].iter().enumerate() {
        s.text(SIZE, COLS[c] + HEAD_INSET, head, h);
    }
    s.text(SIZE, COLS[0] + HEAD_INSET, head - LINE_PITCH, "1998–2007");
    s.text(SIZE, COLS[1] + HEAD_INSET, head - LINE_PITCH, "2010–19");
    body(&mut s, first, values, 4);
    s.text(8.0, 49.0, 120.0, "Sources: synthetic statistics office and staff calculations.");
    s
}

fn cells_with(md: &str, value: &str) -> usize {
    parse_gfm_tables(md).iter().flatten().flatten().filter(|c| strip_emphasis(c) == value).count()
}

/// Year heads in a filled band over bracketed figures (`2.0 (1.8)`): a
/// table's column header, not a chart's category axis, even with the first
/// row several em below the heads.
#[test]
fn year_heads_over_bracketed_figures_are_not_a_chart_axis() {
    let rows: [Row; 4] = [
        (&["Output A"], ["3.0", "2.5", "2.0 (1.8)", "2.0 (2.0)", "2.1 (2.2)", "2.2 (2.3)", "2.3"]),
        (&["Output B"], ["4.0", "3.8", "3.1 (3.2)", "3.0 (3.1)", "3.0 (3.0)", "3.2 (3.0)", "3.0"]),
        (&["Output C"], ["2.4", "1.6", "0.5 (0.4)", "0.8 (0.7)", "1.2 (1.4)", "1.7 (1.5)", "1.8"]),
        (&["Output D"], ["3.1", "2.4", "3.0 (2.6)", "2.8 (2.4)", "2.0 (2.1)", "2.0 (1.9)", "2.1"]),
    ];
    let md = projection_page(&rows).convert();
    assert_eq!(cells_with(&md, "2.0 (1.8)"), 1, "bracketed figure not in a table cell:\n{md}");
    assert!(!md.contains("2023 2024 2025"), "year heads dumped as an axis line:\n{md}");
}

/// The same with vulgar-fraction figures (`2½`, `1¾`): fractions are values.
#[test]
fn year_heads_over_fraction_figures_are_not_a_chart_axis() {
    let rows: [Row; 4] = [
        (&["Output A"], ["3", "2½", "1¾", "2¼", "2¾", "1½", "2¼"]),
        (&["Output B"], ["4", "3¾", "3¼", "2¾", "3½", "3¼", "2½"]),
        (&["Output C"], ["2½", "1½", "½", "¾", "1¼", "1¾", "1¾"]),
        (&["Output D"], ["3¼", "2½", "3½", "2¾", "1¼", "2½", "1¾"]),
    ];
    let md = projection_page(&rows).convert();
    assert_eq!(cells_with(&md, "3½"), 2, "fraction figures not in table cells:\n{md}");
    assert!(!md.contains("2023 2024 2025"), "year heads dumped as an axis line:\n{md}");
}

/// Labels wrapped over two to four lines, values on the first line: one table
/// row per label, the label joined (a line-end compound hyphen kept, no
/// space), its seven values beside it.
#[test]
fn top_aligned_wrapped_labels_join_their_rows() {
    let mut s = Sheet::default();
    s.text(11.0, 49.0, 760.0, "Table 9.Y: Synthetic projections continued");
    body(&mut s, 730.0, &ROWS, 3);
    s.text(8.0, 49.0, 300.0, "Sources: synthetic statistics office and staff calculations.");
    let md = s.convert();
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table expected:\n{md}");
    let rows: Vec<Vec<String>> = tables[0].iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect();
    let body: Vec<&Vec<String>> = rows.iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect();
    assert_eq!(body.len(), ROWS.len(), "one row per label:\n{md}");
    for ((label, values), joined) in ROWS.iter().zip(LABELS) {
        let row = body.iter().find(|r| r[0] == joined).unwrap_or_else(|| panic!("no row `{joined}` ({label:?}):\n{md}"));
        assert_eq!(&row[1..], &values[..], "values of `{joined}`:\n{md}");
    }
}

/// The filled header band heads the table: its two-line heads joined per
/// column over an empty stub head, every wrapped label joined to its row.
#[test]
fn filled_header_band_heads_the_wrapped_label_table() {
    let md = projection_page(&ROWS).convert();
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table expected:\n{md}");
    let t: Vec<Vec<String>> = tables[0].iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect();
    let head = ["", "Average 1998–2007", "Average 2010–19", "2023", "2024", "2025", "2026", "2027"];
    assert_eq!(t[0], head, "header row:\n{md}");
    assert_eq!(t.len(), ROWS.len() + 1, "header plus one row per label:\n{md}");
    for ((_, values), (row, joined)) in ROWS.iter().zip(t[1..].iter().zip(LABELS)) {
        assert_eq!(row[0], joined, "label:\n{md}");
        assert_eq!(&row[1..], &values[..], "values of `{joined}`:\n{md}");
    }
    assert!(md.contains("Table 9.Z"), "caption kept:\n{md}");
}

/// Stacked blocks, each a filled band of quarter heads over one labelled row
/// of figures: one table per block.
#[test]
fn stacked_head_and_row_blocks_are_one_table_each() {
    let mut s = Sheet::default();
    s.text(11.0, 49.0, 760.0, "Table 9.X: The quarterly synthetic projection (a)");
    let cols = [132.0, 216.0, 300.0, 384.0, 467.0];
    let blocks: [(&[&str], &[&str]); 3] = [
        (&["2024 Q4", "2025 Q1", "2025 Q2", "2025 Q3", "2025 Q4"], &["2.4", "2.4", "2.6", "2.8", "2.7"]),
        (&["2026 Q1", "2026 Q2", "2026 Q3", "2026 Q4"], &["2.6", "2.4", "2.3", "2.2"]),
        (&["2027 Q1", "2027 Q2", "2027 Q3", "2027 Q4"], &["2.1", "1.9", "1.9", "1.8"]),
    ];
    let mut y = 726.0;
    for (heads, values) in blocks {
        s.fill(BAND_X0, y - 9.0, BAND_X1, y + 15.0, 0.1);
        s.fill(BAND_X0, y - 33.0, BAND_X1, y - 9.0, 0.95);
        for (c, h) in heads.iter().enumerate() {
            s.text(8.0, cols[c] + 3.0, y, h);
        }
        s.text(SIZE, STUB_X, y - 27.0, "Consumer prices");
        for (c, v) in values.iter().enumerate() {
            s.text(SIZE, cols[c], y - 27.0, v);
        }
        y -= 54.5;
    }
    s.text(8.0, 49.0, y + 54.5 - 27.0 - 21.0, "(a) Four-quarter synthetic rate.");
    let md = s.convert();
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 3, "one table per block:\n{md}");
    for (t, (heads, values)) in tables.iter().zip(blocks) {
        let t: Vec<Vec<String>> = t.iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect();
        assert_eq!(t.len(), 2, "head and one row:\n{md}");
        assert_eq!(t[0][0], "", "empty stub head:\n{md}");
        assert_eq!(&t[0][1..], heads, "heads:\n{md}");
        assert_eq!(t[1][0], "Consumer prices", "row label:\n{md}");
        assert_eq!(&t[1][1..], values, "row values:\n{md}");
    }
}
