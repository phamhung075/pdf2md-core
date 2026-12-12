// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A CTM-fragmented page (see `cm_fragment_fixture`) whose chart leaves a
//! stray value label under a bar: the label is drawn first, then an opaque
//! coloured bar is painted over it. The geometry engine drops that covered
//! label as invisible, but the string walker still decodes it, so the
//! walker-vs-geometry digit guard counted the hidden digits as lost and threw
//! the whole page back to the string walker: no headings, no tables, the
//! chart text glued into digit runs. Digits the geometry engine hid on
//! purpose are not a loss. All text and numbers are synthetic.

use crate::cm_fragment_fixture::{cm_fragment_pdf, fragmented_line, page_content};
use crate::text_extract::loses_visible_digit_glyphs;
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

/// The stray value label, in scaled (pre-CTM `0.1`) units: 10 pt text at
/// (500 pt, 300 pt), far below the fixture's prose and table.
const HIDDEN_LABEL: &str = "4242";
const LABEL_X: f64 = 5000.0;
const LABEL_Y: f64 = 3000.0;
/// The bar painted over it (scaled units): 490..530 pt by 290..320 pt.
const BAR: (f64, f64, f64, f64) = (4900.0, 2900.0, 400.0, 300.0);
/// An opaque blue bar fill.
const BAR_FILL: &str = "0 0.33 0.55 rg";
/// A visible value label well clear of the bar.
const VISIBLE_LABEL: &str = "8675";
const VISIBLE_X: f64 = 3000.0;

fn bar() -> String {
    let (x, y, w, h) = BAR;
    format!("q {BAR_FILL} {x} {y} {w} {h} re f Q\n")
}

fn label(x: f64, text: &str) -> String {
    fragmented_line(x, LABEL_Y, &[(text, 0.0)])
}

fn markdown(extra: &str) -> String {
    let content = format!("{}{extra}", page_content());
    convert_pdf_bytes_to_markdown(&cm_fragment_pdf(&content), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// The geometry output (a GFM table row) and not the string walker's.
fn kept_geometry(md: &str) -> bool {
    md.lines().any(|l| l.starts_with('|') && l.contains("Commercial check") && l.contains("2,977,825"))
}

/// A label drawn and then covered by a bar must neither come back through the
/// walker fallback nor cost the page its geometry output.
#[test]
fn covered_chart_label_keeps_the_geometry_output() {
    let md = markdown(&format!("{}{}{}", label(LABEL_X, HIDDEN_LABEL), bar(), label(VISIBLE_X, VISIBLE_LABEL)));
    assert!(kept_geometry(&md), "page fell back to the string walker:\n{md}");
    assert!(!md.contains(HIDDEN_LABEL), "covered label came back:\n{md}");
    assert!(md.contains(VISIBLE_LABEL), "visible label lost:\n{md}");
}

/// A bar painted *before* the label leaves it visible: it is kept.
#[test]
fn label_drawn_over_a_bar_stays_visible() {
    let md = markdown(&format!("{}{}", bar(), label(LABEL_X, HIDDEN_LABEL)));
    assert!(kept_geometry(&md), "page fell back to the string walker:\n{md}");
    assert!(md.contains(HIDDEN_LABEL), "visible label lost:\n{md}");
}

/// Hidden digits excuse only their own copies: a digit missing beyond them is
/// still a loss.
#[test]
fn hidden_digits_excuse_only_their_own_copies() {
    assert!(!loses_visible_digit_glyphs("8 11 33", "8 33", "11"));
    assert!(!loses_visible_digit_glyphs("2022 2016 8331", "8 33 2016 2022", "1"));
    assert!(loses_visible_digit_glyphs("8 11 33", "8 33", "7"));
    assert!(loses_visible_digit_glyphs("8 11 11 33", "8 33", "11"));
    assert!(loses_visible_digit_glyphs("page 50", "page 5", ""));
}
