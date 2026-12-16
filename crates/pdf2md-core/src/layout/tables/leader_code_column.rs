// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Code columns between the labels and the figures of a statistical table.
//!
//! A price release names each commodity group by an item code; most codes are
//! plain numbers, a few hold a letter ("2A"), and a trade release counts its
//! sections in Roman numerals. Such a code is no value, so its row was refused,
//! and one refused row was enough to give up the whole table.
//!
//! One capital word beside figures proves nothing (the last word of a label).
//! Codes standing in a column where every other row holds a code or a short
//! whole number are a code column.

use super::leader_dates::TextColumn;
use super::leader_rows::{parse_leader_row_in, LeaderRow, ValueColumn};
use super::rulers::WordTok;
use crate::layout::glyph_stream::Span;

/// A code holds at most this many characters.
const MAX_CODE_CHARS: usize = 5;
/// A code column holds a code or a short whole number in at least this many
/// rows.
const MIN_CODE_ROWS: usize = 3;
/// A code stands at least this many em from the label or the cell before it.
const CODE_GAP_EM: f64 = 1.0;
/// A row with a code carries at least this many cells after it.
const MIN_VALUES_AFTER: usize = 2;

/// Whether `text` is a code with a letter: capitals, digits and hyphens.
pub(super) fn is_code(text: &str) -> bool {
    let t = text.trim();
    t.len() <= MAX_CODE_CHARS
        && t.chars().any(|c| c.is_ascii_uppercase())
        && t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
}

fn is_short_integer(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && t.len() <= MAX_CODE_CHARS && t.chars().all(|c| c.is_ascii_digit())
}

/// Whether the code cell `k` of `row` is set off from what precedes it and
/// followed by figures.
fn stands_alone(row: &LeaderRow, k: usize, size: f64) -> bool {
    if k == 0 && row.label.is_empty() {
        // The row labels themselves are codes.
        return false;
    }
    let before = if k == 0 { row.label_x1 } else { row.values[k - 1].x1 };
    let set_off = (k == 0 && row.leader) || row.values[k].x0 - before >= CODE_GAP_EM * size;
    set_off && row.values.len() - k > MIN_VALUES_AFTER
}

/// Whether `row` holds a code in one of `cols`, with figures after it.
pub(super) fn has_code(row: &LeaderRow, cols: &[TextColumn]) -> bool {
    let coded = |v: &WordTok| is_code(&v.text) && cols.iter().any(|c| c.code && c.holds(v));
    row.values.iter().position(coded).is_some_and(|k| (k > 0 || !row.label.is_empty()) && row.values.len() - k > MIN_VALUES_AFTER)
}

/// The code columns of `lines`.
pub(super) fn code_columns(lines: &[Vec<Span>]) -> Vec<TextColumn> {
    // Read every line as if a code could stand anywhere.
    let anywhere = [TextColumn { x: ValueColumn { x0: f64::NEG_INFINITY, x1: f64::INFINITY }, code: true }];
    let rows: Vec<(LeaderRow, f64)> = lines
        .iter()
        .filter_map(|l| Some((parse_leader_row_in(l, &anywhere)?, l.iter().map(|s| s.size).fold(0.0, f64::max))))
        .collect();
    let mut codes: Vec<ValueColumn> = rows
        .iter()
        .flat_map(|(r, size)| {
            r.values
                .iter()
                .enumerate()
                .filter(|(k, v)| is_code(&v.text) && stands_alone(r, *k, *size))
                .map(|(_, v)| ValueColumn { x0: v.x0, x1: v.x1 })
        })
        .collect();
    codes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut cols: Vec<TextColumn> = Vec::new();
    for x in codes {
        match cols.last_mut() {
            Some(c) if x.x0 <= c.x.x1 => c.x.x1 = c.x.x1.max(x.x1),
            _ => cols.push(TextColumn { x, code: true }),
        }
    }
    cols.retain(|c| {
        let cells: Vec<&WordTok> = rows.iter().flat_map(|(r, _)| r.values.iter().filter(|v| c.holds(v))).collect();
        cells.len() >= MIN_CODE_ROWS && cells.iter().all(|v| is_code(&v.text) || is_short_integer(&v.text))
    });
    cols
}

#[cfg(test)]
#[path = "leader_code_column_tests.rs"]
mod tests;
