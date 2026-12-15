//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Vector charts on a prose page: a plot with gridlines, small numeric tick
//! labels, data labels and a legend, set beside or between 10pt paragraphs.
//! The chart labels must not become tables, must not drag the body-size
//! estimate down (which grades every body line as a heading), and must not be
//! woven into the prose beside them. All content is synthetic.

use super::regression_tests_common::*;
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

const PAGE_W: f64 = 612.0;
const PAGE_H: f64 = 792.0;
pub(crate) const BODY: f64 = 10.0;
const LEADING: f64 = 12.0;
const TICK: f64 = 7.0;
const DATA: f64 = 6.0;
const CHART_TITLE: f64 = 8.5;
/// Helvetica digit advance per 1000 em; letters are estimated at this too.
const GLYPH_W: f64 = 0.556;
pub(crate) const TICK_COUNT: usize = 5;
pub(crate) const TICK_GAP: f64 = 3.0;

fn width(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * GLYPH_W * size
}

/// Raw content-stream builder: `F1` Helvetica, `F2` Helvetica-Bold.
#[derive(Default)]
pub(crate) struct Page {
    ops: Vec<String>,
}

impl Page {
    /// The page's content stream.
    pub(crate) fn content(&self) -> String {
        self.ops.join("\n")
    }
    pub(crate) fn text(&mut self, bold: bool, size: f64, x: f64, y: f64, s: &str) {
        let font = if bold { "F2" } else { "F1" };
        self.ops.push(format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET", pdf_string(s)));
    }
    /// Consecutive runs, each `(size, rise, text)`, placed at their real
    /// Helvetica advances so a raised footnote marker sits exactly after the
    /// word it follows.
    pub(crate) fn runs(&mut self, mut x: f64, y: f64, parts: &[(f64, f64, &str)]) {
        for &(size, rise, s) in parts {
            self.text(false, size, x, y + rise, s);
            x += s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0;
        }
    }
    pub(crate) fn right(&mut self, size: f64, x1: f64, y: f64, s: &str) {
        self.text(false, size, x1 - width(s, size), y, s);
    }
    pub(crate) fn centred(&mut self, size: f64, cx: f64, y: f64, s: &str) {
        self.text(false, size, cx - width(s, size) / 2.0, y, s);
    }
    pub(crate) fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.ops.push(format!("0.5 w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S"));
    }
    pub(crate) fn frame(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.ops.push(format!("0.5 w {x:.2} {y:.2} {w:.2} {h:.2} re S"));
    }
    pub(crate) fn bar(&mut self, x: f64, y: f64, w: f64, h: f64, gray: f64) {
        self.ops.push(format!("q {gray} g {x:.2} {y:.2} {w:.2} {h:.2} re f Q"));
    }
    /// Paint a closed path (four corners, not an `re`).
    pub(crate) fn fill_path(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, gray: f64) {
        self.ops.push(format!("q {gray} g {x0:.2} {y0:.2} m {x1:.2} {y0:.2} l {x1:.2} {y1:.2} l {x0:.2} {y1:.2} l h f Q"));
    }
    /// Wrap `words` into lines of at most `max_w` points at the body size,
    /// draw them from baseline `y` down, and return the next free baseline.
    pub(crate) fn para(&mut self, x: f64, mut y: f64, max_w: f64, text: &str) -> f64 {
        let mut cur = String::new();
        for w in text.split_whitespace() {
            let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
            if width(&next, BODY) > max_w && !cur.is_empty() {
                self.text(false, BODY, x, y, &cur);
                y -= LEADING;
                cur = w.to_string();
            } else {
                cur = next;
            }
        }
        if !cur.is_empty() {
            self.text(false, BODY, x, y, &cur);
            y -= LEADING;
        }
        y - LEADING
    }
}

/// Plot rectangle inside a chart.
pub(crate) struct Plot {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
    pub(crate) top: f64,
}

