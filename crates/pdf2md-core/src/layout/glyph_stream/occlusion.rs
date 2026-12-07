// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Text painted over by a later opaque paper-white fill.
//!
//! Some report producers export a chart twice into the page: a first copy,
//! then an opaque white rectangle over the whole chart box, then a second copy
//! at a slightly different scale and offset. Only the second copy is visible,
//! but both are in the content stream; because the scales differ the two copies
//! drift apart along a line, so line building interleaves them character by
//! character and the overstrike dedupe marks everything bold.
//!
//! The walker records every such white-out as an [`Occluder`] together with the
//! number of spans drawn before it; [`drop_occluded`] then removes each span a
//! *later* white-out fully covers. Only a single axis-aligned rectangle filled
//! with paper white, at full opacity, under a known rectangular clip counts —
//! anything less certain (translucency, soft masks, blend modes, non-rectangular
//! clips, unknown colour spaces, partial cover) keeps the text.

use super::*;

/// A colour component at or above this (additive spaces) — or at or below
/// `1 - WHITE_MIN_COMPONENT` (subtractive spaces) — is paper white.
const WHITE_MIN_COMPONENT: f64 = 0.97;
/// Glyph box above / below the baseline, as a fraction of the font size.
const GLYPH_ASCENT_EM: f64 = 0.8;
const GLYPH_DESCENT_EM: f64 = 0.2;
/// A white-out may miss a covered run's box by this much (anti-aliasing slack
/// of the exporter's rounding), in points.
const COVER_SLACK_PT: f64 = 0.5;
/// Tolerance for a matrix term to count as zero, and for a path vertex to sit
/// on its bounding-box corner, in points.
const AXIS_EPS: f64 = 1e-3;
const CORNER_EPS_PT: f64 = 0.05;
/// Vertices of a closed rectangle subpath (the closing point may repeat the first).
const RECT_CORNERS: usize = 4;
/// Saved paint states kept per content stream; deeper `q` nesting is ignored
/// so a malformed stream cannot grow the stack without bound.
const MAX_PAINT_STACK: usize = 64;

/// Axis-aligned device rectangle `(x0, y0, x1, y1)`.
pub(super) type Rect = (f64, f64, f64, f64);

/// An opaque white-out: hides every span with index `< before` inside `rect`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Occluder {
    pub rect: Rect,
    pub before: usize,
}

/// How `sc`/`scn` operands of the current fill colour space map to white.
#[derive(Clone, Copy, PartialEq)]
enum Space {
    /// Gray / RGB (and their ICC-based forms): white is all components at 1.
    Additive,
    /// CMYK, `/Separation`, `/DeviceN`: white is no ink, all components at 0.
    Subtractive,
    /// Indexed, Lab, patterns, `/Separation /None`, unresolvable names.
    Unknown,
}

/// The part of the graphics state that decides whether a fill hides text.
#[derive(Clone, Copy)]
pub(super) struct PaintState {
    space: Space,
    fill_white: bool,
    alpha_opaque: bool,
    no_soft_mask: bool,
    normal_blend: bool,
    /// Current clip as a rectangle; `None` once a non-rectangular clip is set.
    clip: Option<Rect>,
}

impl PaintState {
    /// Initial state of a page: black fill, opaque, clipped to nothing smaller
    /// than the page.
    pub(super) fn page() -> Self {
        PaintState {
            space: Space::Additive,
            fill_white: false,
            alpha_opaque: true,
            no_soft_mask: true,
            normal_blend: true,
            clip: Some((f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY)),
        }
    }

    fn hides(&self) -> bool {
        self.fill_white && self.alpha_opaque && self.no_soft_mask && self.normal_blend
    }
}

/// Paint-state and path tracker run alongside the glyph walk.
pub(super) struct PaintTracker {
    state: PaintState,
    stack: Vec<PaintState>,
    /// Device vertices of the current subpath and the closed subpaths so far.
    subpath: Vec<(f64, f64)>,
    rects: Vec<Rect>,
    /// The path holds something that is not a rectangle.
    irregular: bool,
    pending_clip: bool,
    pub(super) occluders: Vec<Occluder>,
}

fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 < r.2 && r.1 < r.3).then_some(r)
}

fn all_white(vals: &[f64], space: Space) -> bool {
    !vals.is_empty()
        && match space {
            Space::Additive => vals.iter().all(|v| *v >= WHITE_MIN_COMPONENT),
            Space::Subtractive => vals.iter().all(|v| *v <= 1.0 - WHITE_MIN_COMPONENT),
            Space::Unknown => false,
        }
}

