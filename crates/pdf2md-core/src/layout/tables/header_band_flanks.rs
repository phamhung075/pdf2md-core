// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Spanners set inside their group rule (`——— 2023 ———`).
//!
//! A statistical release (the Fed's Z.1 tables) draws a year's group rule at
//! the year's own height, broken around the label, rather than under it:
//! `——— 2023 ———` over `Q1 Q2 Q3 Q4`. The rule pieces either side of the
//! label state its group exactly, but the band's levels are read from rules
//! under the labels, so the year was placed by the columns its text overlaps
//! (over `Q2`), or, over one column only, glued into the leaf label under it.
//!
//! Each such label gets the group rule it is set in: one rule from the start
//! of the piece on its left to the end of the piece on its right, set just
//! under its baseline, where the levels pass reads a group rule. Only a rule
//! broken around the label counts: one running over it at that height is
//! the group rule of a spanner just above it.

use super::{band_line_cells, Cell, Rule};
use crate::layout::glyph_stream::Span;

/// A label is set in a rule whose pieces end at most this many em from its
/// ends (the white space knocked out around the label).
const FLANK_GAP_EM: f64 = 1.0;
/// A rule a label is set in lies at least this many em above its baseline
/// (through its figures): a rule along the baseline is a cell's lower border
/// that the label sits on.
const FLANK_MIN_RISE_EM: f64 = 0.2;
/// It lies at most this many em above the baseline (under the top of its
/// figures); a rule higher up is the group rule of a spanner a level up.
const FLANK_MAX_RISE_EM: f64 = 0.8;
/// The label's own group rule is set this many em under its baseline: above
/// the next band line, below the label, as a rule drawn under it would be.
const FLANK_RULE_DROP_EM: f64 = 0.2;

/// The group rule the label `cell` (baseline `y`, font `size`) is set in:
/// rule `pieces` at its height (from [`FLANK_MIN_RISE_EM`] to
/// [`FLANK_MAX_RISE_EM`] above the baseline) broken where the label is: none of them runs over
/// the label, one ends within [`FLANK_GAP_EM`] left of it and one starts
/// within it right of it. The rule runs from the start of the left piece to
/// the end of the right one, set [`FLANK_RULE_DROP_EM`] under the baseline.
/// A rule running unbroken over the label is the group rule of a spanner
/// above it.
pub(super) fn flanking_rule(cell: &Cell, y: f64, size: f64, pieces: &[Rule]) -> Option<Rule> {
    let reach = FLANK_GAP_EM * size;
    let at_height: Vec<&Rule> = pieces.iter().filter(|r| r.0 >= y + FLANK_MIN_RISE_EM * size && r.0 <= y + FLANK_MAX_RISE_EM * size).collect();
    if at_height.iter().any(|r| r.1 < cell.1 && r.2 > cell.0) {
        return None;
    }
    let left = at_height.iter().find(|r| r.2 <= cell.0 && r.2 >= cell.0 - reach)?.1;
    let right = at_height.iter().find(|r| r.1 >= cell.1 && r.1 <= cell.1 + reach)?.2;
    Some((y - FLANK_RULE_DROP_EM * size, left, right))
}

/// `pieces` with the group rule of every band label set inside one
/// ([`flanking_rule`]) added: the labels are `lines`' cells over `cols`.
pub(super) fn with_flanking_rules(lines: &[Vec<Span>], cols: &[(f64, f64)], pieces: &[Rule]) -> Vec<Rule> {
    let mut out = pieces.to_vec();
    for line in lines {
        for cell in band_line_cells(line, cols) {
            let on_cell = line.iter().filter(|s| !s.text.trim().is_empty() && s.x < cell.1 && s.x + s.advance > cell.0);
            let (y, size) = on_cell.fold((f64::INFINITY, 0.0_f64), |(y, size), s| (y.min(s.y), size.max(s.size)));
            if let Some(rule) = flanking_rule(&cell, y, size, pieces) {
                out.push(rule);
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "header_band_flanks_tests.rs"]
mod tests;
