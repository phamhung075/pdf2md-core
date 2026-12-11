// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column-sized word spacing (`Tw`).
//!
//! A run is one span placed at its first glyph, which is right while the
//! glyphs inside it stand where their widths put them. A `Tw` of several ems
//! moves everything after a space a column to the right: a statistics producer
//! draws a bold row's cell as `4.9951 Tw ( 589.2) Tj` starting left of the
//! previous cell's value, so the value read ahead of that cell
//! (`5891,281.7`). Such a run is cut after each space, so every word gets its
//! own position. Justification `Tw` stays well under an em and keeps its runs
//! whole.
//!
//! The cut is only needed where reading the run at its start puts it on top
//! of a cell drawn before it on the line. A survey table draws `( 13.1)` with
//! a column-sized `Tw` from the blank after the previous cell: read at its
//! start the cell already lands in its own column, and its glyph position
//! instead put the values under a title's unit, so the title became the
//! table's header row and its wide first cell merged two value columns. Such
//! a run stays whole. A run drawn at the pen where the text before it ends (a
//! contents line's page number after its leader, ` 9` with a wide `Tw`) is
//! cut: read at its start it is glued to the leader, at its glyph it lines
//! up with the other page numbers.

use super::*;

/// Word spacing, in ems of the font, at or above which the words of a run
/// stand apart by a column: cut the run after its spaces.
const COLUMN_WORD_SPACING_EM: f64 = 1.0;

/// Byte lengths of the pieces of a run whose `Tw` is column-sized: each piece
/// ends after a space that is followed by a non-space code. `None` for an
/// ordinary `Tw` or a run with no such space. `font_em` is the font size in
/// text space units (`Tf` size times the font's em scale), `hz` the `Tz`
/// factor.
pub(super) fn wide_word_spaced_pieces(
    codec: &Codec,
    bytes: &[u8],
    tw: f64,
    hz: f64,
    font_em: f64,
) -> Option<Vec<usize>> {
    if font_em <= 0.0 || tw * hz < COLUMN_WORD_SPACING_EM * font_em {
        return None;
    }
    let codes = codec.code_spaces(bytes);
    let mut pieces = Vec::new();
    let mut cur = 0usize;
    for (i, &(len, is_space)) in codes.iter().enumerate() {
        cur += len;
        let next_ink = codes.get(i + 1).is_some_and(|&(_, s)| !s);
        if is_space && next_ink {
            pieces.push(cur);
            cur = 0;
        }
    }
    if pieces.is_empty() {
        return None;
    }
    if cur > 0 {
        pieces.push(cur);
    }
    Some(pieces)
}

/// How many spans back, in drawing order, to look for a cell the run starts
/// on: a row's earlier cells are drawn just before it.
pub(super) const LOOKBACK_SPANS: usize = 16;
/// Baselines closer than this share a line, in ems of the earlier span.
const SAME_BASELINE_EM: f64 = 0.3;

/// Slack, in ems of the earlier span, for a run that starts at the pen where
/// that span's text ends (rounding of the text matrix).
const PEN_END_SLACK_EM: f64 = 0.05;

/// Whether a run that starts at `start` and whose first word stands at
/// `ink_x` starts within a span drawn shortly before it on the same baseline
/// (on its ink, or at the pen where its text and spacing end), left of where
/// that word lands: read at its start, the run would sort ahead of, into or
/// against that span.
pub(super) fn starts_on_earlier_ink(spans: &[Span], start: (f64, f64), ink_x: f64) -> bool {
    spans.iter().rev().take(LOOKBACK_SPANS).any(|s| {
        (s.y - start.1).abs() <= SAME_BASELINE_EM * s.size
            && !s.text.trim().is_empty()
            && start.0 < s.x + s.advance.max(s.word_advance) + PEN_END_SLACK_EM * s.size
            && s.x < ink_x
    })
}

#[cfg(test)]
#[path = "word_spacing_tests.rs"]
mod word_spacing_tests;
