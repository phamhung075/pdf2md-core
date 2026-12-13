// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Body side of the drawn-header-grid model (see [`super::header_grid`]):
//! the output columns under each header cell, and the body rows re-cut on the
//! drawn column edges.

use super::header_grid::{baseline, line_size, HeaderGrid, EDGE_TOL_PT};
use super::rule_bands::is_value;
use super::rulers::{line_words, min_gutter_for, row_cells, WordTok};
use crate::layout::glyph_stream::Span;

/// Collinear rule pieces whose `y` differ by at most this are one rule.
const SAME_RULE_Y_PT: f64 = 0.75;
/// A row rule covers at least this fraction of the grid width.
const MIN_RULE_COVER_FRAC: f64 = 0.9;
/// A ruled body has at least this many row rules; fewer reads one row per line.
const MIN_ROW_RULES: usize = 2;
/// Value cells whose right edges lie within this distance share a sub-column.
const SUBCOLUMN_EDGE_TOL_PT: f64 = 3.0;
/// A sub-column under one header cell holds at least this many value cells.
const MIN_SUBCOLUMN_CELLS: usize = 2;

/// Two words of running text are at most this many em apart (word spacing,
/// stretched by justification).
const MAX_WORD_GAP_EM: f64 = 0.6;
/// A header cell's text edge is a run start shared by at least this many
/// body lines (within [`EDGE_TOL_PT`]).
const MIN_TEXT_EDGE_LINES: usize = 2;

/// Sub-column intervals under one header cell, left to right.
pub(super) type LeafColumns = Vec<(f64, f64)>;

