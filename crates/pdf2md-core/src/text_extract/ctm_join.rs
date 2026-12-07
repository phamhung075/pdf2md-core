// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! String-walker join of text objects that continue one visual line.
//!
//! The string walker ends a line at every `ET`. Some producers draw a line as
//! several text objects placed by the CTM alone (`q 1 0 0 1 x y cm BT … 0 0 Td
//! (…) Tj ET Q`), splitting it wherever they applied a kerning pair, so the
//! split can fall inside a word ("Reser" + "ve"). Each fragment then became
//! its own line and the reflow joined them with a space ("Reser ve"). This
//! tracker follows the CTM and, when a text object's first show starts on the
//! previous object's device baseline right where its last show ended, takes the
//! `ET` line break back: no separator for a kerning-sized gap, one space for a
//! word-sized gap. Wider gaps (table cells, columns) keep their line break.

use super::*;
use crate::layout::glyph_stream::{mtx_from, Mtx};

/// `q` nesting tracked for the CTM; deeper saves reuse the current matrix (the
/// walker's own graphics-state stack has the same bound).
const MAX_JOIN_GSTATE_DEPTH: usize = 64;
/// Largest baseline difference, in em, between two text objects of one line.
const JOIN_BASELINE_EM: f64 = 0.1;
/// Largest overlap, in em, of the next object's origin back over the previous
/// object's end (a negative kerning pair).
const JOIN_OVERLAP_EM: f64 = 0.3;
/// Widest gap, in em, still read as an inter-word space; anything wider is a
/// cell or column boundary and keeps the line break.
const JOIN_SPACE_MAX_EM: f64 = 0.6;

/// Where the previous text object's last show ended, in device space.
#[derive(Clone, Copy)]
struct ShowEnd {
    x: f64,
    y: f64,
    em: f64,
}

#[derive(Default)]
pub(super) struct CtmJoin {
    ctm: Option<Mtx>,
    stack: Vec<Option<Mtx>>,
    last_end: Option<ShowEnd>,
    /// `out.len()` right after the line break the last `ET` pushed.
    et_break_at: Option<usize>,
    /// True until the first show of the current text object.
    first_show: bool,
}

impl CtmJoin {
    fn ctm(&self) -> Mtx {
        self.ctm.unwrap_or(Mtx::ID)
    }

    /// Track `q`/`Q`/`cm`/`BT` (call for every operator before it is applied).
    pub(super) fn observe(&mut self, op: &Operation) {
        match op.operator.as_str() {
            "q" if self.stack.len() < MAX_JOIN_GSTATE_DEPTH => self.stack.push(self.ctm),
            "Q" => {
                if let Some(m) = self.stack.pop() {
                    self.ctm = m;
                }
            }
            "cm" => {
                if let Some(m) = mtx_from(op) {
                    let mut ctm = self.ctm();
                    ctm.pre_mul(&m);
                    self.ctm = Some(ctm);
                }
            }
            "BT" => self.first_show = true,
            _ => {}
        }
    }

    /// Device position of the text cursor, when the walker's text space is a
    /// plain translation of user space (no scaled or rotated `Tm`) and the CTM
    /// is upright and unrotated.
    fn device(&self, tp: &TextPos) -> Option<(f64, f64, f64)> {
        let m = self.ctm();
        if tp.unusable || tp.size <= 0.0 || m.b.abs() > 1e-6 || m.c.abs() > 1e-6 || m.a <= 0.0 || m.d <= 0.0 {
            return None;
        }
        let (x, y) = m.apply(tp.cur_x, tp.cur_y);
        Some((x, y, tp.size * m.a))
    }

    /// Before a show: if it opens a text object that continues the previous
    /// object's line, undo that object's `ET` line break.
    pub(super) fn before_show(&mut self, out: &mut String, tp: &TextPos) {
        let first = std::mem::replace(&mut self.first_show, false);
        let break_at = self.et_break_at.take();
        if !first || break_at != Some(out.len()) || !out.ends_with('\n') {
            return;
        }
        let (Some(prev), Some((x, y, em))) = (self.last_end, self.device(tp)) else {
            return;
        };
        let em = em.max(prev.em);
        if (y - prev.y).abs() > JOIN_BASELINE_EM * em {
            return;
        }
        let gap = x - prev.x;
        if gap < -JOIN_OVERLAP_EM * em || gap > JOIN_SPACE_MAX_EM * em {
            return;
        }
        out.pop();
        if gap > WORD_GAP_EM * em {
            out.push(' ');
        }
    }

    /// After a show: remember where it ended. Only a show whose advance was
    /// measured from font widths has a known end (`prev_end_x` is its end).
    pub(super) fn after_show(&mut self, tp: &TextPos) {
        self.last_end = match tp.prev_end_x {
            Some(end) if end == tp.cur_x => self.device(tp).map(|(x, y, em)| ShowEnd { x, y, em }),
            _ => None,
        };
    }

    /// At `ET`: `pushed_break` says whether the walker pushed a line break.
    pub(super) fn at_et(&mut self, out: &str, pushed_break: bool) {
        self.et_break_at = pushed_break.then_some(out.len());
    }
}
