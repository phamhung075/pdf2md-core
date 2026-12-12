// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Not-applicable marks in the value cells of statistical tables.
//!
//! A short dotted mark (`...`, `..`, `. . .`) set alone in a value cell
//! says "not applicable" (a central bank's maturity distribution, a national
//! statistics office's yearbook), which an empty cell ("no entry") does not.
//! The row model reads every dotted run after the label as fill and drops it
//! (a dense national-accounts table fills whole empty cells with leader dots);
//! here a mark is put back in its cell. A mark is shorter than a leader, set
//! off from the token before it by more than a leader's dot pitch or a word
//! space, and lies over a value column whose cell the row leaves empty. Dots
//! running out a label (a short leader ending before the value columns, a
//! leader drawn in pieces across an empty column) are none of these.

use super::super::leader_rows::{is_fill, leader_run, ValueColumn};
use super::super::rulers::{line_words, WordTok};
use crate::layout::glyph_stream::Span;

/// A mark stands at least this many em from the token before it: the pieces
/// of a leader follow each other a dot pitch or a word space apart, while two
/// value cells are a column gutter apart.
const MARK_SET_OFF_EM: f64 = 1.0;

/// Whether `text` is a dotted mark: a dotted fill too short for a leader.
fn is_mark_text(text: &str) -> bool {
    is_fill(text) && leader_run(text).is_none()
}

/// The not-applicable marks of `line`: dotted marks set off from the token
/// before them by [`MARK_SET_OFF_EM`]. A mark never opens a line.
fn marks(line: &[Span]) -> Vec<WordTok> {
    let words = line_words(line);
    let size = line.iter().map(|s| s.size).fold(0.0, f64::max);
    words
        .windows(2)
        .filter(|w| is_mark_text(&w[1].text) && w[1].x0 - w[0].x1 >= MARK_SET_OFF_EM * size)
        .map(|w| w[1].clone())
        .collect()
}

/// `cells` (label column first, one cell per value column of `cols`) with
/// each not-applicable mark of `line` in the value column it overlaps most,
/// when the row leaves that cell empty.
pub(super) fn place_marks(cells: &mut [String], line: &[Span], cols: &[ValueColumn]) {
    for m in marks(line) {
        let overlap = |c: &ValueColumn| m.x1.min(c.x1) - m.x0.max(c.x0);
        let best = cols.iter().enumerate().max_by(|a, b| overlap(a.1).total_cmp(&overlap(b.1)));
        if let Some((c, col)) = best {
            if overlap(col) > 0.0 && cells[c + 1].is_empty() {
                cells[c + 1] = m.text.trim().to_string();
            }
        }
    }
}
