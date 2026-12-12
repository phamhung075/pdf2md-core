// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Filled axis-aligned rectangles and their fill colours.
//!
//! A labelled bar chart states its series by colour: each bar segment is
//! filled with the colour of one legend swatch. [`super::ink`] keeps only the
//! extent of what is painted; this tracker keeps, for every filled path that
//! is exactly a rectangle, the rectangle and an identity for its colour, so a
//! segment can be matched to the legend entry drawn in the same colour. Only
//! equality of colours matters: the identity keeps the operator family, the
//! named colour space and the quantized components. Patterns, shadings and
//! paper white carry no series and are not kept.

use super::*;

/// Filled rectangles kept per page (a hatched page could otherwise grow
/// without bound).
const MAX_FILL_RECTS: usize = 4096;
/// Saved colours kept per content stream; deeper `q` nesting is ignored.
const MAX_COLOUR_STACK: usize = 64;
/// Components are compared at this resolution.
const COMPONENT_STEPS: f64 = 1000.0;
/// A component at or above this (additive) or at or below `1 -` this
/// (subtractive) is paper white.
const WHITE_MIN_COMPONENT: f64 = 0.97;
/// A path vertex sits on its bounding-box corner within this many points.
const CORNER_EPS_PT: f64 = 0.05;
/// Most vertices of a closed rectangle subpath (the closing point may repeat).
const RECT_MAX_VERTICES: usize = 5;
/// Components kept in a colour identity (CMYK has the most).
const MAX_COMPONENTS: usize = 4;

/// Identity of a fill colour: equal for fills painted in one colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FillColour {
    space: u64,
    comps: [u16; MAX_COMPONENTS],
}

/// A filled axis-aligned rectangle in device space (`x0 < x1`, `y0 < y1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub colour: FillColour,
}

/// How the current colour space reads its components.
#[derive(Clone, Copy, PartialEq)]
enum Space {
    Additive,
    Subtractive,
    /// A named space whose white point is not known.
    Named(u64),
}

/// Operator family tags of the device spaces in a colour identity.
const GRAY_TAG: u64 = 1;
const RGB_TAG: u64 = 2;
const CMYK_TAG: u64 = 3;

/// FNV-1a offset basis and prime: a stable identity for a resource name.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// Mixes the component count into a space's identity.
const SPACE_MIX: u64 = 31;

fn name_tag(name: &[u8]) -> u64 {
    name.iter().fold(FNV_OFFSET, |h, &b| (h ^ b as u64).wrapping_mul(FNV_PRIME))
}

fn colour_of(space: Space, tag: u64, vals: &[f64]) -> Option<FillColour> {
    if vals.is_empty() || vals.len() > MAX_COMPONENTS {
        return None;
    }
    let white = match space {
        Space::Additive => vals.iter().all(|v| *v >= WHITE_MIN_COMPONENT),
        Space::Subtractive => vals.iter().all(|v| *v <= 1.0 - WHITE_MIN_COMPONENT),
        Space::Named(_) => false,
    };
    if white {
        return None;
    }
    let mut comps = [0u16; MAX_COMPONENTS];
    for (c, v) in comps.iter_mut().zip(vals) {
        *c = (v.clamp(0.0, 1.0) * COMPONENT_STEPS).round() as u16;
    }
    Some(FillColour { space: tag.wrapping_mul(SPACE_MIX).wrapping_add(vals.len() as u64), comps })
}

/// Fill-colour and rectangle tracker run alongside the glyph walk.
pub(super) struct FillTracker {
    space: Space,
    space_tag: u64,
    colour: Option<FillColour>,
    stack: Vec<(Space, u64, Option<FillColour>)>,
    /// Device vertices of the subpath being built; `None` once it has a curve.
    subpath: Option<Vec<(f64, f64)>>,
    /// Rectangles among the finished subpaths of the current path, and whether
    /// any finished subpath was not one.
    pending: Vec<(f64, f64, f64, f64)>,
    irregular: bool,
    pub(super) rects: Vec<FillRect>,
}

impl Default for FillTracker {
    fn default() -> Self {
        let black = colour_of(Space::Additive, GRAY_TAG, &[0.0]);
        FillTracker {
            space: Space::Additive,
            space_tag: GRAY_TAG,
            colour: black,
            stack: Vec::new(),
            subpath: None,
            pending: Vec::new(),
            irregular: false,
            rects: Vec::new(),
        }
    }
}

