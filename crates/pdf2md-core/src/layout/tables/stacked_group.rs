// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Emission of a group whose boxes stand in two or more stacked columns.
//!
//! Boxes stacked in columns and staggered against the other column (a
//! statistical survey page: three titled boxes on the left, four on the right)
//! form one group (see [`super::groups`]). The loose lines between them are
//! each box's own title, caption or note, so they are emitted inside their
//! column, at their place among its boxes: the lines above a box before it,
//! words beside a box and the lines under a column's last box after it,
//! column by column, left first.

use super::TableHit;
use crate::layout::glyph_stream::Span;

/// Do two of `hits` stand in one column (overlapping x-ranges)?
pub(super) fn is_stacked(hits: &[&TableHit]) -> bool {
    hits.iter().enumerate().any(|(a, h)| hits[a + 1..].iter().any(|m| h.bbox.x0 < m.bbox.x1 && m.bbox.x0 < h.bbox.x1))
}

/// Emit `hits` column by column, left first, each column's loose lines at
/// their place among its boxes. `side[k]` holds the spans of line `base + k`
/// that no box owns; `last` is the group's last line. `emit_lines` renders
/// one run of loose lines, `emit_table` one box.
pub(super) fn emit_stacked(
    out: &mut String,
    hits: &[&TableHit],
    side: &[Vec<Span>],
    base: usize,
    last: usize,
    emit_lines: &mut dyn FnMut(&mut String, &[Vec<Span>]),
    emit_table: &dyn Fn(&mut String, &TableHit),
) {
    let columns = columns_of(hits);
    // A loose span belongs to the column whose gutter midpoint it passes.
    let cuts: Vec<f64> = columns
        .windows(2)
        .map(|w| 0.5 * (right_edge(&w[0]) + left_edge(&w[1])))
        .collect();
    let column_of = |s: &Span| cuts.iter().filter(|&&c| s.x >= c).count();
    for (c, column) in columns.iter().enumerate() {
        let run = |from: usize, to: usize| -> Vec<Vec<Span>> {
            (from..to)
                .map(|li| side[li - base].iter().filter(|s| column_of(s) == c).cloned().collect::<Vec<Span>>())
                .filter(|l| !l.is_empty())
                .collect()
        };
        let mut emit_run = |out: &mut String, from: usize, to: usize| {
            let lines = run(from, to.max(from));
            if !lines.is_empty() {
                emit_lines(out, &lines);
            }
        };
        // Every line of the group is visited once per column: the run above
        // each box, the words beside it (after it), then the run under the
        // column's last box.
        let mut cursor = base;
        for hit in column {
            let start = hit.start.max(cursor);
            emit_run(out, cursor, start);
            emit_table(out, hit);
            cursor = start.max(hit.end + 1);
            emit_run(out, start, cursor);
        }
        emit_run(out, cursor, last + 1);
    }
}

/// `hits` in columns (x-overlap chains), left first, each top to bottom.
fn columns_of<'a>(hits: &[&'a TableHit]) -> Vec<Vec<&'a TableHit>> {
    let mut sorted: Vec<&TableHit> = hits.to_vec();
    sorted.sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
    let mut columns: Vec<Vec<&TableHit>> = Vec::new();
    for h in sorted {
        match columns.last_mut() {
            Some(col) if h.bbox.x0 < right_edge(col) => col.push(h),
            _ => columns.push(vec![h]),
        }
    }
    for col in &mut columns {
        col.sort_by_key(|h| h.start);
    }
    columns
}

fn left_edge(col: &[&TableHit]) -> f64 {
    col.iter().map(|h| h.bbox.x0).fold(f64::INFINITY, f64::min)
}

fn right_edge(col: &[&TableHit]) -> f64 {
    col.iter().map(|h| h.bbox.x1).fold(f64::NEG_INFINITY, f64::max)
}
