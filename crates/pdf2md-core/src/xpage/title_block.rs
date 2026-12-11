// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Title blocks above a page's tables.
//!
//! A statistical release prints one titled table per page ("Consumer Credit
//! Outstanding (Levels)" then "(Flows)"), every one under the same period
//! header and often without a numbered caption, each title over the same unit
//! or adjustment line ("Not seasonally adjusted"). The next page's table under
//! such a parallel title block is a new table, not the open table continued.
//!
//! A continuation page repeats its table's title block whole, shortens it with
//! a continuation cue ("—continued", "(Concluded)"), carries a single label
//! line, or carries page furniture unrelated to the title (a statement's
//! per-page letterhead); none of those starts a new table.

use super::continuation::has_continuation_cue;

/// A title block needs at least this many lines (a title over a unit or
/// adjustment line); a single line above a table is a label, not a block.
const MIN_TITLE_LINES: usize = 2;
/// Markdown emphasis and heading characters around a title line.
const MARKUP: [char; 4] = ['#', '*', '_', ' '];

/// The title block right above a table: the paragraph (consecutive non-blank,
/// non-table lines) ending at the last non-blank line of `lines`, normalised.
/// Empty when that last line is a table row.
pub(super) fn title_block(lines: &[String]) -> Vec<String> {
    let mut block: Vec<String> = lines
        .iter()
        .rev()
        .skip_while(|l| l.trim().is_empty())
        .take_while(|l| !l.trim().is_empty() && !super::is_table_row(l))
        .map(|l| l.trim().trim_matches(MARKUP).to_lowercase())
        .collect();
    block.reverse();
    block
}

/// Whether the next page's table, under title block `next`, starts a new
/// table rather than continuing the open table titled `open`: `next` is a
/// title block of its own whose title line differs from the open table's but
/// which shares a line with it (the same unit or adjustment line), so the two
/// are parallel titles of two tables, and no line of either block marks the
/// table as continued (see [`super::continuation`]).
pub(super) fn parallel_title(open: &[String], next: &[String]) -> bool {
    let (Some(open_title), Some(next_title)) = (open.first(), next.first()) else {
        return false;
    };
    next.len() >= MIN_TITLE_LINES
        && open_title != next_title
        && next.iter().any(|l| open.contains(l))
        && !open.iter().chain(next).any(|l| has_continuation_cue(l))
}
