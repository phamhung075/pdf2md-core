//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic builder for *line-numbered dense statistical tables* in the style
//! of national-accounts releases: a line-number column on both the left and
//! the right edge, an indented label column with no dot leaders, many
//! right-aligned numeric columns at a small size with gaps of well under a
//! column gutter between them, zebra row shading (filled rectangles, no rules
//! between rows), a two-level header (single-column year labels beside group
//! labels centred over quarter columns, `Line` over both number columns), bold
//! rows, label-only section rows, a label wrapped onto a second line and rows
//! whose cells hold dotted placeholders instead of values. All content is
//! synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::text_width;

/// Left page margin.
const LEFT: f64 = 30.0;
/// Baseline of the title line.
const TITLE_Y: f64 = 760.0;
/// Right edge of the left line-number column, in em from [`LEFT`].
const NUMBER_COL_EM: f64 = 2.2;
/// Start of the label column, in em from [`LEFT`].
const LABEL_START_EM: f64 = 3.2;
/// Indent per hierarchy level, in em.
const INDENT_EM: f64 = 1.0;
/// Label column width in em (from its start to the first value column).
const LABEL_COL_EM: f64 = 20.0;
/// Right padding inside a value column, in em.
const VALUE_PAD_EM: f64 = 0.3;
/// Row pitch as a multiple of the font size.
const ROW_PITCH_EM: f64 = 1.85;
/// A wrapped label's second line sits this many em under its first.
const WRAP_PITCH_EM: f64 = 1.5;
/// Header line pitch as a multiple of the font size.
const HEADER_PITCH_EM: f64 = 2.0;
/// Helvetica period advance per 1000 em (one placeholder dot).
const DOT_W: f64 = 278.0;
/// Placeholder dots stop this many em short of each side of their column.
const FILL_INSET_EM: f64 = 0.2;
/// Grey level of the shaded zebra rows.
const ZEBRA_GREY: f64 = 0.88;
/// Letter page width.
const PAGE_W: f64 = 612.0;

