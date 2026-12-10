// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Boxes drawn side by side.
//!
//! Two small label/value tables drawn side by side carry only three vertical
//! rules each, and when one box starts lower than the other their rules no
//! longer agree on one band, so they never chain into a single side-by-side
//! frame (see [`super::gutter`]). Each box is then a frame of its own, and it
//! builds a table without a generic hit only when another frame sits beside
//! it (see [`has_side_sibling`]).

use super::{Frame, EDGE_EPS_PT};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{line_words, WordTok};

/// Is there another frame beside `f`: overlapping band, disjoint x-range?
pub(super) fn has_side_sibling(frames: &[Frame], i: usize) -> bool {
    let f = &frames[i];
    frames.iter().enumerate().any(|(j, g)| {
        let band_overlap = f.lo <= g.hi && g.lo <= f.hi;
        let x_disjoint = f.boundaries[0] >= g.boundaries[g.ncols()] - EDGE_EPS_PT
            || g.boundaries[0] >= f.boundaries[f.ncols()] - EDGE_EPS_PT;
        i != j && band_overlap && x_disjoint
    })
}

/// A box carries its own row labels when at least this fraction of its
/// in-band lines hold a word with a letter.
const MIN_LABELLED_LINE_FRAC: f64 = 0.5;

/// Does every box of a side-by-side `frame` label its own rows? A box of bare
/// values beside a labelled box is the same table continued across a second
/// box (more periods for the same rows), not a second table.
pub(super) fn every_box_labelled(lines: &[Vec<Span>], frame: &Frame) -> bool {
    frame.sides().iter().all(|side| {
        let (x0, x1) = (side.boundaries[0], side.boundaries[side.ncols()]);
        let (mut rows, mut labelled) = (0usize, 0usize);
        for line in lines.iter().filter(|l| l.first().is_some_and(|s| (side.lo..=side.hi).contains(&s.y))) {
            let words: Vec<WordTok> = line_words(line)
                .into_iter()
                .filter(|w| {
                    let c = 0.5 * (w.x0 + w.x1);
                    c > x0 + EDGE_EPS_PT && c < x1 - EDGE_EPS_PT
                })
                .collect();
            if words.is_empty() {
                continue;
            }
            rows += 1;
            if words.iter().any(|w| w.text.chars().any(char::is_alphabetic)) {
                labelled += 1;
            }
        }
        rows > 0 && labelled as f64 >= MIN_LABELLED_LINE_FRAC * rows as f64
    })
}
