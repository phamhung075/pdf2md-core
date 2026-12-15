// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Painted vector ink: the device bounding box of every stroked or filled
//! subpath on a page.
//!
//! The rule channels the walker already keeps (`underline_segs`,
//! `vertical_segs`, `cell_rects`) only hold thin rules and closed cell boxes,
//! which is what table recovery needs. Chart recognition needs the rest of the
//! drawing too — gridlines, tick marks, bars, curves, legend swatches — to tell
//! a plot area from a column of numbers. A clipping path (`W n`) and a path
//! discarded with `n` paint nothing and are not recorded.

use super::*;

/// Painted subpaths kept per page; beyond this the drawing is not recorded
/// any further (a hatched or stippled page would otherwise grow without bound).
pub(crate) const MAX_INK_BOXES: usize = 8192;

/// Device bounding box of one painted subpath (`x0 <= x1`, `y0 <= y1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkBox {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl InkBox {
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
}

/// Subpath tracker run alongside the glyph walk.
#[derive(Default)]
pub(super) struct InkTracker {
    /// Device extent of the subpath being built.
    current: Option<InkBox>,
    /// Finished subpaths of the current path, waiting for a paint operator.
    pending: Vec<InkBox>,
    pub(super) boxes: Vec<InkBox>,
    /// The `re` boxes of the current path.
    pending_re: Vec<CellBox>,
    /// Every `re` box painted with a stroke: a cell drawn as a frame. (Closed
    /// `m`/`l` boxes are in `cell_rects`; a box only filled is a shade.)
    pub(super) framed: Vec<CellBox>,
}

/// An axis-aligned box `(x0, y0, x1, y1)`.
pub(super) type CellBox = (f64, f64, f64, f64);

impl InkTracker {
    fn extend(&mut self, (x, y): (f64, f64)) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        self.current = Some(match self.current {
            Some(b) => InkBox { x0: b.x0.min(x), y0: b.y0.min(y), x1: b.x1.max(x), y1: b.y1.max(y) },
            None => InkBox { x0: x, y0: y, x1: x, y1: y },
        });
    }

    fn close_subpath(&mut self) {
        if let Some(b) = self.current.take() {
            self.pending.push(b);
        }
    }

    fn paint(&mut self, stroke: bool) {
        self.close_subpath();
        let boxes = self.pending_re.drain(..);
        if stroke {
            self.framed.extend(boxes.take(MAX_INK_BOXES.saturating_sub(self.framed.len())));
        }
        let room = MAX_INK_BOXES.saturating_sub(self.boxes.len());
        let n = self.pending.len().min(room);
        self.boxes.extend(self.pending.drain(..n));
        self.pending.clear();
    }

    /// Observe one operator under the current transformation `ctm`.
    pub(super) fn observe(&mut self, op: &Operation, ctm: &Mtx) {
        let nums: Vec<f64> = op.operands.iter().filter_map(num).collect();
        let pt = |i: usize| ctm.apply(nums[i], nums[i + 1]);
        match op.operator.as_str() {
            "m" if nums.len() >= 2 => {
                self.close_subpath();
                self.extend(pt(0));
            }
            "l" if nums.len() >= 2 => self.extend(pt(0)),
            "c" if nums.len() >= 6 => (0..3).for_each(|i| self.extend(pt(2 * i))),
            "v" | "y" if nums.len() >= 4 => (0..2).for_each(|i| self.extend(pt(2 * i))),
            "re" if nums.len() >= 4 => {
                self.close_subpath();
                let (x, y, w, h) = (nums[0], nums[1], nums[2], nums[3]);
                for corner in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
                    self.extend(ctm.apply(corner.0, corner.1));
                }
                self.pending_re.extend(self.current.map(|b| (b.x0, b.y0, b.x1, b.y1)));
                self.close_subpath();
            }
            "S" | "s" | "B" | "B*" | "b" | "b*" => self.paint(true),
            "f" | "F" | "f*" => self.paint(false),
            "n" => {
                self.current = None;
                self.pending.clear();
                self.pending_re.clear();
            }
            _ => {}
        }
    }

    /// Append a Form XObject's painted ink.
    pub(super) fn merge(&mut self, sub: Vec<InkBox>, framed: Vec<CellBox>) {
        self.framed.extend(framed.into_iter().take(MAX_INK_BOXES.saturating_sub(self.framed.len())));
        let room = MAX_INK_BOXES.saturating_sub(self.boxes.len());
        self.boxes.extend(sub.into_iter().take(room));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_stroked_re_boxes_are_frames() {
        let mut ink = InkTracker::default();
        let mut run = |operator: &str, operands: [f32; 4]| {
            let operands = operands.into_iter().map(Object::Real).collect();
            ink.observe(&Operation::new(operator, operands), &Mtx { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 });
        };
        for (paint, x) in [("S", 10.0), ("f", 20.0), ("n", 30.0), ("B", 40.0)] {
            run("re", [x, 5.0, 8.0, 6.0]);
            run(paint, [0.0; 4]);
        }
        assert_eq!(ink.framed, [(10.0, 5.0, 18.0, 11.0), (40.0, 5.0, 48.0, 11.0)]);
        assert_eq!(ink.boxes.len(), 3);
    }
}
