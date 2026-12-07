//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic builder for borderless *statistical* tables in the style of
//! government/financial outlook reports: a label column whose labels run out
//! in dot leaders up to the first value column, many right-aligned numeric
//! columns, a two-level header (group labels centred over column groups, then
//! one label per column) and `-` placeholders for missing values. All content
//! is synthetic placeholder text.

use super::regression_tests_common::*;

/// Left page margin.
const LEFT: f64 = 36.0;
/// Baseline of the title line.
const TITLE_Y: f64 = 760.0;
/// Label column width in em.
const LABEL_COL_EM: f64 = 24.0;
/// Value column width in em.
const VALUE_COL_EM: f64 = 5.0;
/// Right padding inside a value column, in em.
const VALUE_PAD_EM: f64 = 0.4;
/// Row pitch as a multiple of the font size.
const ROW_PITCH_EM: f64 = 1.5;
/// Extra blank space before a new row group, in row pitches.
const GROUP_GAP_ROWS: f64 = 1.0;
/// Indent per hierarchy level, in em.
const INDENT_EM: f64 = 1.5;
/// A `-` placeholder ends this many points short of the value column edge
/// (producers right-align it on a figure space).
const DASH_INSET_PT: f64 = 1.0;
/// Helvetica advance widths per 1000 em.
const DIGIT_W: f64 = 556.0;
const POINT_W: f64 = 278.0;
const MINUS_W: f64 = 333.0;
const SPACE_W: f64 = 278.0;
const AVG_LETTER_W: f64 = 560.0;
/// Helvetica-Bold letters run up to this much wider than [`text_width`]'s
/// regular-weight estimate; bold words positioned one by one advance by it.
const BOLD_WIDTH_SLACK: f64 = 1.15;
/// Letter page size.
const PAGE_W: i64 = 612;
const PAGE_H: i64 = 792;

/// How the dot leader between a label and its first value is drawn.
#[derive(Clone, Copy)]
pub(super) enum Leader {
    /// Dots fill the whole gap from the label to the first value column.
    Full,
    /// Only this many dots, ending at the first value column.
    Short(usize),
    /// Dots fill the gap, each dot its own positioned glyph run.
    PerGlyph,
}

/// One body row: hierarchy level, label, values (`None` = no value drawn),
/// whether a leader is drawn, bold weight.
pub(super) struct StatRow {
    pub(super) level: usize,
    pub(super) label: &'static str,
    pub(super) values: Vec<String>,
    pub(super) leader: bool,
    pub(super) bold: bool,
    /// Extra blank space above this row (a new row group).
    pub(super) gap_before: bool,
}

/// A statistical table: `groups` are `(label, column count)` centred over
/// their columns, `sub` one label per value column, an optional bold section
/// label row above the body, and the body rows.
pub(super) struct StatSpec {
    pub(super) groups: Vec<(&'static str, usize)>,
    pub(super) sub: Vec<&'static str>,
    pub(super) section: Option<&'static str>,
    pub(super) rows: Vec<StatRow>,
    pub(super) font_size: f64,
    pub(super) leader: Leader,
    /// Gap in points between the leader's last dot and the widest first value.
    pub(super) leader_gap: f64,
    /// Blank rows between the per-column header row and the body.
    pub(super) header_gap_rows: f64,
}

impl StatSpec {
    pub(super) fn value_cols(&self) -> usize {
        self.sub.len()
    }

    /// The grid the table must convert to: the group row as the GFM header
    /// row (each group label in the first column of its span, the covered
    /// columns empty — the engine's colspan representation), the per-column
    /// label row, the section label row, then every body row with its label
    /// stripped of leader dots and every value (or `-`) in its own column.
    pub(super) fn expected_rows(&self) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        let mut group_row = vec![String::new()];
        for (label, n) in &self.groups {
            group_row.push(label.to_string());
            group_row.extend(std::iter::repeat_n(String::new(), n - 1));
        }
        out.push(group_row);
        let mut sub_row = vec![String::new()];
        sub_row.extend(self.sub.iter().map(|s| s.to_string()));
        out.push(sub_row);
        if let Some(section) = self.section {
            let mut row = vec![section.to_string()];
            row.extend(std::iter::repeat_n(String::new(), self.value_cols()));
            out.push(row);
        }
        for r in &self.rows {
            let mut row = vec![r.label.to_string()];
            row.extend(r.values.iter().cloned());
            out.push(row);
        }
        out
    }
}

