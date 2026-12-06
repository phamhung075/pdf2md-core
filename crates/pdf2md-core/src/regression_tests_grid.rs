//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Shared synthetic table-page builder for the end-to-end table regression
//! tests: draws one or more grids (bold header rows, ruled or borderless,
//! left/right-aligned cells) between prose lines, in the same vector idioms
//! as the eval corpus — ruled header cells boxed with `re`, body rows ruled
//! with `m`/`l` segments. All content is synthetic placeholder text.

use super::regression_tests_common::*;

/// Left page margin of the synthetic layout.
pub(super) const LEFT: f64 = 72.0;
/// Baseline of the first prose line.
pub(super) const TOP: f64 = 730.0;
/// Prose line pitch.
pub(super) const LEADING: f64 = 12.5;
/// Gap between a prose block and a table.
pub(super) const BLOCK_GAP: f64 = 9.0;
/// Prose font size.
const PROSE_SIZE: f64 = 10.0;
/// Horizontal padding inside a cell.
const CELL_PAD: f64 = 4.0;
/// Baseline offset below a row's top edge, as a fraction of the row height.
const BASELINE_FRACTION: f64 = 0.7;
/// Helvetica advance widths (per 1000 em) for the glyphs right-aligned
/// numeric cells use; letters fall back to an average width.
const DIGIT_W: f64 = 556.0;
const POINT_W: f64 = 278.0;
const MINUS_W: f64 = 333.0;
const AVG_LETTER_W: f64 = 540.0;
/// Letter page size.
const PAGE_W: i64 = 612;
const PAGE_H: i64 = 792;

