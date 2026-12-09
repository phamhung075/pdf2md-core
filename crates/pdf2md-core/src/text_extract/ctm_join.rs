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
//!
//! Other producers clip and place every fragment with an absolute `Td` (`q …
//! re W* n BT x y Td (…) Tj ET Q`) and cut a line wherever a field or a
//! non-breaking space starts, so a fragment can be a lone space (`Figure` +
//! ` ` + `1.1.`) or end in one (`Note: `). The `ET` then pushes no break (the
//! output already ends in whitespace) but the next object's `Td` does, after
//! trimming that space. The break is taken back the same way, and the trimmed
//! space restored. A table-of-contents page number placed far right on the
//! entry's baseline joins its entry too, unless another fragment follows it on
//! that baseline (then it was a table cell and the break is put back). Those
//! joins hold only when the stream reads as a table of contents: at least
//! [`MIN_TOC_ENTRIES`] joined page numbers that fall back down the page at
//! most once in [`MIN_STEPS_PER_FALL`] steps (a list of tables may start over
//! below the list of figures). Otherwise (a count or score column, a lone
//! running header) every one is put back at the end of the stream.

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
/// Most digits of an arabic table-of-contents page number.
const MAX_PAGE_NUMBER_DIGITS: usize = 4;
/// Fewest page-number joins that make a stream a table of contents.
const MIN_TOC_ENTRIES: usize = 3;
/// Steps from one joined page number to the next per allowed fall: a contents
/// page restarts its numbers once per list, a value column falls far oftener.
const MIN_STEPS_PER_FALL: usize = 4;

/// Where the output stood right after the last show: the length without the
/// trailing spaces, and whether there were any.
#[derive(Clone, Copy)]
struct LineEnd {
    core_len: usize,
    had_space: bool,
}

/// A lone arabic page number (`25`); no page is numbered 0.
fn page_number(t: &str) -> Option<u32> {
    let n = t.chars().count();
    if n == 0 || n > MAX_PAGE_NUMBER_DIGITS || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse().ok().filter(|&p| p > 0)
}

/// Whether the joined page numbers `pages`, in stream order, read as a table
/// of contents: enough of them, and rarely falling.
fn reads_as_toc(pages: &[u32]) -> bool {
    let falls = pages.windows(2).filter(|w| w[1] < w[0]).count();
    pages.len() >= MIN_TOC_ENTRIES && falls * MIN_STEPS_PER_FALL <= pages.len() - 1
}

/// The text of an entry a page number can close: it has words and does not
/// itself end in a number (a value column).
fn reads_as_entry(line: &str) -> bool {
    let t = line.trim_end();
    t.chars().any(char::is_alphabetic) && !t.ends_with(|c: char| c.is_ascii_digit())
}

/// Turn the joining space at `at` back into the line break it replaced.
fn restore_break(out: &mut String, at: usize) {
    if out.as_bytes().get(at) == Some(&b' ') {
        out.replace_range(at..at + 1, "\n");
    }
}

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
    /// The output right after the last show (see [`LineEnd`]).
    line_end: Option<LineEnd>,
    /// Byte offset of the space that joined a page number to its entry, while
    /// later fragments on that baseline may still show it was a table cell.
    page_number_join: Option<usize>,
    /// Every page-number join that stood: the space's byte offset and the
    /// page number, checked as a sequence by [`CtmJoin::finish`].
    toc_joins: Vec<(usize, u32)>,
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
    /// object's line, undo the line break pushed since that object's last show
    /// (by its `ET`, or by this object's `Td` after trimming a trailing space).
    /// `next_text` decodes the show, read only for a wide gap.
    pub(super) fn before_show(&mut self, out: &mut String, tp: &TextPos, next_text: impl FnOnce() -> String) {
        if !std::mem::replace(&mut self.first_show, false) {
            return;
        }
        let pending = self.page_number_join.take();
        let (Some(prev), Some((x, y, em))) = (self.last_end, self.device(tp)) else {
            return;
        };
        let em = em.max(prev.em);
        if (y - prev.y).abs() > JOIN_BASELINE_EM * em {
            return;
        }
        let gap = x - prev.x;
        let wide = gap > JOIN_SPACE_MAX_EM * em;
        if let Some(at) = pending {
            if wide {
                // Another cell follows the number on its baseline: a table row.
                self.toc_joins.pop();
                restore_break(out, at);
            } else {
                self.page_number_join = Some(at);
            }
        }
        let Some(end) = self.line_end else {
            return;
        };
        if gap < -JOIN_OVERLAP_EM * em || out.len() != end.core_len + 1 || !out.ends_with('\n') {
            return;
        }
        if !wide {
            out.truncate(end.core_len);
            if end.had_space || gap > WORD_GAP_EM * em {
                out.push(' ');
            }
            return;
        }
        let line_start = out[..end.core_len].rfind('\n').map_or(0, |i| i + 1);
        if !reads_as_entry(&out[line_start..end.core_len]) {
            return;
        }
        if let Some(page) = page_number(next_text().trim()) {
            out.truncate(end.core_len);
            self.page_number_join = Some(out.len());
            self.toc_joins.push((out.len(), page));
            out.push(' ');
        }
    }

    /// At the end of the stream: put back every page-number join unless they
    /// read as a table of contents (see [`reads_as_toc`]).
    pub(super) fn finish(&mut self, out: &mut String) {
        let joins = std::mem::take(&mut self.toc_joins);
        let pages: Vec<u32> = joins.iter().map(|&(_, p)| p).collect();
        if reads_as_toc(&pages) {
            return;
        }
        for (at, _) in joins {
            restore_break(out, at);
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

    /// After a show's text is final (any `/ActualText` rewrite applied):
    /// remember how the output ends.
    pub(super) fn note_output(&mut self, out: &str) {
        let core_len = out.trim_end_matches([' ', '\t']).len();
        self.line_end = Some(LineEnd { core_len, had_space: core_len < out.len() });
    }
}