/// Approximate Helvetica advance of `s` at `size`.
pub(super) fn text_width(s: &str, size: f64) -> f64 {
    let units: f64 = s
        .chars()
        .map(|c| match c {
            '0'..='9' => DIGIT_W,
            '.' | ',' => POINT_W,
            '-' => MINUS_W,
            ' ' => SPACE_W,
            _ => AVG_LETTER_W,
        })
        .sum();
    units * size / 1000.0
}

fn text_op(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// Left edge of value column `c`.
fn col_left(spec: &StatSpec, c: usize) -> f64 {
    LEFT + spec.font_size * (LABEL_COL_EM + VALUE_COL_EM * c as f64)
}

/// Right edge (alignment edge) of the text in value column `c`.
fn col_text_right(spec: &StatSpec, c: usize) -> f64 {
    col_left(spec, c + 1) - VALUE_PAD_EM * spec.font_size
}

/// Draw the leader for a row whose label ends at `label_end`.
fn draw_leader(out: &mut String, spec: &StatSpec, font: &str, label_end: f64, leader_end: f64, y: f64) {
    let size = spec.font_size;
    let dot = POINT_W * size / 1000.0;
    let start = label_end + 2.0 * SPACE_W * size / 1000.0;
    let fill = ((leader_end - start) / dot).floor().max(0.0) as usize;
    match spec.leader {
        Leader::Full => {
            let n = fill;
            out.push_str(&text_op(font, size, leader_end - n as f64 * dot, y, &".".repeat(n)));
        }
        Leader::Short(k) => {
            let n = k.min(fill);
            out.push_str(&text_op(font, size, leader_end - n as f64 * dot, y, &".".repeat(n)));
        }
        Leader::PerGlyph => {
            for i in 0..fill {
                out.push_str(&text_op(font, size, leader_end - (fill - i) as f64 * dot, y, "."));
            }
        }
    }
}

/// Content stream of one page carrying `spec` between a title and footnotes.
pub(super) fn stat_page_content(spec: &StatSpec) -> String {
    let size = spec.font_size;
    let pitch = ROW_PITCH_EM * size;
    let mut out = String::new();
    out.push_str(&text_op("F2", size * 1.3, LEFT, TITLE_Y, "Table 9z. Synthetic Output Survey (units per day)"));
    let mut y = TITLE_Y - 1.6 * size * 1.3;
    out.push_str(&text_op("F1", size * 1.3, LEFT, y, "Synthetic Agency  |  Quarterly Outlook - Sample Edition"));
    y -= 1.6 * size * 1.3;
    let mut c = 0usize;
    for (label, n) in &spec.groups {
        let (x0, x1) = (col_left(spec, c), col_left(spec, c + n));
        let x = 0.5 * (x0 + x1) - 0.5 * text_width(label, size);
        out.push_str(&text_op("F2", size, x, y, label));
        c += n;
    }
    y -= pitch;
    for (c, label) in spec.sub.iter().enumerate() {
        let x = 0.5 * (col_left(spec, c) + col_left(spec, c + 1)) - 0.5 * text_width(label, size);
        out.push_str(&text_op("F2", size, x, y, label));
    }
    y -= pitch * (1.0 + spec.header_gap_rows);
    if let Some(section) = spec.section {
        // Each word positioned on its own, as typesetters emit justified or
        // kerned labels: the line is read word by word, not as one run.
        let mut x = LEFT;
        for word in section.split(' ') {
            out.push_str(&text_op("F2", size, x, y, word));
            x += BOLD_WIDTH_SLACK * text_width(word, size) + text_width(" ", size);
        }
        y -= pitch;
    }
    // Every leader ends the same `leader_gap` before the widest first value.
    let widest = spec
        .rows
        .iter()
        .filter_map(|r| r.values.first())
        .map(|v| text_width(v, size))
        .fold(0.0, f64::max);
    let leader_end = col_text_right(spec, 0) - widest - spec.leader_gap;
    for r in &spec.rows {
        if r.gap_before {
            y -= GROUP_GAP_ROWS * pitch;
        }
        let font = if r.bold { "F2" } else { "F1" };
        let x = LEFT + INDENT_EM * size * r.level as f64;
        out.push_str(&text_op(font, size, x, y, r.label));
        if r.leader {
            draw_leader(&mut out, spec, font, x + text_width(r.label, size), leader_end, y);
        }
        for (c, v) in r.values.iter().enumerate() {
            let inset = if v == "-" { DASH_INSET_PT } else { 0.0 };
            let vx = col_text_right(spec, c) - inset - text_width(v, size);
            out.push_str(&text_op(font, size, vx, y, v));
        }
        y -= pitch;
    }
    y -= pitch;
    out.push_str(&text_op("F1", size, LEFT, y, "(a) Includes every synthetic placeholder stream counted in the survey."));
    y -= pitch;
    out.push_str(&text_op("F1", size, LEFT, y, "- = no data available"));
    out
}

/// PDF of one page per content stream, `F1` = Helvetica, `F2` = Helvetica-Bold.
pub(super) fn stat_pages_pdf(contents: &[String]) -> Vec<u8> {
    let mut doc = lopdf::Document::new();
    let regular = helvetica_font(&mut doc);
    let mut bold = lopdf::Dictionary::new();
    bold.set(b"Type", lopdf::Object::Name(b"Font".to_vec()));
    bold.set(b"Subtype", lopdf::Object::Name(b"Type1".to_vec()));
    bold.set(b"BaseFont", lopdf::Object::Name(b"Helvetica-Bold".to_vec()));
    bold.set(b"Encoding", lopdf::Object::Name(b"WinAnsiEncoding".to_vec()));
    let bold = doc.add_object(lopdf::Object::Dictionary(bold));
    let mut pages = lopdf::Dictionary::new();
    pages.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
    pages.set(b"Count", lopdf::Object::Integer(contents.len() as i64));
    let pages_id = doc.add_object(lopdf::Object::Dictionary(pages));
    let mut kids = Vec::new();
    for content in contents {
        let cid = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
            lopdf::Dictionary::new(),
            content.as_bytes().to_vec(),
        )));
        let mut fonts = lopdf::Dictionary::new();
        fonts.set(b"F1", lopdf::Object::Reference(regular));
        fonts.set(b"F2", lopdf::Object::Reference(bold));
        let mut res = lopdf::Dictionary::new();
        res.set(b"Font", lopdf::Object::Dictionary(fonts));
        let mut page = lopdf::Dictionary::new();
        page.set(b"Type", lopdf::Object::Name(b"Page".to_vec()));
        page.set(b"Parent", lopdf::Object::Reference(pages_id));
        let media = [0, 0, PAGE_W, PAGE_H].iter().map(|v| lopdf::Object::Integer(*v)).collect();
        page.set(b"MediaBox", lopdf::Object::Array(media));
        page.set(b"Contents", lopdf::Object::Reference(cid));
        page.set(b"Resources", lopdf::Object::Dictionary(res));
        kids.push(lopdf::Object::Reference(doc.add_object(lopdf::Object::Dictionary(page))));
    }
    doc.get_object_mut(pages_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(b"Kids", lopdf::Object::Array(kids));
    finish_catalog(&mut doc, pages_id)
}

/// Deterministic synthetic value for body row `r`, column `c`, with
/// `int_digits` digits before the decimal point.
pub(super) fn synth_value(r: usize, c: usize, int_digits: u32) -> String {
    let base = 10f64.powi(int_digits as i32 - 1);
    let v = base + ((r * 37 + c * 53) % 89) as f64 * base / 100.0 + ((r * 7 + c * 3) % 100) as f64 / 100.0;
    format!("{v:.2}")
}

/// Points between the end of `row`'s label and the left edge of the first
/// value column (the start of its widest value), as drawn by
/// [`stat_page_content`].
pub(super) fn label_gap_to_values(spec: &StatSpec, row: &StatRow) -> f64 {
    let size = spec.font_size;
    let widest = spec.rows.iter().filter_map(|r| r.values.first()).map(|v| text_width(v, size)).fold(0.0, f64::max);
    let label_end = LEFT + INDENT_EM * size * row.level as f64 + text_width(row.label, size);
    col_text_right(spec, 0) - widest - label_end
}