/// One body line of the table.
pub(super) enum NumRow {
    /// A numbered data row: hierarchy level, label, one value per column, bold.
    Data { level: usize, label: &'static str, values: Vec<String>, bold: bool },
    /// A label-only section row without a line number ("Addenda:").
    Section(&'static str),
    /// A numbered row whose label wraps: the number and the label's first part
    /// on one line, the rest of the label and the values on the next.
    Wrapped { level: usize, first: &'static str, rest: &'static str, values: Vec<String> },
    /// A numbered row whose every value cell holds dotted placeholder fill.
    Filled { level: usize, label: &'static str },
}

/// A line-numbered dense table: `annual` single-column year labels, then
/// `groups` of quarter columns (`(group label, quarter labels)`), body rows.
pub(super) struct NumSpec {
    pub(super) annual: Vec<&'static str>,
    pub(super) groups: Vec<(&'static str, Vec<&'static str>)>,
    pub(super) rows: Vec<NumRow>,
    pub(super) font_size: f64,
    /// Value column pitch in em (column width including its gap).
    pub(super) col_em: f64,
    /// Whether every other body row is shaded with a filled rectangle.
    pub(super) zebra: bool,
    /// Whether line numbers (and their `Line` headers) are drawn at both edges.
    pub(super) numbered: bool,
}

/// Header label over both line-number columns.
pub(super) const LINE_HEADER: &str = "Line";

impl NumSpec {
    pub(super) fn value_cols(&self) -> usize {
        self.annual.len() + self.groups.iter().map(|(_, q)| q.len()).sum::<usize>()
    }

    /// The grid the table must convert to, in the engine's colspan
    /// representation: the top header row holds `Line`, each single-column
    /// year label and each group label in the first column of its span, and
    /// `Line` over the right number column; the second header row holds the
    /// per-column quarter labels. Every body row is `number | label | values |
    /// number`; a section row is label-only; a wrapped label is joined into
    /// one cell; dotted placeholders are empty cells.
    pub(super) fn expected_rows(&self) -> Vec<Vec<String>> {
        let n = self.value_cols();
        let blank = |k: usize| vec![String::new(); k];
        let mut top = vec![LINE_HEADER.to_string(), String::new()];
        top.extend(self.annual.iter().map(|s| s.to_string()));
        let mut sub = blank(2 + self.annual.len());
        for (g, quarters) in &self.groups {
            top.push(g.to_string());
            top.extend(blank(quarters.len() - 1));
            sub.extend(quarters.iter().map(|s| s.to_string()));
        }
        top.push(LINE_HEADER.to_string());
        sub.push(String::new());
        let mut out = vec![top, sub];
        let mut no = 0usize;
        for r in &self.rows {
            let mut row = |label: String, values: Vec<String>, numbered: bool| {
                let num = if numbered {
                    no += 1;
                    no.to_string()
                } else {
                    String::new()
                };
                let mut cells = vec![num.clone(), label];
                cells.extend(values);
                cells.push(num);
                out.push(cells);
            };
            match r {
                NumRow::Data { label, values, .. } => row(label.to_string(), values.clone(), true),
                NumRow::Section(label) => row(label.to_string(), blank(n), false),
                NumRow::Wrapped { first, rest, values, .. } => row(format!("{first} {rest}"), values.clone(), true),
                NumRow::Filled { label, .. } => row(label.to_string(), blank(n), true),
            }
        }
        if !self.numbered {
            for row in &mut out {
                row.pop();
                row.remove(0);
            }
        }
        out
    }
}

fn text_op(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// Right-aligned text ending at `right`.
fn right_op(font: &str, size: f64, right: f64, y: f64, s: &str) -> String {
    text_op(font, size, right - text_width(s, size), y, s)
}

/// Centred text over `[x0, x1]`.
fn centred_op(font: &str, size: f64, x0: f64, x1: f64, y: f64, s: &str) -> String {
    text_op(font, size, 0.5 * (x0 + x1) - 0.5 * text_width(s, size), y, s)
}

fn value_left(spec: &NumSpec, c: usize) -> f64 {
    LEFT + spec.font_size * (LABEL_START_EM + LABEL_COL_EM + spec.col_em * c as f64)
}

fn value_right(spec: &NumSpec, c: usize) -> f64 {
    value_left(spec, c + 1) - VALUE_PAD_EM * spec.font_size
}

/// Right edge of the right line-number column.
fn right_number_edge(spec: &NumSpec) -> f64 {
    value_left(spec, spec.value_cols()) + NUMBER_COL_EM * spec.font_size
}

/// Line numbers drawn on one body line: `(left, right)`.
type Numbers = (Option<usize>, Option<usize>);

/// Left number, label, values and right number of one body line at `y`.
fn body_line(out: &mut String, spec: &NumSpec, y: f64, nums: Numbers, level: usize, label: &str, values: &[String], bold: bool) {
    let size = spec.font_size;
    let font = if bold { "F2" } else { "F1" };
    let nums = if spec.numbered { nums } else { (None, None) };
    if let Some(no) = nums.0 {
        out.push_str(&right_op(font, size, LEFT + NUMBER_COL_EM * size, y, &no.to_string()));
    }
    let x = LEFT + size * (LABEL_START_EM + INDENT_EM * level as f64);
    out.push_str(&text_op(font, size, x, y, label));
    for (c, v) in values.iter().enumerate() {
        out.push_str(&right_op(font, size, value_right(spec, c), y, v));
    }
    if let Some(no) = nums.1 {
        out.push_str(&right_op(font, size, right_number_edge(spec), y, &no.to_string()));
    }
}

/// Dotted placeholder fill in every value column at `y`.
fn fill_line(out: &mut String, spec: &NumSpec, y: f64) {
    let size = spec.font_size;
    let dot = DOT_W * size / 1000.0;
    for c in 0..spec.value_cols() {
        let (x0, x1) = (value_left(spec, c) + FILL_INSET_EM * size, value_right(spec, c));
        let n = ((x1 - x0) / dot).floor() as usize;
        out.push_str(&text_op("F1", size, x1 - n as f64 * dot, y, &".".repeat(n)));
    }
}

/// Zebra shading behind the body line at baseline `y` (drawn before the text).
fn shade(out: &mut String, spec: &NumSpec, y: f64, height: f64) {
    let size = spec.font_size;
    let (x0, x1) = (LEFT, right_number_edge(spec) + 0.5 * size);
    let y0 = y - 0.35 * size - (height - ROW_PITCH_EM * size).max(0.0);
    out.push_str(&format!(
        "{ZEBRA_GREY} g {x0:.2} {y0:.2} {:.2} {:.2} re f 0 g\n",
        x1 - x0,
        ROW_PITCH_EM * size + (height - ROW_PITCH_EM * size).max(0.0)
    ));
}

/// Content stream of one page carrying `spec` between a title and a footnote.
pub(super) fn num_page_content(spec: &NumSpec) -> String {
    let size = spec.font_size;
    let mut out = String::new();
    out.push_str(&text_op("F2", size * 1.4, LEFT, TITLE_Y, "Table 7q. Synthetic Output Measures: Change from Preceding Period"));
    let mut y = TITLE_Y - 2.0 * size * 1.4;
    let quarter_start = value_left(spec, spec.annual.len());
    let edge = value_left(spec, spec.value_cols());
    out.push_str(&centred_op("F1", size, quarter_start, edge, y, "Adjusted at annual synthetic rates"));
    y -= HEADER_PITCH_EM * size;
    if spec.numbered {
        out.push_str(&text_op("F1", size, LEFT, y, LINE_HEADER));
        out.push_str(&right_op("F1", size, right_number_edge(spec) + 0.5 * size, y, LINE_HEADER));
    }
    for (c, label) in spec.annual.iter().enumerate() {
        out.push_str(&centred_op("F1", size, value_left(spec, c), value_left(spec, c + 1), y, label));
    }
    let mut c = spec.annual.len();
    for (g, quarters) in &spec.groups {
        out.push_str(&centred_op("F1", size, value_left(spec, c), value_left(spec, c + quarters.len()), y, g));
        c += quarters.len();
    }
    y -= HEADER_PITCH_EM * size;
    let mut c = spec.annual.len();
    for (_, quarters) in &spec.groups {
        for q in quarters {
            out.push_str(&centred_op("F1", size, value_left(spec, c), value_left(spec, c + 1), y, q));
            c += 1;
        }
    }
    y -= HEADER_PITCH_EM * size;
    let pitch = ROW_PITCH_EM * size;
    let mut no = 0usize;
    for (i, r) in spec.rows.iter().enumerate() {
        let wrapped = matches!(r, NumRow::Wrapped { .. });
        let extra = if wrapped { WRAP_PITCH_EM * size } else { 0.0 };
        if spec.zebra && i % 2 == 0 {
            shade(&mut out, spec, y - extra, pitch + extra);
        }
        match r {
            NumRow::Data { level, label, values, bold } => {
                no += 1;
                body_line(&mut out, spec, y, (Some(no), Some(no)), *level, label, values, *bold);
            }
            NumRow::Section(label) => body_line(&mut out, spec, y, (None, None), 0, label, &[], true),
            NumRow::Wrapped { level, first, rest, values } => {
                no += 1;
                body_line(&mut out, spec, y, (Some(no), None), *level, first, &[], false);
                body_line(&mut out, spec, y - extra, (None, Some(no)), *level + 1, rest, values, false);
                y -= extra;
            }
            NumRow::Filled { level, label } => {
                no += 1;
                body_line(&mut out, spec, y, (Some(no), Some(no)), *level, label, &[], false);
                fill_line(&mut out, spec, y);
            }
        }
        y -= pitch;
    }
    y -= pitch;
    out.push_str(&text_op("F1", size, LEFT, y, "1. Synthetic placeholder measures, deflated by a synthetic index."));
    debug_assert!(right_number_edge(spec) < PAGE_W, "table runs off the page");
    out
}

/// Deterministic signed one-decimal value for body row `r`, column `c`; every
/// seventh column carries a two-digit negative (the widest value).
pub(super) fn num_value(r: usize, c: usize) -> String {
    if (r + c) % 7 == 3 {
        return format!("-{}.{}", 10 + (r * 3 + c) % 15, (r + c) % 10);
    }
    let tenths = ((r * 37 + c * 53) % 251) as i64 - 50;
    format!("{}{}.{}", if tenths < 0 { "-" } else { "" }, tenths.abs() / 10, tenths.abs() % 10)
}
