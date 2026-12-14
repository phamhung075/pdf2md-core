// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header rows of a column-numbered table's band (see
//! [`super::column_numbers`]), in the engine's header-grid form: one row per
//! spanner level, each spanner in the first column it spans and the covered
//! columns empty, then one row of the column labels, each column's stacked
//! pieces joined by an in-cell break.
//!
//! A spanner nested under another (`Composite index` over columns 1-6 under
//! `Surveys` over 1-9) is one level down; a spanner's wrapped second line
//! (same columns) continues it. A spanner set under the column labels of all
//! its columns (a units line, `Annual percentage changes`) is read after the
//! column labels, as the band prints it.

use super::super::column_numbers_cells::Placed;
use crate::models::CELL_LINE_BREAK_PENDING;

/// One spanner: the columns it spans, its level, the band line it opens on
/// and its text.
struct Spanner {
    first: usize,
    last: usize,
    level: usize,
    line: usize,
    text: String,
}

fn push_piece(cell: &mut String, piece: &str, sep: char) {
    if !cell.is_empty() {
        cell.push(sep);
    }
    cell.push_str(piece);
}

/// The band's spanners, top to bottom, each line's pieces of one spanner
/// joined with a space and its lines with an in-cell break.
fn spanners(band: &[(usize, Vec<Placed>)]) -> Vec<Spanner> {
    let mut out: Vec<Spanner> = Vec::new();
    for (k, (_, cells)) in band.iter().enumerate() {
        let mut line: Vec<(usize, usize, String)> = Vec::new();
        for p in cells.iter().filter(|p| p.group) {
            match line.iter_mut().find(|(f, l, _)| *f == p.col && *l == p.last) {
                Some(piece) => push_piece(&mut piece.2, &p.text, ' '),
                None => line.push((p.col, p.last, p.text.clone())),
            }
        }
        for (first, last, text) in line {
            if let Some(s) = out.iter_mut().find(|s| s.first == first && s.last == last) {
                push_piece(&mut s.text, &text, CELL_LINE_BREAK_PENDING);
                continue;
            }
            let over = out.iter().filter(|s| s.first <= last && first <= s.last).map(|s| s.level + 1).max();
            out.push(Spanner { first, last, level: over.unwrap_or(0), line: k, text });
        }
    }
    out
}

/// Whether the spanner, its columns stated by the band's rules, sits under
/// the column labels of all its columns (at least one of them labelled).
fn under_labels(s: &Spanner, band: &[(usize, Vec<Placed>)]) -> bool {
    if s.last == s.first {
        return false;
    }
    let labels: Vec<usize> = band
        .iter()
        .enumerate()
        .flat_map(|(k, (_, cells))| cells.iter().filter(|p| !p.group && p.col >= s.first && p.col <= s.last).map(move |_| k))
        .collect();
    !labels.is_empty() && labels.iter().all(|&k| k < s.line)
}

/// One row per level of `spanners`, levels renumbered from the top.
fn level_rows(spanners: &[&Spanner], ncols: usize) -> Vec<Vec<String>> {
    let mut levels: Vec<usize> = spanners.iter().map(|s| s.level).collect();
    levels.sort_unstable();
    levels.dedup();
    levels
        .iter()
        .map(|&lv| {
            let mut row = vec![String::new(); ncols];
            for s in spanners.iter().filter(|s| s.level == lv) {
                push_piece(&mut row[s.first], &s.text, CELL_LINE_BREAK_PENDING);
            }
            row
        })
        .collect()
}

/// Header rows from the band: the spanner levels over the column labels,
/// the row of column labels, then the spanners set under the labels.
pub(super) fn header_rows(band: &[(usize, Vec<Placed>)], ncols: usize) -> Vec<Vec<String>> {
    let mut leaf = vec![String::new(); ncols];
    for (_, cells) in band {
        let mut line_leaf = vec![String::new(); ncols];
        for p in cells.iter().filter(|p| !p.group) {
            push_piece(&mut line_leaf[p.col], &p.text, ' ');
        }
        for c in 0..ncols {
            if !line_leaf[c].is_empty() {
                push_piece(&mut leaf[c], &line_leaf[c], CELL_LINE_BREAK_PENDING);
            }
        }
    }
    let all = spanners(band);
    let (below, above): (Vec<&Spanner>, Vec<&Spanner>) = all.iter().partition(|s| under_labels(s, band));
    let mut rows = level_rows(&above, ncols);
    rows.push(leaf);
    rows.extend(level_rows(&below, ncols));
    rows.into_iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect()
}
