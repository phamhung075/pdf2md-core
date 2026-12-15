// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Reading frame of a sideways page.
//!
//! A producer can set a landscape table on a portrait sheet without `/Rotate`
//! by drawing its text with a rotated text matrix. Such a page is dominantly
//! vertical: its text is turned upright so the ordinary horizontal pipeline
//! (lines, tables, captions) reads it. Everything placed in the sideways
//! content's frame turns with it, the drawn rules, cell boxes and painted ink
//! included, so table and chart recovery see rules where the text is. Text
//! set across that direction (a horizontal running footer along the sheet's
//! edge) is not part of the sideways content: turned with it, its pieces
//! would become a column of fragments threaded through the table rows. It is
//! read in its own frame instead and follows the page body.

use super::*;

/// The upright transform of a sideways page: a quarter turn followed by a
/// translation that puts the turned text at a `(0, 0)` origin.
#[derive(Clone, Copy, Debug)]
pub(super) struct UprightFrame {
    /// Text drawn bottom-to-top: `(x, y) -> (y, -x)`; otherwise top-to-bottom,
    /// `(x, y) -> (-y, x)`.
    upward: bool,
    dx: f64,
    dy: f64,
}

impl UprightFrame {
    fn turn(upward: bool, x: f64, y: f64) -> (f64, f64) {
        if upward {
            (y, -x)
        } else {
            (-y, x)
        }
    }

    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let (nx, ny) = Self::turn(self.upward, x, y);
        (nx - self.dx, ny - self.dy)
    }

    /// Bounds `(x0, y0, x1, y1)` of an axis-aligned box after the transform.
    fn apply_box(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64, f64, f64) {
        let (ax, ay) = self.apply(x0, y0);
        let (bx, by) = self.apply(x1, y1);
        (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by))
    }
}

/// Drawn geometry of a page, in the frame of its spans.
pub(super) struct PageRules<'a> {
    pub underline_segs: &'a mut Vec<(f64, f64, f64)>,
    pub vertical_segs: &'a mut Vec<(f64, f64, f64)>,
    pub cell_rects: &'a mut Vec<(f64, f64, f64, f64)>,
    pub framed: &'a mut Vec<(f64, f64, f64, f64)>,
    pub ink: &'a mut Vec<InkBox>,
}

/// A sideways page turned upright.
pub(super) struct Upright {
    /// Display height of the turned content.
    pub page_height: f64,
    /// Text set across the sideways content, in the page's own frame.
    pub cross_spans: Vec<Span>,
}

/// Rotate every span of a dominantly vertical page upright so the ordinary
/// horizontal pipeline can read it. `upward` selects the reading direction.
/// The rotated spans are translated to a `(0,0)` origin and `Span::is_vertical`
/// is cleared. Spans that were horizontal before the turn leave `spans` and
/// are returned in their own frame; the page's rules turn with the text (a
/// horizontal rule becomes a vertical one and the other way round).
pub(super) fn turn_page_upright(spans: &mut Vec<Span>, upward: bool, rules: PageRules<'_>) -> Upright {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for s in spans.iter() {
        let (nx, ny) = UprightFrame::turn(upward, s.x, s.y);
        min_x = min_x.min(nx);
        min_y = min_y.min(ny);
        max_y = max_y.max(ny);
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return Upright { page_height: 0.0, cross_spans: Vec::new() };
    }
    let frame = UprightFrame { upward, dx: min_x, dy: min_y };
    let (cross_spans, mut turned): (Vec<Span>, Vec<Span>) =
        std::mem::take(spans).into_iter().partition(|s| !s.is_vertical);
    for s in turned.iter_mut() {
        (s.x, s.y) = frame.apply(s.x, s.y);
        s.is_vertical = false;
    }
    *spans = turned;
    turn_rules(&frame, rules);
    Upright { page_height: (max_y - min_y).max(1.0), cross_spans }
}