/// A framed column chart: bold title, a `$T` value axis with gridlines,
/// one bar per year with a percent data label, and a legend row.
pub(crate) fn column_chart(p: &mut Page, x0: f64, top: f64, w: f64, h: f64, values: &[f64]) {
    p.frame(x0, top - h, w, h);
    p.text(true, CHART_TITLE, x0 + 6.0, top - 14.0, "Figure 2: Gross Receipts by Year");
    p.bar(x0 + 6.0, top - 26.0, 5.0, 5.0, 0.3);
    p.text(false, TICK, x0 + 14.0, top - 26.0, "Receipts");
    let plot = Plot { left: x0 + 34.0, right: x0 + w - 8.0, bottom: top - h + 22.0, top: top - 40.0 };
    for i in 0..=TICK_COUNT {
        let y = plot.bottom + (plot.top - plot.bottom) * i as f64 / TICK_COUNT as f64;
        p.line(plot.left, y, plot.right, y);
        p.right(TICK, plot.left - TICK_GAP, y - 2.5, &format!("${:.1}T", i as f64 * 0.5));
    }
    let slot = (plot.right - plot.left) / values.len() as f64;
    for (k, v) in values.iter().enumerate() {
        let cx = plot.left + (k as f64 + 0.5) * slot;
        let bh = v * (plot.top - plot.bottom);
        p.bar(cx - slot * 0.3, plot.bottom, slot * 0.6, bh, 0.5);
        p.centred(DATA, cx, plot.bottom + bh + 2.0, &format!("{:.0}%", v * 100.0));
        p.centred(TICK, cx, plot.bottom - TICK - TICK_GAP, &format!("{}", 2019 + k));
    }
}

/// A framed stacked-column chart with percent labels inside the segments.
pub(crate) fn stacked_chart(p: &mut Page, x0: f64, top: f64, w: f64, h: f64, stacks: &[[f64; 3]]) {
    p.frame(x0, top - h, w, h);
    p.text(true, CHART_TITLE, x0 + 6.0, top - 14.0, "Figure 3: Share of Filings by Channel");
    let mut lx = x0 + 6.0;
    for (name, gray) in [("Paper", 0.3), ("Online", 0.6), ("Agent", 0.82)] {
        p.bar(lx, top - 26.0, 5.0, 5.0, gray);
        p.text(false, TICK, lx + 8.0, top - 26.0, name);
        lx += 50.0;
    }
    let plot = Plot { left: x0 + 34.0, right: x0 + w - 8.0, bottom: top - h + 22.0, top: top - 40.0 };
    for i in 0..=TICK_COUNT {
        let y = plot.bottom + (plot.top - plot.bottom) * i as f64 / TICK_COUNT as f64;
        p.line(plot.left, y, plot.right, y);
        p.right(TICK, plot.left - TICK_GAP, y - 2.5, &format!("{}%", i * 20));
    }
    let slot = (plot.right - plot.left) / stacks.len() as f64;
    for (k, seg) in stacks.iter().enumerate() {
        let cx = plot.left + (k as f64 + 0.5) * slot;
        let mut base = plot.bottom;
        for (s, v) in seg.iter().enumerate() {
            let sh = v * (plot.top - plot.bottom);
            p.bar(cx - slot * 0.25, base, slot * 0.5, sh, [0.3, 0.6, 0.82][s]);
            p.centred(DATA, cx, base + sh / 2.0 - 2.0, &format!("{:.0}%", v * 100.0));
            base += sh;
        }
        p.centred(TICK, cx, plot.bottom - TICK - TICK_GAP, &format!("{}", 2019 + k));
    }
}

