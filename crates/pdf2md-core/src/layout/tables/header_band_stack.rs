// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Boxed tables of the same columns stacked in a column (the BoJ Tankan's
//! panels), each under a title line of its own: the rule closing one panel
//! runs as wide as the next box's top rule, so the two look like the rules
//! framing a one-line header band that holds the next panel's title. The
//! upper one is the panel above's closing rule: that table's last row sits
//! right over it. A header band under a table of other columns, or of
//! several lines, is left alone.

use super::super::rulers::TableHit;
use super::Rule;

/// A panel title's band holds this many lines.
const PANEL_TITLE_LINES: usize = 1;

fn ncols(hit: &TableHit) -> usize {
    hit.rows.iter().map(Vec::len).max().unwrap_or(0)
}

/// Is the band of `lines` lines over `hits[k]` a panel title between two
/// stacked panels: its top rule `top` closes another table of the same
/// columns, whose last row sits over the rule, at most `gap` above it,
/// across the rule's extent?
pub(super) fn is_panel_title(hits: &[TableHit], k: usize, top: Rule, gap: f64, lines: usize) -> bool {
    lines == PANEL_TITLE_LINES
        && hits.iter().enumerate().any(|(j, h)| {
            let b = &h.bbox;
            j != k && ncols(h) == ncols(&hits[k]) && b.y0 >= top.0 && b.y0 - top.0 <= gap && b.x0 < top.2 && b.x1 > top.1
        })
}