/// Turn the page's drawn geometry by `frame`.
fn turn_rules(frame: &UprightFrame, rules: PageRules<'_>) {
    let horizontal: Vec<(f64, f64, f64)> = rules
        .vertical_segs
        .iter()
        .map(|&(x, y0, y1)| {
            let (a0, y, a1, _) = frame.apply_box(x, y0, x, y1);
            (y, a0, a1)
        })
        .collect();
    let vertical: Vec<(f64, f64, f64)> = rules
        .underline_segs
        .iter()
        .map(|&(y, x0, x1)| {
            let (x, b0, _, b1) = frame.apply_box(x0, y, x1, y);
            (x, b0, b1)
        })
        .collect();
    *rules.underline_segs = horizontal;
    *rules.vertical_segs = vertical;
    for r in rules.cell_rects.iter_mut().chain(rules.framed.iter_mut()) {
        *r = frame.apply_box(r.0, r.1, r.2, r.3);
    }
    for b in rules.ink.iter_mut() {
        let (x0, y0, x1, y1) = frame.apply_box(b.x0, b.y0, b.x1, b.y1);
        *b = InkBox { x0, y0, x1, y1 };
    }
}

/// Gap left between the lowest block of a sideways page's body and the
/// blocks of its cross-direction text placed after it.
const CROSS_BLOCK_GAP: f64 = 1.0;

/// The cross-direction text of a sideways page, read in its own frame.
#[derive(Default)]
pub(super) struct CrossText {
    /// Plain reading text (no table or layout analysis: a footer or a page
    /// number, not content).
    pub text: String,
    /// Its blocks, in the sheet's frame, when layout analysis is on.
    pub blocks: Vec<crate::layout::reading_order::DocBlock>,
}

/// Read the cross-direction spans of a sideways page in their own frame.
pub(super) fn read_cross_text(cross_spans: &[Span], page_height: f64, page_width: f64, detect_layout: bool) -> CrossText {
    if cross_spans.is_empty() {
        return CrossText::default();
    }
    let mut lines = build_lines(cross_spans);
    let ctx = RegionCtx {
        detect_tables: false,
        detect_layout: false,
        detect_math: false,
        vertical_segs: &[],
        underline_segs: &[],
        cell_rects: &[],
        page_height,
        page_width,
        charts: &[],
        tables: &[],
    };
    let text = render_page_regions(&ctx, &mut lines).0;
    let blocks = if detect_layout {
        build_doc_blocks(&lines, page_height, Some(page_width))
    } else {
        Vec::new()
    };
    CrossText { text, blocks }
}

/// Add the cross-direction blocks of a sideways page to its `blocks` where
/// its text goes: after the body, below its lowest block, keeping their own
/// layout. The document's running-furniture pass then sees a footer set
/// across a sideways page in the same band as on a portrait page.
pub(super) fn append_cross_blocks(
    blocks: &mut Vec<crate::layout::reading_order::DocBlock>,
    mut cross: Vec<crate::layout::reading_order::DocBlock>,
) {
    let Some(cross_top) = cross.iter().map(|b| b.y0.max(b.y1)).reduce(f64::max) else {
        return;
    };
    let body_bottom = blocks.iter().map(|b| b.y0.min(b.y1)).reduce(f64::min).unwrap_or(0.0);
    let shift = body_bottom - CROSS_BLOCK_GAP - cross_top;
    for b in cross.iter_mut() {
        b.y0 += shift;
        b.y1 += shift;
    }
    blocks.extend(cross);
}

/// Append the cross-direction text of a sideways page after its body.
pub(super) fn append_cross_text(text: &mut String, cross_text: &str) {
    let cross_text = cross_text.trim();
    if cross_text.is_empty() {
        return;
    }
    let body = text.trim_end_matches('\n').len();
    text.truncate(body);
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    text.push_str(cross_text);
    text.push('\n');
}