/// The rectangle a closed subpath traces, if it traces one: exactly four
/// distinct vertices (a repeated closing point is dropped), every edge —
/// including the closing one — axis-aligned. A triangle with an explicit return
/// to its start, a zero-area diagonal or a self-crossing bowtie also put every
/// vertex on a bounding-box corner, but paint far less than the box.
fn subpath_rect(pts: &[(f64, f64)]) -> Option<Rect> {
    let near = |a: f64, b: f64| (a - b).abs() <= CORNER_EPS_PT;
    let same = |p: &(f64, f64), q: &(f64, f64)| near(p.0, q.0) && near(p.1, q.1);
    let mut pts = pts.to_vec();
    if pts.len() > 1 && same(&pts[0], &pts[pts.len() - 1]) {
        pts.pop();
    }
    if pts.len() != RECT_CORNERS {
        return None;
    }
    let distinct = (0..RECT_CORNERS).all(|i| (i + 1..RECT_CORNERS).all(|j| !same(&pts[i], &pts[j])));
    let axis_edges = (0..RECT_CORNERS).all(|i| {
        let (p, q) = (pts[i], pts[(i + 1) % RECT_CORNERS]);
        near(p.0, q.0) != near(p.1, q.1)
    });
    if !distinct || !axis_edges {
        return None;
    }
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

fn resource<'a>(doc: &'a Document, chain: &[&'a Dictionary], cat: &[u8], name: &[u8]) -> Option<&'a Object> {
    chain.iter().find_map(|res| {
        let cat = crate::text_extract::deref(doc, res.get(cat).ok()?)?.as_dict().ok()?;
        crate::text_extract::deref(doc, cat.get(name).ok()?)
    })
}

/// Classify a colour-space operand of `cs`.
fn space_of(doc: &Document, chain: &[&Dictionary], name: &[u8]) -> Space {
    let family = |n: &[u8]| match n {
        b"DeviceGray" | b"DeviceRGB" | b"CalGray" | b"CalRGB" | b"G" | b"RGB" => Space::Additive,
        b"DeviceCMYK" | b"CMYK" => Space::Subtractive,
        _ => Space::Unknown,
    };
    let direct = family(name);
    if direct != Space::Unknown {
        return direct;
    }
    let Some(obj) = resource(doc, chain, b"ColorSpace", name) else { return Space::Unknown };
    let Ok(arr) = obj.as_array() else {
        return obj.as_name().map(family).unwrap_or(Space::Unknown);
    };
    let head = arr.first().and_then(|o| o.as_name().ok()).unwrap_or(b"");
    match head {
        b"Separation" => match arr.get(1).and_then(|o| o.as_name().ok()) {
            Some(b"None") | None => Space::Unknown,
            Some(_) => Space::Subtractive,
        },
        b"DeviceN" => Space::Subtractive,
        b"ICCBased" => {
            let n = arr
                .get(1)
                .and_then(|o| crate::text_extract::deref(doc, o))
                .and_then(|o| o.as_stream().ok())
                .and_then(|s| s.dict.get(b"N").ok().and_then(num));
            match n {
                Some(n) if n == 1.0 || n == 3.0 => Space::Additive,
                Some(n) if n == 4.0 => Space::Subtractive,
                _ => Space::Unknown,
            }
        }
        other => family(other),
    }
}

impl PaintTracker {
    pub(super) fn new(state: PaintState) -> Self {
        PaintTracker {
            state,
            stack: Vec::new(),
            subpath: Vec::new(),
            rects: Vec::new(),
            irregular: false,
            pending_clip: false,
            occluders: Vec::new(),
        }
    }

    /// The state a Form XObject invoked now inherits.
    pub(super) fn state(&self) -> PaintState {
        self.state
    }

    fn close_subpath(&mut self) {
        if self.subpath.is_empty() {
            return;
        }
        match subpath_rect(&self.subpath) {
            Some(r) => self.rects.push(r),
            None => self.irregular = true,
        }
        self.subpath.clear();
    }

    fn end_path(&mut self, fills: bool, spans_drawn: usize) {
        self.close_subpath();
        let single = (!self.irregular && self.rects.len() == 1).then(|| self.rects[0]);
        if fills && self.state.hides() {
            if let (Some(r), Some(clip)) = (single, self.state.clip) {
                if let Some(rect) = intersect(r, clip) {
                    self.occluders.push(Occluder { rect, before: spans_drawn });
                }
            }
        }
        if std::mem::take(&mut self.pending_clip) {
            self.state.clip = match (single, self.state.clip) {
                (Some(r), Some(c)) => Some(intersect(r, c).unwrap_or((0.0, 0.0, 0.0, 0.0))),
                _ => None,
            };
        }
        self.rects.clear();
        self.irregular = false;
    }

    fn set_gs(&mut self, doc: &Document, chain: &[&Dictionary], name: &[u8]) {
        let Some(gs) = resource(doc, chain, b"ExtGState", name).and_then(|o| o.as_dict().ok()) else {
            return;
        };
        if let Some(ca) = gs.get(b"ca").ok().and_then(num) {
            self.state.alpha_opaque = ca >= 1.0;
        }
        if let Ok(sm) = gs.get(b"SMask") {
            self.state.no_soft_mask = matches!(sm.as_name(), Ok(b"None"));
        }
        if let Ok(bm) = gs.get(b"BM") {
            let first = bm.as_array().ok().and_then(|a| a.first()).unwrap_or(bm);
            self.state.normal_blend = matches!(first.as_name(), Ok(b"Normal") | Ok(b"Compatible"));
        }
    }

    /// Observe one operator before the glyph walker acts on it. `ctm` is the
    /// current transformation; `spans_drawn` the spans emitted so far.
    pub(super) fn observe(&mut self, doc: &Document, chain: &[&Dictionary], op: &Operation, ctm: &Mtx, spans_drawn: usize) {
        let nums: Vec<f64> = op.operands.iter().filter_map(num).collect();
        let pt = |i: usize| ctm.apply(nums[i], nums[i + 1]);
        match op.operator.as_str() {
            "q" if self.stack.len() < MAX_PAINT_STACK => self.stack.push(self.state),
            "Q" => self.state = self.stack.pop().unwrap_or(self.state),
            "g" => (self.state.space, self.state.fill_white) = (Space::Additive, all_white(&nums, Space::Additive)),
            "rg" => (self.state.space, self.state.fill_white) = (Space::Additive, all_white(&nums, Space::Additive)),
            "k" => (self.state.space, self.state.fill_white) = (Space::Subtractive, all_white(&nums, Space::Subtractive)),
            "cs" => {
                let name = op.operands.first().and_then(|o| o.as_name().ok()).unwrap_or(b"");
                self.state.space = space_of(doc, chain, name);
                // A new colour space starts at its initial colour: black for
                // Gray/RGB, full ink for CMYK / Separation — never white.
                self.state.fill_white = false;
            }
            "sc" | "scn" => self.state.fill_white = nums.len() == op.operands.len() && all_white(&nums, self.state.space),
            "gs" => {
                if let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) {
                    self.set_gs(doc, chain, name);
                }
            }
            "m" if nums.len() >= 2 => {
                self.close_subpath();
                self.subpath.push(pt(0));
            }
            "l" if nums.len() >= 2 => self.subpath.push(pt(0)),
            "c" | "v" | "y" => self.irregular = true,
            "h" => self.close_subpath(),
            "re" if nums.len() >= 4 => {
                self.close_subpath();
                let axis = (ctm.b.abs() < AXIS_EPS && ctm.c.abs() < AXIS_EPS) || (ctm.a.abs() < AXIS_EPS && ctm.d.abs() < AXIS_EPS);
                let (p0, p1) = (pt(0), ctm.apply(nums[0] + nums[2], nums[1] + nums[3]));
                let r = (p0.0.min(p1.0), p0.1.min(p1.1), p0.0.max(p1.0), p0.1.max(p1.1));
                if axis && r.2 > r.0 && r.3 > r.1 {
                    self.rects.push(r);
                } else {
                    self.irregular = true;
                }
            }
            "W" | "W*" => self.pending_clip = true,
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => self.end_path(true, spans_drawn),
            "S" | "s" | "n" => self.end_path(false, spans_drawn),
            _ => {}
        }
    }
}

/// Append a Form XObject's spans and white-outs to its caller's. `bbox` is the
/// form's device `/BBox` clip: spans whose origin falls outside it are dropped
/// (1 pt slack) and white-outs are clipped to it. White-out indices are
/// rebased onto the caller's span list.
pub(super) fn merge_form(
    spans: &mut Vec<Span>,
    occluders: &mut Vec<Occluder>,
    sub_spans: Vec<Span>,
    sub_occluders: Vec<Occluder>,
    bbox: Option<Rect>,
) {
    const SLACK: f64 = 1.0;
    let base = spans.len();
    // kept[i] = number of form spans kept among the first i.
    let mut kept = Vec::with_capacity(sub_spans.len() + 1);
    kept.push(0usize);
    for s in sub_spans {
        let inside = bbox.map_or(true, |(x0, y0, x1, y1)| {
            s.x >= x0 - SLACK && s.x <= x1 + SLACK && s.y >= y0 - SLACK && s.y <= y1 + SLACK
        });
        if inside {
            spans.push(s);
        }
        kept.push(spans.len() - base);
    }
    for o in sub_occluders {
        let rect = match bbox {
            Some(b) => intersect(o.rect, b),
            None => Some(o.rect),
        };
        if let Some(rect) = rect {
            let before = base + kept[o.before.min(kept.len() - 1)];
            occluders.push(Occluder { rect, before });
        }
    }
}

/// Remove every horizontal span fully covered by a white-out painted after it.
pub(super) fn drop_occluded(spans: &mut Vec<Span>, occluders: &[Occluder]) {
    if occluders.is_empty() {
        return;
    }
    let mut i = 0usize;
    spans.retain(|s| {
        let idx = i;
        i += 1;
        if s.is_vertical {
            return true;
        }
        let (x0, x1) = (s.x.min(s.x + s.advance), s.x.max(s.x + s.advance));
        let (y0, y1) = (s.y - GLYPH_DESCENT_EM * s.size, s.y + GLYPH_ASCENT_EM * s.size);
        !occluders.iter().any(|o| {
            o.before > idx
                && x0 >= o.rect.0 - COVER_SLACK_PT
                && x1 <= o.rect.2 + COVER_SLACK_PT
                && y0 >= o.rect.1 - COVER_SLACK_PT
                && y1 <= o.rect.3 + COVER_SLACK_PT
        })
    });
}