impl FillTracker {
    fn close_subpath(&mut self) {
        let Some(pts) = self.subpath.take() else { return };
        let (x0, x1) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let (y0, y1) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let on = |v: f64, a: f64, b: f64| (v - a).abs() <= CORNER_EPS_PT || (v - b).abs() <= CORNER_EPS_PT;
        let corners = pts.iter().all(|p| on(p.0, x0, x1) && on(p.1, y0, y1));
        if pts.len() >= 4 && pts.len() <= RECT_MAX_VERTICES && corners && x1 - x0 > CORNER_EPS_PT && y1 - y0 > CORNER_EPS_PT {
            self.pending.push((x0, y0, x1, y1));
        } else if pts.len() > 1 {
            self.irregular = true;
        }
    }

    fn end_path(&mut self, filled: bool) {
        self.close_subpath();
        let rects = std::mem::take(&mut self.pending);
        let irregular = std::mem::take(&mut self.irregular);
        let Some(colour) = self.colour.filter(|_| filled && !irregular) else { return };
        let room = MAX_FILL_RECTS.saturating_sub(self.rects.len());
        self.rects.extend(rects.into_iter().take(room).map(|(x0, y0, x1, y1)| FillRect { x0, y0, x1, y1, colour }));
    }

    fn set_space(&mut self, name: &[u8]) {
        (self.space, self.space_tag) = match name {
            b"DeviceGray" | b"G" => (Space::Additive, GRAY_TAG),
            b"DeviceRGB" | b"RGB" => (Space::Additive, RGB_TAG),
            b"DeviceCMYK" | b"CMYK" => (Space::Subtractive, CMYK_TAG),
            other => (Space::Named(name_tag(other)), name_tag(other)),
        };
        self.colour = None;
    }

    /// Observe one operator under the current transformation `ctm`.
    pub(super) fn observe(&mut self, op: &Operation, ctm: &Mtx) {
        let nums: Vec<f64> = op.operands.iter().filter_map(num).collect();
        let pt = |i: usize| ctm.apply(nums[i], nums[i + 1]);
        match op.operator.as_str() {
            "q" if self.stack.len() < MAX_COLOUR_STACK => self.stack.push((self.space, self.space_tag, self.colour)),
            "Q" => {
                if let Some((s, t, c)) = self.stack.pop() {
                    (self.space, self.space_tag, self.colour) = (s, t, c);
                }
            }
            "g" => (self.space, self.space_tag, self.colour) = (Space::Additive, GRAY_TAG, colour_of(Space::Additive, GRAY_TAG, &nums)),
            "rg" => (self.space, self.space_tag, self.colour) = (Space::Additive, RGB_TAG, colour_of(Space::Additive, RGB_TAG, &nums)),
            "k" => (self.space, self.space_tag, self.colour) = (Space::Subtractive, CMYK_TAG, colour_of(Space::Subtractive, CMYK_TAG, &nums)),
            "cs" => self.set_space(op.operands.first().and_then(|o| o.as_name().ok()).unwrap_or(b"")),
            "sc" | "scn" => {
                // A pattern name among the operands paints no plain colour.
                let complete = nums.len() == op.operands.len();
                self.colour = if complete { colour_of(self.space, self.space_tag, &nums) } else { None };
            }
            "m" if nums.len() >= 2 => {
                self.close_subpath();
                self.subpath = Some(vec![pt(0)]);
            }
            "l" if nums.len() >= 2 => match self.subpath.as_mut() {
                Some(p) if p.len() < RECT_MAX_VERTICES => p.push(pt(0)),
                _ => self.irregular = true,
            },
            "c" | "v" | "y" => {
                self.subpath = None;
                self.irregular = true;
            }
            "h" => self.close_subpath(),
            "re" if nums.len() >= 4 => {
                self.close_subpath();
                let (x, y, w, h) = (nums[0], nums[1], nums[2], nums[3]);
                self.subpath = Some([(x, y), (x + w, y), (x + w, y + h), (x, y + h)].iter().map(|c| ctm.apply(c.0, c.1)).collect());
                self.close_subpath();
            }
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => self.end_path(true),
            "S" | "s" | "n" => self.end_path(false),
            _ => {}
        }
    }

    /// Append a Form XObject's filled rectangles.
    pub(super) fn merge(&mut self, sub: Vec<FillRect>) {
        let room = MAX_FILL_RECTS.saturating_sub(self.rects.len());
        self.rects.extend(sub.into_iter().take(room));
    }
}