fn pdf_with_fonts(content: &str) -> Vec<u8> {
    let mut doc = lopdf::Document::new();
    let regular = helvetica_font(&mut doc);
    let mut bold = lopdf::Dictionary::new();
    bold.set(b"Type", lopdf::Object::Name(b"Font".to_vec()));
    bold.set(b"Subtype", lopdf::Object::Name(b"Type1".to_vec()));
    bold.set(b"BaseFont", lopdf::Object::Name(b"Helvetica-Bold".to_vec()));
    bold.set(b"Encoding", lopdf::Object::Name(b"WinAnsiEncoding".to_vec()));
    let bold = doc.add_object(lopdf::Object::Dictionary(bold));
    let cid = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        content.as_bytes().to_vec(),
    )));
    let mut fonts = lopdf::Dictionary::new();
    fonts.set(b"F1", lopdf::Object::Reference(regular));
    fonts.set(b"F2", lopdf::Object::Reference(bold));
    let mut res = lopdf::Dictionary::new();
    res.set(b"Font", lopdf::Object::Dictionary(fonts));
    let mut pages = lopdf::Dictionary::new();
    pages.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
    pages.set(b"Count", lopdf::Object::Integer(1));
    let pages_id = doc.add_object(lopdf::Object::Dictionary(pages.clone()));
    let mut page = lopdf::Dictionary::new();
    page.set(b"Type", lopdf::Object::Name(b"Page".to_vec()));
    page.set(b"Parent", lopdf::Object::Reference(pages_id));
    page.set(
        b"MediaBox",
        lopdf::Object::Array(vec![0.into(), 0.into(), (PAGE_W as i64).into(), (PAGE_H as i64).into()]),
    );
    page.set(b"Contents", lopdf::Object::Reference(cid));
    page.set(b"Resources", lopdf::Object::Dictionary(res));
    let pid = doc.add_object(lopdf::Object::Dictionary(page));
    pages.set(b"Kids", lopdf::Object::Array(vec![lopdf::Object::Reference(pid)]));
    *doc.get_object_mut(pages_id).unwrap() = lopdf::Object::Dictionary(pages);
    finish_catalog(&mut doc, pages_id)
}

pub(crate) fn convert(p: &Page) -> String {
    let bytes = pdf_with_fonts(&p.ops.join("\n"));
    convert_pdf_bytes_to_markdown(&bytes, &ConversionOptions::default())
        .expect("synthetic chart page converts")
        .markdown
}

/// The markdown as one whitespace-normalized string without emphasis marks.
pub(crate) fn flat(md: &str) -> String {
    strip_emphasis(md).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) const PARAS: [&str; 3] = [
    "Collections rose again this year as receipts from every channel grew faster than the \
     rate of inflation, and the agency processed more returns than in any earlier period.",
    "Refunds issued to individuals fell slightly while the average refund amount increased, \
     which reflects the larger credits claimed by families with children under six.",
    "Business filings continued their steady climb and the share of returns sent \
     electronically reached a new high for the fifth year in a row across all regions.",
];

/// Heading over a narrow text column; a sidebar beside it holds a framed
/// column chart over a framed stacked chart, so the chart labels outnumber
/// the body lines (the shape that drags a mode-based body size down).
pub(crate) fn chart_beside_prose() -> Page {
    let mut p = Page::default();
    p.text(true, 20.0, 40.0, 740.0, "Annual Revenue Review");
    let mut y = 700.0;
    for para in PARAS {
        y = p.para(40.0, y, 250.0, para);
    }
    column_chart(&mut p, 320.0, 712.0, 250.0, 230.0, &[0.42, 0.55, 0.61, 0.58, 0.73, 0.86]);
    stacked_chart(&mut p, 320.0, 470.0, 250.0, 230.0, &STACKS);
    p
}

pub(crate) const STACKS: [[f64; 3]; 5] =
    [[0.30, 0.12, 0.08], [0.22, 0.21, 0.11], [0.28, 0.15, 0.07], [0.20, 0.24, 0.12], [0.25, 0.18, 0.10]];

/// A paragraph, a full-width stacked chart, another paragraph.
fn stacked_between_paragraphs() -> Page {
    let mut p = Page::default();
    p.text(true, 20.0, 40.0, 740.0, "Filing Channels");
    let y = p.para(40.0, 700.0, 520.0, PARAS[0]);
    stacked_chart(&mut p, 40.0, y, 520.0, 250.0, &STACKS);
    p.para(40.0, y - 270.0, 520.0, PARAS[1]);
    p
}

pub(crate) fn heading_lines(md: &str) -> Vec<&str> {
    md.lines().filter(|l| l.trim_start().starts_with('#')).collect()
}

