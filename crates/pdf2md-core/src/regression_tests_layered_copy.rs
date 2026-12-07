//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Layered (double-drawn) chart text. Some report producers export a chart
//! twice into the page: a first copy, then an opaque paper-white rectangle over
//! the whole chart box, then a second copy at a slightly different scale and a
//! sub-point offset. Only the second copy is visible; the first is painted over.
//! Every text run therefore exists twice in the content stream, and because the
//! scales differ the two copies drift apart along a line. The engine must keep
//! exactly the visible copy: no interleaved characters, no doubled words and no
//! phantom bold. True overstrike (faux bold: the same run drawn twice without
//! anything painted between) must still collapse to one copy, and legitimate
//! repetition (doubled letters, equal values in adjacent cells, the same text on
//! different lines, text a white box does not fully cover) must survive.
//! All content is synthetic placeholder text.

use super::*;
use super::regression_tests_common::*;

/// Letter page size.
const PAGE_W: i64 = 612;
const PAGE_H: i64 = 792;
/// Bottom-left anchor of the chart box; copies scale about it.
const ORIGIN_X: f64 = 72.0;
const ORIGIN_Y: f64 = 560.0;
/// Chart box extent in em of the base font size (generous enough to hold
/// every run of the scaled copy).
const BOX_W_EM: f64 = 52.0;
const BOX_H_EM: f64 = 17.0;
/// Margin of the white-out box around the chart anchor, in em.
const BOX_PAD_EM: f64 = 1.5;
/// Width of a white-out that covers only the start of every run, in em.
const PARTIAL_COVER_EM: f64 = BOX_PAD_EM + 0.5;

const TITLE: &str = "Synthetic power sector generating capacity";
const SUBTITLE: &str = "gigawatts at end of period";
const SOURCE: &str = "Data source: Synthetic Energy Agency, Short-Term Outlook, November";
const LEGEND: [&str; 4] = ["Hydrogen", "Biomass", "Geothermal", "Batteries"];
/// The same value in three adjacent bar labels (a real chart pattern).
const VALUE: &str = "18%";
const VALUE_COLS_EM: [f64; 3] = [8.0, 11.0, 14.0];

/// Base font sizes exercised (small chart labels to body text).
const SIZES: [f64; 3] = [6.0, 9.0, 11.0];
/// Second-copy offsets `(dx, dy)` in points: exact overlap up to one point.
const OFFSETS: [(f64, f64); 4] = [(0.0, 0.0), (0.2, -0.3), (0.5, -0.5), (1.0, 0.8)];
/// Second-copy scales: same size, and the ~4.5 % enlargement seen in the wild.
const SCALES: [f64; 2] = [1.0, 1.045];
/// Where each copy cuts the title into two `TJ` strings (copies of one chart
/// are rarely fragmented the same way).
const SPLIT_A: usize = 19;
const SPLIT_B: usize = 27;

/// How the opaque white-out between the two copies sets its fill colour.
#[derive(Clone, Copy, Debug)]
enum WhiteFill {
    Gray,
    Rgb,
    Cmyk,
    /// Tint 0 of a `/Separation` colour space: no ink, i.e. paper white.
    Separation,
}

const WHITE_FILLS: [WhiteFill; 4] = [WhiteFill::Gray, WhiteFill::Rgb, WhiteFill::Cmyk, WhiteFill::Separation];

impl WhiteFill {
    fn op(self) -> &'static str {
        match self {
            WhiteFill::Gray => "1 g",
            WhiteFill::Rgb => "1 1 1 rg",
            WhiteFill::Cmyk => "0 0 0 0 k",
            WhiteFill::Separation => "/CsSep cs 0 scn",
        }
    }
}

/// One drawn copy of the chart text.
#[derive(Clone, Copy)]
struct Copy {
    size: f64,
    scale: f64,
    dx: f64,
    dy: f64,
    split: usize,
}

impl Copy {
    fn base(size: f64) -> Self {
        Copy { size, scale: 1.0, dx: 0.0, dy: 0.0, split: SPLIT_A }
    }

