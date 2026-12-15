// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The part of a page a viewer shows: its visible box.
//!
//! A content stream may draw far more than its page shows. A report exported
//! as spreads draws the whole two-page spread on every page and lets the page
//! box show one half; a cover draws its spine and back cover beside the front;
//! a print-ready page sets slugs and marks outside the trim. A viewer clips all
//! of that to the `/CropBox` (which defaults to the `/MediaBox`, and is itself
//! clipped to it, PDF 32000-1 §14.11.2), so it is not on the page and must not
//! be read into it.
//!
//! [`visible_box`] maps that box into the device space a walk produces (the
//! page's initial CTM applies `/Rotate` and the box origin). A run is on the
//! page when one of its glyph centres falls inside the box, give or take
//! [`EDGE_TOLERANCE_PT`], so text cut by the edge stays, as do the cells of a
//! ruled table whose rows run past the edge; a rule, cell, ink or fill box is
//! on the page when any part of it lies within the bleed.

use super::*;

/// How far, in points, a glyph centre or a drawn box may lie outside the
/// visible box and still count as on the page: a glyph or rule cut by the
/// trim edge is partly visible.
pub(crate) const EDGE_TOLERANCE_PT: f64 = 1.0;
/// Height of a glyph's centre above its baseline, as a fraction of the font
/// size (half the cap height of a Latin face).
const GLYPH_CENTRE_RISE_EM: f64 = 0.35;
/// How far past the edge, in points, a rule, cell, ink or fill box may end and
/// still belong to the page: a frame or band drawn into the bleed (0.125 in).
const GEOMETRY_BLEED_PT: f64 = 9.0;
/// How far, in ems of the run, a horizontal rule may lie from an off-page run's
/// baseline and still rule its row: the rule above a row sits most of a row
/// height over its baseline, and a row is up to about two ems tall.
const CROSSING_RULE_REACH_EM: f64 = 1.5;
/// How far a crossing rule or cell may run past the edge, as a share of its
/// length on the page: a table set past the edge stays mostly on its page,
/// while a table ruled across the gutter of a spread runs about as far into
/// the facing page, whose cells are that page's.
const MAX_OVERRUN_SHARE: f64 = 0.5;

/// Axis-aligned device rectangle `(x0, y0, x1, y1)`.
pub(crate) type BoxRect = (f64, f64, f64, f64);

/// A page box entry (`/MediaBox`, `/CropBox`) as a normalised rectangle in
/// user space, inherited from the `/Pages` ancestors.
fn user_box(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<BoxRect> {
    let arr = inherited_page_object(doc, page_id, key)?.as_array().ok()?;
    let g = |i: usize| arr.get(i).and_then(|o| deref(doc, o)).and_then(num);
    let (a, b, c, d) = (g(0)?, g(1)?, g(2)?, g(3)?);
    if ![a, b, c, d].iter().all(|v| v.is_finite()) {
        return None;
    }
    let r = (a.min(c), b.min(d), a.max(c), b.max(d));
    (r.2 > r.0 && r.3 > r.1).then_some(r)
}

/// The page's visible box in the device space of `init_ctm`: the `/CropBox`
/// clipped to the `/MediaBox` (either alone when the other is missing or they
/// do not meet). `None` when the page states no usable box, so nothing is
/// clipped.
pub(crate) fn visible_box(doc: &Document, page_id: ObjectId, init_ctm: &Mtx) -> Option<BoxRect> {
    let media = user_box(doc, page_id, b"MediaBox");
    let crop = user_box(doc, page_id, b"CropBox");
    let (x0, y0, x1, y1) = match (crop, media) {
        (Some(c), Some(m)) => {
            let r = (c.0.max(m.0), c.1.max(m.1), c.2.min(m.2), c.3.min(m.3));
            if r.2 > r.0 && r.3 > r.1 { r } else { c }
        }
        (Some(r), None) | (None, Some(r)) => r,
        (None, None) => return None,
    };
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| init_ctm.apply(x, y));
    let fold = |f: fn(f64, f64) -> f64, start: f64, pick: fn(&(f64, f64)) -> f64| {
        corners.iter().map(pick).fold(start, f)
    };
    Some((
        fold(f64::min, f64::INFINITY, |p| p.0),
        fold(f64::min, f64::INFINITY, |p| p.1),
        fold(f64::max, f64::NEG_INFINITY, |p| p.0),
        fold(f64::max, f64::NEG_INFINITY, |p| p.1),
    ))
}

/// True when the ranges `[lo, hi]` and `[b0 - tol, b1 + tol]` meet.
fn meets(lo: f64, hi: f64, b0: f64, b1: f64) -> bool {
    hi >= b0 - EDGE_TOLERANCE_PT && lo <= b1 + EDGE_TOLERANCE_PT
}