/// The bottom-level header cell a word belongs to: the one holding its
/// centre, else the nearest.
fn word_leaf(grid: &HeaderGrid, w: &WordTok) -> usize {
    let cx = 0.5 * (w.x0 + w.x1);
    let dist = |l: &(f64, f64, f64, f64)| (l.0 - cx).max(cx - l.2).max(0.0);
    (0..grid.leaves.len())
        .min_by(|&a, &b| dist(&grid.leaves[a]).partial_cmp(&dist(&grid.leaves[b])).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(0)
}

/// Gutter-separated cells of one line inside header cell `leaf`.
fn leaf_cells(line: &[Span], grid: &HeaderGrid, leaf: usize) -> Vec<(f64, f64, String)> {
    let words: Vec<WordTok> = line_words(line).into_iter().filter(|w| word_leaf(grid, w) == leaf).collect();
    row_cells(&words, min_gutter_for(line_size(line)))
}

/// The columns under one header cell. A cell over two or more right-aligned
/// value columns (a component and a total column under one year) keeps them
/// apart: the value cells under it, clustered by their right edges, give the
/// sub-column intervals. Clusters whose intervals overlap are one column
/// (centred or ragged values), and only clusters of at least
/// [`MIN_SUBCOLUMN_CELLS`] cells count; a stray value joins the nearest.
fn leaf_columns(lines: &[Vec<Span>], body: &[usize], grid: &HeaderGrid, leaf: usize) -> LeafColumns {
    let whole = vec![(grid.leaves[leaf].0, grid.leaves[leaf].2)];
    let mut cells: Vec<(f64, f64)> = body
        .iter()
        .map(|&i| leaf_cells(&lines[i], grid, leaf))
        .filter(|c| c.iter().all(|(_, _, t)| is_value(t)))
        .flat_map(|c| c.into_iter().map(|(a, b, _)| (a, b)))
        .collect();
    cells.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    // (x0, x1, cells) per right-edge cluster.
    let mut clusters: Vec<(f64, f64, usize)> = Vec::new();
    for (a, b) in cells {
        match clusters.last_mut() {
            Some(c) if b - c.1 <= SUBCOLUMN_EDGE_TOL_PT => *c = (c.0.min(a), b, c.2 + 1),
            _ => clusters.push((a, b, 1)),
        }
    }
    clusters.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(f64, f64, usize)> = Vec::new();
    for c in clusters {
        match merged.last_mut() {
            Some(m) if c.0 <= m.1 => *m = (m.0, m.1.max(c.1), m.2 + c.2),
            _ => merged.push(c),
        }
    }
    let anchors: LeafColumns = merged.iter().filter(|c| c.2 >= MIN_SUBCOLUMN_CELLS).map(|c| (c.0, c.1)).collect();
    if anchors.len() >= 2 {
        anchors
    } else {
        whole
    }
}

/// The output columns under every header cell, left to right.
pub(super) fn columns(lines: &[Vec<Span>], body: &[usize], grid: &HeaderGrid) -> Vec<LeafColumns> {
    (0..grid.leaves.len()).map(|k| leaf_columns(lines, body, grid, k)).collect()
}

/// The sub-column of `cols` a word centred at `cx` falls in: cut halfway
/// across each gap between two sub-columns.
fn sub_column(cols: &LeafColumns, cx: f64) -> usize {
    cols.windows(2).take_while(|w| cx > 0.5 * (w[0].1 + w[1].0)).count()
}

/// A line's words in runs set with ordinary word spacing (a run breaks at a
/// gutter).
fn word_runs(line: &[Span]) -> Vec<Vec<WordTok>> {
    let gutter = min_gutter_for(line_size(line));
    let mut runs: Vec<Vec<WordTok>> = Vec::new();
    for w in line_words(line) {
        let joins = runs.last().and_then(|r| r.last()).is_some_and(|p| w.x0 - p.x1 < gutter);
        match runs.last_mut() {
            Some(run) if joins => run.push(w),
            _ => runs.push(vec![w]),
        }
    }
    runs
}

/// A word of running text: it holds a letter (values, signs such as an
/// en-dash minus, and markers such as `*` do not).
fn is_text_word(w: &WordTok) -> bool {
    w.text.chars().any(char::is_alphabetic)
}

/// Does a run cross a drawn column edge between two text words set at word
/// spacing? Then it is one cell running across columns (a series-break note, a
/// long label set into the value columns), not words of several cells. Values
/// set close together never count: wide values fused by a narrow gap are cells
/// of their own.
fn spans_columns(run: &[WordTok], grid: &HeaderGrid, size: f64) -> bool {
    run.windows(2).any(|p| {
        is_text_word(&p[0])
            && is_text_word(&p[1])
            && p[1].x0 - p[0].x1 <= MAX_WORD_GAP_EM * size
            && word_leaf(grid, &p[0]) != word_leaf(grid, &p[1])
    })
}

/// Does a line hold text running across drawn column edges?
pub(super) fn has_spanning_text(line: &[Span], grid: &HeaderGrid) -> bool {
    word_runs(line).iter().any(|r| spans_columns(r, grid, line_size(line)))
}

/// Does a line set a value apart from its row label (a value in another
/// header cell than the line's first word)?
pub(super) fn has_value_cell(line: &[Span], grid: &HeaderGrid) -> bool {
    let words = line_words(line);
    let Some(first) = words.first().map(|w| word_leaf(grid, w)) else { return false };
    words.iter().any(|w| is_value(&w.text) && word_leaf(grid, w) != first)
}

fn push_text(cell: &mut String, text: &str) {
    if !cell.is_empty() {
        cell.push(' ');
    }
    cell.push_str(text);
}

/// The start of every run of the body lines, per header cell.
fn run_starts(lines: &[Vec<Span>], body: &[usize], grid: &HeaderGrid) -> Vec<Vec<f64>> {
    let mut starts = vec![Vec::new(); grid.leaves.len()];
    for &i in body {
        for w in word_runs(&lines[i]).iter().filter_map(|r| r.first()) {
            starts[word_leaf(grid, w)].push(w.x0);
        }
    }
    starts
}

/// Does `w` start on its header cell's text edge: where the runs of at least
/// [`MIN_TEXT_EDGE_LINES`] body lines start?
fn on_text_edge(w: &WordTok, grid: &HeaderGrid, starts: &[Vec<f64>]) -> bool {
    starts[word_leaf(grid, w)].iter().filter(|&&x| (x - w.x0).abs() <= EDGE_TOL_PT).count() >= MIN_TEXT_EDGE_LINES
}

/// `run` cut before each word after its first that starts on its header
/// cell's text edge: a label running out closer than a word space to the next
/// column's text is a cell of its own, not text running across the column
/// edge. (A cut inside one header cell changes nothing: both parts land in
/// that cell.)
fn split_at_text_edges(run: Vec<WordTok>, grid: &HeaderGrid, starts: &[Vec<f64>]) -> Vec<Vec<WordTok>> {
    let mut out: Vec<Vec<WordTok>> = Vec::new();
    for w in run {
        let opens = !out.is_empty() && on_text_edge(&w, grid, starts);
        match out.last_mut() {
            Some(r) if !opens => r.push(w),
            _ => out.push(vec![w]),
        }
    }
    out
}

/// One body line as one output row. A run of text crossing column edges is
/// one cell in the first column it covers (the engine's colspan form).
fn line_row(
    line: &[Span],
    grid: &HeaderGrid,
    cols: &[LeafColumns],
    col_base: &[usize],
    ncols: usize,
    starts: &[Vec<f64>],
) -> Vec<String> {
    let mut row = vec![String::new(); ncols];
    let column = |w: &WordTok| {
        let leaf = word_leaf(grid, w);
        col_base[leaf] + sub_column(&cols[leaf], 0.5 * (w.x0 + w.x1))
    };
    let size = line_size(line);
    for run in word_runs(line).into_iter().flat_map(|r| split_at_text_edges(r, grid, starts)) {
        if spans_columns(&run, grid, size) {
            let text: Vec<&str> = run.iter().map(|w| w.text.as_str()).collect();
            push_text(&mut row[column(&run[0])], &text.join(" "));
        } else {
            for w in &run {
                push_text(&mut row[column(w)], &w.text);
            }
        }
    }
    row
}

/// Full-width row rules under the header, top to bottom: collinear pieces
/// merged, each covering at least [`MIN_RULE_COVER_FRAC`] of the grid width.
fn row_rule_ys(rules: &[(f64, f64, f64)], grid: &HeaderGrid) -> Vec<f64> {
    let mut pieces: Vec<(f64, f64, f64)> = rules
        .iter()
        .filter(|r| r.0 <= grid.bottom + EDGE_TOL_PT && r.2 > grid.x0 && r.1 < grid.x1)
        .map(|&(y, x0, x1)| (y, x0.max(grid.x0), x1.min(grid.x1)))
        .collect();
    pieces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut ys = Vec::new();
    let mut k = 0;
    while k < pieces.len() {
        let y = pieces[k].0;
        let mut same: Vec<(f64, f64)> = pieces[k..].iter().take_while(|p| (p.0 - y).abs() <= SAME_RULE_Y_PT).map(|p| (p.1, p.2)).collect();
        k += same.len();
        same.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let (mut covered, mut reach) = (0.0, f64::NEG_INFINITY);
        for (a, b) in same {
            let a = a.max(reach);
            if b > a {
                covered += b - a;
            }
            reach = reach.max(b);
        }
        if covered >= MIN_RULE_COVER_FRAC * (grid.x1 - grid.x0) {
            ys.push(y);
        }
    }
    ys
}

/// Do two or more of a band's lines put a value into the same column? Then
/// the band holds several rows (no rule between them), not one wrapped row.
fn rows_collide(rows: &[Vec<String>]) -> bool {
    let ncols = rows.first().map_or(0, |r| r.len());
    (0..ncols).any(|c| rows.iter().filter(|r| is_value(&r[c])).count() >= 2)
}

/// Body rows. Between two full-width row rules the lines are one row (a
/// wrapped label joins its values), unless two of them carry values in the
/// same column; an unruled body reads one row per line.
pub(super) fn body_rows(
    lines: &[Vec<Span>],
    body: &[usize],
    grid: &HeaderGrid,
    cols: &[LeafColumns],
    col_base: &[usize],
    ncols: usize,
    rules: &[(f64, f64, f64)],
) -> Vec<Vec<String>> {
    let ys = row_rule_ys(rules, grid);
    let starts = run_starts(lines, body, grid);
    let band_of = |i: usize| -> Option<usize> {
        if ys.len() < MIN_ROW_RULES {
            return None;
        }
        let y = baseline(&lines[i])?;
        ys.windows(2).position(|w| w[0] > y && y > w[1])
    };
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut k = 0;
    while k < body.len() {
        let band = band_of(body[k]);
        let mut n = 1;
        while band.is_some() && k + n < body.len() && band_of(body[k + n]) == band {
            n += 1;
        }
        let rows: Vec<Vec<String>> =
            body[k..k + n].iter().map(|&i| line_row(&lines[i], grid, cols, col_base, ncols, &starts)).collect();
        if rows.len() > 1 && !rows_collide(&rows) {
            let mut joined = vec![String::new(); ncols];
            for row in &rows {
                for (c, cell) in row.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
                    if !joined[c].is_empty() {
                        joined[c].push(' ');
                    }
                    joined[c].push_str(cell);
                }
            }
            out.push(joined);
        } else {
            out.extend(rows);
        }
        k += n;
    }
    out.retain(|r| r.iter().any(|c| !c.is_empty()));
    out
}