    /// One positioned run at chart coordinates `(x_em, y_em)` (em of the base
    /// size from the anchor), drawn as a `TJ` array of `pieces`.
    fn run(&self, x_em: f64, y_em: f64, pieces: &[&str]) -> String {
        let px = ORIGIN_X + x_em * self.size * self.scale + self.dx;
        let py = ORIGIN_Y + y_em * self.size * self.scale + self.dy;
        let s = self.size * self.scale;
        let arr: Vec<String> = pieces.iter().map(|p| format!("({})", pdf_string(p))).collect();
        format!("BT /F1 1 Tf {s:.4} 0 0 {s:.4} {px:.3} {py:.3} Tm [{}] TJ ET\n", arr.join(" 0 "))
    }

    /// Every run of the chart, in drawing order.
    fn runs(&self) -> Vec<String> {
        let (t0, t1) = TITLE.split_at(self.split);
        let mut out = vec![self.run(0.0, 14.0, &[t0, t1]), self.run(0.0, 12.5, &[SUBTITLE])];
        for (i, w) in LEGEND.iter().enumerate() {
            out.push(self.run(30.0, 10.0 - 1.2 * i as f64, &[w]));
        }
        for x in VALUE_COLS_EM {
            out.push(self.run(x, 4.0, &[VALUE]));
        }
        out.push(self.run(0.0, 0.0, &[SOURCE]));
        out
    }
}

/// Opaque white rectangle over the chart box of base size `size`, clipped to
/// the same box first (the exporter's shape).
fn white_out(size: f64, fill: WhiteFill) -> String {
    let (x, y) = (ORIGIN_X - BOX_PAD_EM * size, ORIGIN_Y - BOX_PAD_EM * size);
    let (w, h) = (BOX_W_EM * size, BOX_H_EM * size);
    format!(
        "q {x:.3} {y:.3} m {x1:.3} {y:.3} l {x1:.3} {y1:.3} l {x:.3} {y1:.3} l h W* n {} {x:.3} {y:.3} {w:.3} {h:.3} re f Q\n",
        fill.op(),
        x1 = x + w,
        y1 = y + h,
    )
}

/// One page with Helvetica `/F1`, a black `/Separation` colour space `/CsSep`
/// and a half-transparent graphics state `/GsHalf`.
fn layered_pdf(content: &str) -> Vec<u8> {
    use lopdf::Object::{Array, Dictionary as D, Integer, Name, Real, Reference};
    let mut doc = lopdf::Document::new();
    let font_id = helvetica_font(&mut doc);
    let mut tint = lopdf::Dictionary::new();
    tint.set(b"FunctionType", Integer(2));
    tint.set(b"Domain", Array(vec![Integer(0), Integer(1)]));
    tint.set(b"C0", Array(vec![Integer(0), Integer(0), Integer(0), Integer(0)]));
    tint.set(b"C1", Array(vec![Integer(0), Integer(0), Integer(0), Integer(1)]));
    tint.set(b"N", Integer(1));
    let tint_id = doc.add_object(D(tint));
    let sep = Array(vec![
        Name(b"Separation".to_vec()),
        Name(b"Black".to_vec()),
        Name(b"DeviceCMYK".to_vec()),
        Reference(tint_id),
    ]);
    let mut half = lopdf::Dictionary::new();
    half.set(b"Type", Name(b"ExtGState".to_vec()));
    half.set(b"ca", Real(0.5));
    let mut fonts = lopdf::Dictionary::new();
    fonts.set(b"F1", Reference(font_id));
    let mut spaces = lopdf::Dictionary::new();
    spaces.set(b"CsSep", sep);
    let mut states = lopdf::Dictionary::new();
    states.set(b"GsHalf", D(half));
    let mut res = lopdf::Dictionary::new();
    res.set(b"Font", D(fonts));
    res.set(b"ColorSpace", D(spaces));
    res.set(b"ExtGState", D(states));
    let cid = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        content.as_bytes().to_vec(),
    )));
    let mut pages = lopdf::Dictionary::new();
    pages.set(b"Type", Name(b"Pages".to_vec()));
    pages.set(b"Count", Integer(1));
    let pages_id = doc.add_object(D(pages));
    let mut page = lopdf::Dictionary::new();
    page.set(b"Type", Name(b"Page".to_vec()));
    page.set(b"Parent", Reference(pages_id));
    page.set(b"MediaBox", Array(vec![Integer(0), Integer(0), Integer(PAGE_W), Integer(PAGE_H)]));
    page.set(b"Contents", Reference(cid));
    page.set(b"Resources", D(res));
    let pid = doc.add_object(D(page));
    doc.get_object_mut(pages_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(b"Kids", Array(vec![Reference(pid)]));
    finish_catalog(&mut doc, pages_id)
}