/// True when one of the run's glyph centres lies on the page. A horizontal
/// run's centres span its advance less half a glyph at each end, at a fixed
/// rise above the baseline. A vertical run may read up or down from its
/// origin, with its glyphs on either side of the baseline, so both ways count.
pub(crate) fn span_on_page(s: &Span, b: BoxRect) -> bool {
    let glyphs = s.text.chars().count().max(1) as f64;
    let len = s.advance.abs();
    let inset = (len / glyphs / 2.0).min(len / 2.0);
    let rise = GLYPH_CENTRE_RISE_EM * s.size.abs();
    let (x0, x1, y0, y1) = if s.is_vertical {
        (s.x - rise, s.x + rise, s.y - len + inset, s.y + len - inset)
    } else {
        (s.x + inset, s.x + len - inset, s.y + rise, s.y + rise)
    };
    meets(x0, x1, b.0, b.2) && meets(y0, y1, b.1, b.3)
}

/// True when the box `r`, grown by `reach` on every side, meets the page.
fn rect_on_page(r: BoxRect, b: BoxRect, reach: f64) -> bool {
    let grown = (b.0 - reach, b.1 - reach, b.2 + reach, b.3 + reach);
    meets(r.0.min(r.2), r.0.max(r.2), grown.0, grown.2) && meets(r.1.min(r.3), r.1.max(r.3), grown.1, grown.3)
}

/// True when a ruled row crosses the left or right edge of the page and holds
/// the off-page run `s`: a horizontal rule across the edge within
/// [`CROSSING_RULE_REACH_EM`] of its baseline and spanning it, or a drawn cell
/// across the edge around it, either running past the edge at most
/// [`MAX_OVERRUN_SHARE`] of its length on the page. A table set past the edge
/// keeps the cells its rows carry there; another page's text has no rule
/// reaching it from this one, unless a table is ruled across the gutter.
fn in_ruled_row_across_edge(s: &Span, walk: &GlyphWalk, b: BoxRect) -> bool {
    let crosses = |x0: f64, x1: f64| {
        let on = x1.min(b.2) - x0.max(b.0);
        ((x0 < b.0 && x1 > b.0) || (x0 < b.2 && x1 > b.2)) && x1 - x0 - on <= MAX_OVERRUN_SHARE * on
    };
    let (sx0, sx1) = (s.x.min(s.x + s.advance), s.x.max(s.x + s.advance));
    let reach = CROSSING_RULE_REACH_EM * s.size.abs();
    let by_rule = walk.underline_segs.iter().any(|&(y, x0, x1)| {
        crosses(x0, x1) && x0 <= sx0 && x1 >= sx1 && (y - s.y).abs() <= reach
    });
    let by_cell = walk.cell_rects.iter().any(|&(x0, y0, x1, y1)| {
        crosses(x0.min(x1), x0.max(x1)) && x0.min(x1) <= sx0 && x0.max(x1) >= sx1 && s.y > y0.min(y1) && s.y < y0.max(y1)
    });
    !s.is_vertical && (by_rule || by_cell)
}

/// Drop from `walk` everything that lies wholly outside the visible box `b`,
/// and return how many text runs were off the page. A run in a ruled row that
/// crosses the edge stays (see [`in_ruled_row_across_edge`]); rules, cells,
/// ink and fills stay within [`GEOMETRY_BLEED_PT`] of the page. Covers stay:
/// one off the page hides nothing on it, and their span indices must not shift.
pub(super) fn clip_walk_to_box(walk: &mut GlyphWalk, b: BoxRect) -> usize {
    let before = walk.spans.len();
    let keep: Vec<bool> =
        walk.spans.iter().map(|s| span_on_page(s, b) || in_ruled_row_across_edge(s, walk, b)).collect();
    let mut kept_before = Vec::with_capacity(before + 1);
    kept_before.push(0usize);
    let mut kept = Vec::with_capacity(before);
    for (s, keep) in walk.spans.drain(..).zip(keep) {
        if keep {
            kept.push(s);
        }
        kept_before.push(kept.len());
    }
    walk.spans = kept;
    for o in &mut walk.occluders {
        o.before = kept_before[o.before.min(before)];
    }
    let bleed = GEOMETRY_BLEED_PT;
    walk.underline_segs.retain(|&(y, x0, x1)| rect_on_page((x0, y, x1, y), b, bleed));
    walk.vertical_segs.retain(|&(x, y0, y1)| rect_on_page((x, y0, x, y1), b, bleed));
    walk.cell_rects.retain(|&r| rect_on_page(r, b, bleed));
    walk.framed.retain(|&r| rect_on_page(r, b, bleed));
    walk.ink.retain(|i| rect_on_page((i.x0, i.y0, i.x1, i.y1), b, bleed));
    walk.fills.retain(|f| rect_on_page((f.x0, f.y0, f.x1, f.y1), b, bleed));
    before - walk.spans.len()
}

#[cfg(test)]
#[path = "page_box_tests.rs"]
mod page_box_tests;