pub(super) const PROSE_BEFORE: [&str; 2] = [
    "Vector journal window target symbol jacket climate hollow mirror tablet delta.",
    "Prairie archive clover module timber credit lantern basin frame pillar spring.",
];
pub(super) const PROSE_AFTER: [&str; 2] = [
    "Fossil tunnel lantern coastal market helmet circle spiral temple relay rabbit.",
    "Spiral amber elbow output castle falcon current device saddle walnut meadow.",
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Align {
    Left,
    Right,
}

/// A synthetic table: `header` rows are drawn bold, `spans` merge header
/// cells as `(row, col, width)` (centered text, covered cells empty).
pub(super) struct GridSpec {
    pub(super) header: Vec<Vec<&'static str>>,
    pub(super) body: Vec<Vec<&'static str>>,
    pub(super) spans: Vec<(usize, usize, usize)>,
    pub(super) col_widths: Vec<f64>,
    pub(super) align: Vec<Align>,
    pub(super) ruled: bool,
    pub(super) font_size: f64,
    pub(super) row_height: f64,
}

impl GridSpec {
    pub(super) fn width(&self) -> f64 {
        self.col_widths.iter().sum()
    }

    /// Every drawn row (header rows first) as owned strings.
    pub(super) fn drawn_rows(&self) -> Vec<Vec<String>> {
        self.header
            .iter()
            .chain(self.body.iter())
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect()
    }
}

fn text_width(s: &str, size: f64) -> f64 {
    let units: f64 = s
        .chars()
        .map(|c| match c {
            '0'..='9' => DIGIT_W,
            '.' | ',' => POINT_W,
            '-' => MINUS_W,
            _ => AVG_LETTER_W,
        })
        .sum();
    units * size / 1000.0
}

fn span_of(g: &GridSpec, r: usize, c: usize) -> usize {
    g.spans.iter().find(|s| s.0 == r && s.1 == c).map_or(1, |s| s.2)
}

fn covered(g: &GridSpec, r: usize, c: usize) -> bool {
    g.spans.iter().any(|s| s.0 == r && c > s.1 && c < s.1 + s.2)
}

fn text_op(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// Draw prose `lines` from baseline `y`; returns the next free baseline.
pub(super) fn draw_prose(out: &mut String, mut y: f64, lines: &[&str]) -> f64 {
    for line in lines {
        out.push_str(&text_op("F1", PROSE_SIZE, LEFT, y, line));
        y -= LEADING;
    }
    y
}

/// Draw `g` with its top-left corner at `(x0, top)`; returns its bottom edge.
pub(super) fn draw_grid(out: &mut String, g: &GridSpec, x0: f64, mut top: f64) -> f64 {
    let width = g.width();
    if g.ruled {
        out.push_str(&format!("{x0:.2} {top:.2} m {:.2} {top:.2} l S\n", x0 + width));
    }
    let rows: Vec<(bool, &Vec<&str>)> = g
        .header
        .iter()
        .map(|r| (true, r))
        .chain(g.body.iter().map(|r| (false, r)))
        .collect();
    for (r, (is_header, cells)) in rows.iter().enumerate() {
        let base = top - g.row_height * BASELINE_FRACTION;
        let bottom = top - g.row_height;
        let mut cx = x0;
        for c in 0..g.col_widths.len() {
            let span = if *is_header { span_of(g, r, c) } else { 1 };
            let is_covered = *is_header && covered(g, r, c);
            let w: f64 = g.col_widths[c..(c + span).min(g.col_widths.len())].iter().sum();
            let text = cells[c];
            if !is_covered && !text.is_empty() {
                let tw = text_width(text, g.font_size);
                let x = if span > 1 {
                    cx + (w - tw) / 2.0
                } else if *is_header || g.align[c] == Align::Left {
                    cx + CELL_PAD
                } else {
                    cx + w - CELL_PAD - tw
                };
                let font = if *is_header { "F2" } else { "F1" };
                out.push_str(&text_op(font, g.font_size, x, base, text));
            }
            if g.ruled && *is_header && !is_covered {
                out.push_str(&format!("{cx:.2} {bottom:.2} {w:.2} {:.2} re S\n", g.row_height));
            } else if g.ruled && !*is_header && c > 0 {
                out.push_str(&format!("{cx:.2} {top:.2} m {cx:.2} {bottom:.2} l S\n"));
            }
            cx += g.col_widths[c];
        }
        if g.ruled && !*is_header {
            let right = x0 + width;
            out.push_str(&format!("{x0:.2} {bottom:.2} m {right:.2} {bottom:.2} l S\n"));
            out.push_str(&format!("{x0:.2} {top:.2} m {x0:.2} {bottom:.2} l S\n"));
            out.push_str(&format!("{right:.2} {top:.2} m {right:.2} {bottom:.2} l S\n"));
        }
        top = bottom;
    }
    top
}

/// Content stream of prose, the single table `g` at the left margin, prose.
pub(super) fn single_grid_content(g: &GridSpec) -> String {
    let mut out = String::new();
    let y = draw_prose(&mut out, TOP, &PROSE_BEFORE);
    let bottom = draw_grid(&mut out, g, LEFT, y - BLOCK_GAP);
    draw_prose(&mut out, bottom - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    out
}

/// One-page PDF over `content` with `F1` = Helvetica, `F2` = Helvetica-Bold.
pub(super) fn page_pdf(content: String) -> Vec<u8> {
    let mut doc = lopdf::Document::new();
    let regular = helvetica_font(&mut doc);
    let mut bold = lopdf::Dictionary::new();
    bold.set(b"Type", lopdf::Object::Name(b"Font".to_vec()));
    bold.set(b"Subtype", lopdf::Object::Name(b"Type1".to_vec()));
    bold.set(b"BaseFont", lopdf::Object::Name(b"Helvetica-Bold".to_vec()));
    bold.set(b"Encoding", lopdf::Object::Name(b"WinAnsiEncoding".to_vec()));
    let bold = doc.add_object(lopdf::Object::Dictionary(bold));
    let content = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        content.into_bytes(),
    )));
    let mut pages = lopdf::Dictionary::new();
    pages.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
    pages.set(b"Count", lopdf::Object::Integer(1));
    let pages_id = doc.add_object(lopdf::Object::Dictionary(pages));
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
    page.set(b"Contents", lopdf::Object::Reference(content));
    page.set(b"Resources", lopdf::Object::Dictionary(res));
    let page_id = doc.add_object(lopdf::Object::Dictionary(page));
    doc.get_object_mut(pages_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(b"Kids", lopdf::Object::Array(vec![lopdf::Object::Reference(page_id)]));
    finish_catalog(&mut doc, pages_id)
}

/// Every GFM table in `md`, emphasis stripped and cells trimmed.
pub(super) fn gfm_tables(md: &str) -> Vec<Vec<Vec<String>>> {
    parse_gfm_tables(md)
        .iter()
        .map(|t| {
            t.iter()
                .map(|r| r.iter().map(|c| strip_emphasis(c).trim().to_string()).collect())
                .collect()
        })
        .collect()
}