fn convert(content: &str) -> String {
    convert_pdf_bytes_to_markdown(&layered_pdf(content), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// The chart text must come out exactly once, unspliced.
fn assert_single_copy(md: &str, ctx: &str) {
    let plain = strip_emphasis(md);
    for phrase in [TITLE, SUBTITLE, SOURCE] {
        assert_eq!(count_occurrences(&plain, phrase), 1, "{ctx}: `{phrase}` must appear once:\n{md}");
    }
    for w in LEGEND {
        assert_eq!(count_occurrences(&plain, w), 1, "{ctx}: legend `{w}` must appear once:\n{md}");
    }
    assert_eq!(
        count_occurrences(&plain, VALUE),
        VALUE_COLS_EM.len(),
        "{ctx}: one `{VALUE}` per bar label:\n{md}"
    );
}

#[test]
fn single_copy_chart_is_the_control() {
    for size in SIZES {
        let md = convert(&Copy::base(size).runs().concat());
        assert_single_copy(&md, &format!("control size={size}"));
    }
}

#[test]
fn chart_painted_over_by_white_then_redrawn_keeps_only_the_visible_copy() {
    for size in SIZES {
        for (dx, dy) in OFFSETS {
            for scale in SCALES {
                for fill in WHITE_FILLS {
                    let a = Copy::base(size);
                    let b = Copy { scale, dx, dy, split: SPLIT_B, ..a };
                    let content =
                        format!("{}{}{}", a.runs().concat(), white_out(size, fill), b.runs().concat());
                    let md = convert(&content);
                    let ctx = format!("size={size} offset=({dx},{dy}) scale={scale} fill={fill:?}");
                    assert_single_copy(&md, &ctx);
                    assert!(!md.contains("**"), "{ctx}: a hidden copy is not bold:\n{md}");
                }
            }
        }
    }
}

#[test]
fn overstrike_drawn_per_run_or_per_block_collapses_to_one_copy() {
    for size in SIZES {
        for (dx, dy) in OFFSETS {
            let a = Copy::base(size);
            let b = Copy { dx, dy, ..a };
            let per_run: String =
                a.runs().into_iter().zip(b.runs()).map(|(x, y)| format!("{x}{y}")).collect();
            let per_block = format!("{}{}", a.runs().concat(), b.runs().concat());
            for (order, content) in [("per-run", per_run), ("per-block", per_block)] {
                let md = convert(&content);
                assert_single_copy(&md, &format!("{order} overstrike size={size} offset=({dx},{dy})"));
            }
        }
    }
}

#[test]
fn legitimate_repetition_is_kept() {
    let size = 10.0;
    let c = Copy::base(size);
    let mut content = c.run(0.0, 20.0, &["Mississippi balloon committee"]);
    content.push_str(&c.run(0.0, 18.0, &["Total"]));
    content.push_str(&c.run(0.0, 16.0, &["Total"]));
    let md = convert(&content);
    let plain = strip_emphasis(&md);
    assert!(plain.contains("Mississippi balloon committee"), "{md}");
    assert_eq!(count_occurrences(&plain, "Total"), 2, "same text on two lines:\n{md}");
}

#[test]
fn white_box_drawn_before_text_does_not_hide_it() {
    for fill in WHITE_FILLS {
        let size = 9.0;
        let content = format!("{}{}", white_out(size, fill), Copy::base(size).runs().concat());
        assert_single_copy(&convert(&content), &format!("box below text fill={fill:?}"));
    }
}

#[test]
fn text_not_fully_covered_or_not_opaquely_covered_is_kept() {
    let size = 9.0;
    // Visible text below the box keeps the page non-empty whatever the box
    // hides, so the glyph engine's output is what is measured (a page whose
    // every span is hidden falls back to the legacy string walker).
    let text = format!("{}{}", Copy::base(size).runs().concat(), visible_lines_below_box(size));
    let (x, y) = (ORIGIN_X - BOX_PAD_EM * size, ORIGIN_Y - BOX_PAD_EM * size);
    let (w, h) = (BOX_W_EM * size, BOX_H_EM * size);
    // Control: the full opaque box does hide the chart, so the cases below
    // that keep it are kept for their own reason.
    let hidden = convert(&format!("{text}1 g {x} {y} {w} {h} re f\n"));
    assert_visible_lines_only(&hidden, "cover=full box");
    let covers = [
        // Only the left edge of the chart box: every run sticks out of it.
        ("partial", format!("1 g {x} {y} {:.3} {h} re f\n", PARTIAL_COVER_EM * size)),
        // Half-transparent white: the text shows through.
        ("translucent", format!("q /GsHalf gs 1 g {x} {y} {w} {h} re f Q\n")),
        // A white outline, not a fill.
        ("stroke", format!("q 1 G {x} {y} {w} {h} re S Q\n")),
        // Clipped to a corner far from the chart.
        ("clipped", format!("q 0 0 20 20 re W n 1 g {x} {y} {w} {h} re f Q\n")),
        // Closed 4-point paths whose vertices all sit on the box corners but
        // that are not the box: a right triangle with an explicit return to its
        // start, a zero-area diagonal and a self-crossing bowtie.
        ("triangle", format!("1 g {x} {y} m {x1} {y} l {x1} {y1} l {x} {y} l h f\n", x1 = x + w, y1 = y + h)),
        ("degenerate", format!("1 g {x} {y} m {x1} {y1} l {x} {y} l {x1} {y1} l h f\n", x1 = x + w, y1 = y + h)),
        ("bowtie", format!("1 g {x} {y} m {x1} {y1} l {x1} {y} l {x} {y1} l h f\n", x1 = x + w, y1 = y + h)),
    ];
    for (name, cover) in covers {
        let md = convert(&format!("{text}{cover}"));
        assert_single_copy(&md, &format!("cover={name}"));
    }
}

/// Lines drawn below the chart box, never covered by any white-out.
const VISIBLE_LINES: [&str; 2] = ["Visible footer line one stays", "Second visible footer line"];
/// Baseline of the first visible line below the chart anchor, and line pitch, in em.
const VISIBLE_DROP_EM: f64 = 4.0;
const VISIBLE_PITCH_EM: f64 = 2.0;

fn visible_lines_below_box(size: f64) -> String {
    let c = Copy::base(size);
    VISIBLE_LINES
        .iter()
        .enumerate()
        .map(|(i, l)| c.run(0.0, -VISIBLE_DROP_EM - VISIBLE_PITCH_EM * i as f64, &[l]))
        .collect()
}

/// The chart is gone and only the visible lines remain.
fn assert_visible_lines_only(md: &str, ctx: &str) {
    let plain = strip_emphasis(md);
    for l in VISIBLE_LINES {
        assert_eq!(count_occurrences(&plain, l), 1, "{ctx}: `{l}` stays:\n{md}");
    }
    for phrase in [TITLE, SUBTITLE, SOURCE] {
        assert_eq!(count_occurrences(&plain, phrase), 0, "{ctx}: `{phrase}` is hidden:\n{md}");
    }
}

#[test]
fn white_out_drawn_as_a_closed_line_path_still_hides_the_copy_below() {
    let size = 9.0;
    let (x, y) = (ORIGIN_X - BOX_PAD_EM * size, ORIGIN_Y - BOX_PAD_EM * size);
    let (x1, y1) = (x + BOX_W_EM * size, y + BOX_H_EM * size);
    let a = Copy::base(size);
    let b = Copy { scale: SCALES[1], dx: 0.5, dy: -0.5, split: SPLIT_B, ..a };
    // Both winding directions, with and without the explicit return to start.
    let paths = [
        format!("{x} {y} m {x1} {y} l {x1} {y1} l {x} {y1} l h"),
        format!("{x} {y} m {x} {y1} l {x1} {y1} l {x1} {y} l {x} {y} l h"),
    ];
    for path in paths {
        let content = format!("{}1 g {path} f\n{}", a.runs().concat(), b.runs().concat());
        let md = convert(&content);
        assert_single_copy(&md, &format!("path white-out `{path}`"));
    }
}