#[test]
fn chart_labels_beside_prose_never_become_a_table() {
    let md = convert(&chart_beside_prose());
    let tables = parse_gfm_tables(&md);
    assert!(tables.is_empty(), "chart tick/data labels formed a table: {tables:?}\n{md}");
}

#[test]
fn chart_labels_do_not_turn_body_lines_into_headings() {
    let md = convert(&chart_beside_prose());
    let headings = heading_lines(&md);
    assert_eq!(headings, vec!["# Annual Revenue Review"], "only the page title is a heading:\n{md}");
    let md = convert(&stacked_between_paragraphs());
    let headings = heading_lines(&md);
    assert_eq!(headings, vec!["# Filing Channels"], "only the page title is a heading:\n{md}");
}

#[test]
fn prose_beside_a_chart_stays_one_paragraph_in_order() {
    let md = convert(&chart_beside_prose());
    let text = flat(&md);
    let mut at = 0;
    for para in PARAS {
        let para = para.split_whitespace().collect::<Vec<_>>().join(" ");
        let found = text[at..].find(&para);
        assert!(found.is_some(), "paragraph broken or out of order: {para:?}\n{md}");
        at += found.unwrap() + para.len();
    }
}

#[test]
fn chart_text_is_kept_as_one_compact_block() {
    let md = convert(&chart_beside_prose());
    let text = flat(&md);
    for label in ["Figure 2: Gross Receipts by Year", "Receipts", "$0.0T", "$2.5T", "2019", "2024", "86%"] {
        assert!(text.contains(label), "chart label {label:?} lost:\n{md}");
    }
    // The chart's text is one block: no prose line sits between the chart
    // title and the chart's last label.
    let title = md.find("Figure 2").expect("chart title");
    let last = md.rfind("2024").expect("last category label");
    assert!(title < last, "chart title after its labels:\n{md}");
    let block = &md[title..last];
    for prose in ["Collections rose", "Refunds issued", "Business filings", "every channel", "fifth year"] {
        assert!(!block.contains(prose), "prose {prose:?} woven into the chart block:\n{md}");
    }
}

#[test]
fn stacked_chart_between_paragraphs_keeps_paragraphs_whole() {
    let md = convert(&stacked_between_paragraphs());
    assert!(parse_gfm_tables(&md).is_empty(), "stacked chart became a table:\n{md}");
    let text = flat(&md);
    for para in &PARAS[..2] {
        let para = para.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(&para), "paragraph split: {para:?}\n{md}");
    }
    for label in ["Figure 3", "Paper", "80%", "2023"] {
        assert!(text.contains(label), "chart label {label:?} lost:\n{md}");
    }
}

/// A ruled table whose row labels are consecutive years (an arithmetic,
/// evenly spaced column, like a chart axis) stays a table.
#[test]
fn year_rows_of_a_ruled_table_are_not_a_chart_axis() {
    let mut p = Page::default();
    p.text(true, 14.0, 40.0, 740.0, "Returns Filed by Year");
    let cols = [40.0, 200.0, 300.0, 400.0];
    let header = ["Fiscal year", "Individual", "Business", "Total"];
    let mut y = 700.0;
    for (c, h) in cols.iter().zip(header) {
        p.text(true, BODY, *c, y, h);
    }
    p.line(40.0, y - 4.0, 470.0, y - 4.0);
    for (i, year) in (2016..2026).enumerate() {
        y -= 16.0;
        let a = 140.5 + i as f64 * 1.7;
        let b = 9.25 + (i % 3) as f64 * 0.4;
        let row = [format!("{year}"), format!("{a:.1}"), format!("{b:.2}"), format!("{:.1}", a + b)];
        p.text(false, BODY, cols[0], y, &row[0]);
        for (c, v) in cols[1..].iter().zip(&row[1..]) {
            p.right(BODY, c + 60.0, y, v);
        }
        p.line(40.0, y - 4.0, 470.0, y - 4.0);
    }
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "the year table must survive:\n{md}");
    assert!(tables[0].len() >= 10 && tables[0][0].len() == 4, "table shape: {tables:?}");
}
