// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Drawn header grids: a table whose header is a row of shaded (or boxed)
//! cells while its body is plain text (annual-report and statistical-release
//! style).
//!
//! The header cells state the table's columns exactly, and their nesting
//! states the header levels: a cell spanning several cells below it is a
//! group label ("Percent change" over "2023–24 | 2022–23"), a cell running the
//! full header height is a single label vertically centred over every level.
//! The word-gap passes cannot see either. Centred labels interleave the header
//! lines (`Percent change` / `Service 2024 2023 2022` / `2023–24 2022–23`), so
//! no header line lines up with the body and the whole header is left above
//! the table as loose text; and wide right-aligned values set close to their
//! neighbours fuse into one cell.
//!
//! This pass rebuilds such a table from its drawn header: columns from the
//! bottom-level cells (split further where the body holds two value columns
//! under one cell), one header row per group level in the engine's colspan
//! form (label in the first spanned column, the others empty), then the
//! bottom-level labels, then the body lines the generic passes found below
//! the header, re-cut on the drawn column edges.

use super::footnote_marks::{is_raised_mark, with_mark, PlacedWord};
use super::header_grid_body::{body_rows, columns, has_spanning_text, has_value_cell};
use super::rule_bands::is_value;
use super::rulers::{line_words, TableHit, WordTok};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

/// A drawn cell: `x0`, `y0`, `x1`, `y1` (PDF y-up).
pub type CellRect = (f64, f64, f64, f64);

/// Edges closer than this are the same edge (abutting cells, aligned levels).
pub(super) const EDGE_TOL_PT: f64 = 1.5;
/// A drawn cell lower than this is a rule, not a header cell.
const MIN_CELL_HEIGHT_PT: f64 = 6.0;
/// A header grid has at least this many bottom-level cells.
const MIN_LEAVES: usize = 2;
/// At most this many label-only lines sit between the header and the first
/// line of the table the generic passes found.
const MAX_LEAD_LINES: usize = 2;
/// A rebuilt table has at least this many body lines.
const MIN_BODY_LINES: usize = 2;
/// Words may overhang the grid's outer edges by this many em (a raised
/// footnote marker, a sign set into the margin).
const OVERHANG_EM: f64 = 1.0;
/// A word's vertical reference point sits this fraction of its font size
/// above its baseline (inside the cell for any baseline placement).
const WORD_MIDLINE_EM: f64 = 0.3;

/// One drawn header: its bottom-level cells left to right, and the group
/// cells above them.
#[derive(Debug, Clone)]
pub(super) struct HeaderGrid {
    pub leaves: Vec<CellRect>,
    pub groups: Vec<CellRect>,
    pub bottom: f64,
    pub top: f64,
    pub x0: f64,
    pub x1: f64,
}

impl HeaderGrid {
    /// Leaves a group cell spans, by edge alignment.
    fn spanned_leaves(&self, g: &CellRect) -> Option<(usize, usize)> {
        let first = self.leaves.iter().position(|l| (l.0 - g.0).abs() <= EDGE_TOL_PT)?;
        let last = self.leaves.iter().position(|l| (l.2 - g.2).abs() <= EDGE_TOL_PT)?;
        (first <= last).then_some((first, last))
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= EDGE_TOL_PT
}

fn x_overlaps(a: &CellRect, x0: f64, x1: f64) -> bool {
    a.2 > x0 + EDGE_TOL_PT && a.0 < x1 - EDGE_TOL_PT
}

/// Maximal runs of abutting cells sharing the bottom `b`, left to right.
fn leaf_runs(rects: &[CellRect], b: f64) -> Vec<Vec<CellRect>> {
    let mut at: Vec<CellRect> = rects.iter().filter(|r| near(r.1, b)).copied().collect();
    at.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut runs: Vec<Vec<CellRect>> = Vec::new();
    for r in at {
        match runs.last_mut() {
            Some(run) if near(run.last().map_or(f64::NAN, |l| l.2), r.0) => run.push(r),
            _ => runs.push(vec![r]),
        }
    }
    runs.retain(|run| run.len() >= MIN_LEAVES);
    runs
}

/// The grid a run of bottom-level cells heads, or `None` when the cells above
/// it do not nest on its edges, or when cells continue directly below it (a
/// fully boxed grid, which the ruled-frame model owns).
fn grid_of(rects: &[CellRect], run: Vec<CellRect>) -> Option<HeaderGrid> {
    let bottom = run[0].1;
    let top = run.iter().map(|r| r.3).fold(f64::NEG_INFINITY, f64::max);
    let (x0, x1) = (run[0].0, run[run.len() - 1].2);
    if rects.iter().any(|r| near(r.3, bottom) && x_overlaps(r, x0, x1)) {
        return None;
    }
    let groups: Vec<CellRect> = rects
        .iter()
        .filter(|r| r.1 > bottom + EDGE_TOL_PT && r.3 <= top + EDGE_TOL_PT && r.0 >= x0 - EDGE_TOL_PT && r.2 <= x1 + EDGE_TOL_PT)
        .copied()
        .collect();
    let grid = HeaderGrid { leaves: run, groups, bottom, top, x0, x1 };
    for g in &grid.groups {
        let (a, b) = grid.spanned_leaves(g)?;
        if grid.leaves[a..=b].iter().any(|l| l.3 > g.1 + EDGE_TOL_PT) {
            return None;
        }
    }
    Some(grid)
}

/// Every drawn header grid on the page, top to bottom.
pub(super) fn find_grids(cell_rects: &[CellRect]) -> Vec<HeaderGrid> {
    let mut rects: Vec<CellRect> = Vec::new();
    for r in cell_rects.iter().filter(|r| r.3 - r.1 >= MIN_CELL_HEIGHT_PT) {
        if !rects.iter().any(|q| near(q.0, r.0) && near(q.1, r.1) && near(q.2, r.2) && near(q.3, r.3)) {
            rects.push(*r);
        }
    }
    let mut bottoms: Vec<f64> = rects.iter().map(|r| r.1).collect();
    bottoms.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    bottoms.dedup_by(|a, b| near(*a, *b));
    bottoms
        .into_iter()
        .flat_map(|b| leaf_runs(&rects, b))
        .filter_map(|run| grid_of(&rects, run))
        .collect()
}

/// Baseline of a visual line: the `y` of its largest-size span.
pub(super) fn baseline(line: &[Span]) -> Option<f64> {
    line.iter()
        .filter(|s| !s.text.trim().is_empty())
        .max_by(|a, b| a.size.partial_cmp(&b.size).unwrap_or(std::cmp::Ordering::Equal))
        .map(|s| s.y)
}

/// Largest font size on a visual line.
pub(super) fn line_size(line: &[Span]) -> f64 {
    line.iter().map(|s| s.size).fold(0.0, f64::max).max(0.1)
}

/// Does every word of the line lie within the grid's x-range?
fn inside_grid(line: &[Span], grid: &HeaderGrid) -> bool {
    let slack = OVERHANG_EM * line_size(line);
    line_words(line).iter().all(|w| w.x0 >= grid.x0 - slack && w.x1 <= grid.x1 + slack)
}

/// The smallest drawn cell holding a word's reference point.
fn cell_of<'a>(cells: &'a [CellRect], w: &WordTok, y: f64) -> Option<&'a CellRect> {
    let cx = 0.5 * (w.x0 + w.x1);
    cells
        .iter()
        .filter(|c| c.0 - EDGE_TOL_PT <= cx && cx <= c.2 + EDGE_TOL_PT && c.1 - EDGE_TOL_PT <= y && y <= c.3 + EDGE_TOL_PT)
        .min_by(|a, b| ((a.2 - a.0) * (a.3 - a.1)).partial_cmp(&((b.2 - b.0) * (b.3 - b.1))).unwrap_or(std::cmp::Ordering::Equal))
}

/// Baseline and font size of a word's own largest span (a raised marker
/// shares a visual line with labels set larger and lower).
fn word_metrics(line: &[Span], w: &WordTok) -> Option<(f64, f64)> {
    line.iter()
        .filter(|s| !s.text.trim().is_empty() && s.x >= w.x0 - EDGE_TOL_PT && s.x < w.x1)
        .max_by(|a, b| a.size.partial_cmp(&b.size).unwrap_or(std::cmp::Ordering::Equal))
        .map(|s| (s.y, s.size))
}

/// One header cell's text: its words top to bottom, left to right, with a
/// raised footnote marker attached to the word it annotates (see
/// [`is_raised_mark`]) rather than read as a line of its own above it.
fn cell_text(words: &[(WordTok, f64, f64)], math: bool) -> String {
    fn placed(e: &(WordTok, f64, f64)) -> PlacedWord<'_> {
        PlacedWord { text: &e.0.text, x0: e.0.x0, x1: e.0.x1, y: e.1, size: e.2 }
    }
    let mut texts: Vec<Option<String>> = words.iter().map(|(w, _, _)| Some(w.text.clone())).collect();
    for (m, mark) in words.iter().enumerate() {
        let base = (0..words.len()).find(|&b| b != m && texts[b].is_some() && is_raised_mark(&placed(mark), &placed(&words[b])));
        if let Some(b) = base {
            texts[b] = texts[b].take().map(|t| with_mark(&t, &mark.0.text, math));
            texts[m] = None;
        }
    }
    let mut order: Vec<usize> = (0..words.len()).filter(|&k| texts[k].is_some()).collect();
    order.sort_by(|&a, &b| words[b].1.partial_cmp(&words[a].1).unwrap_or(std::cmp::Ordering::Equal).then(words[a].0.x0.partial_cmp(&words[b].0.x0).unwrap_or(std::cmp::Ordering::Equal)));
    order.into_iter().filter_map(|k| texts[k].take()).collect::<Vec<_>>().join(" ")
}

/// Header rows: one per group level (top first), then the bottom-level
/// labels. `col_base[k]` is leaf `k`'s first output column.
fn header_rows(lines: &[Vec<Span>], header: &[usize], grid: &HeaderGrid, col_base: &[usize], ncols: usize, math: bool) -> Vec<Vec<String>> {
    let cells: Vec<CellRect> = grid.leaves.iter().chain(&grid.groups).copied().collect();
    let mut words: Vec<Vec<(WordTok, f64, f64)>> = vec![Vec::new(); cells.len()];
    for &i in header {
        let line = &lines[i];
        let Some(y) = baseline(line) else { continue };
        let size = line_size(line);
        for w in line_words(line) {
            let Some(c) = cell_of(&cells, &w, y + WORD_MIDLINE_EM * size) else { continue };
            let k = cells.iter().position(|x| x == c).unwrap_or(0);
            let (wy, wsize) = word_metrics(line, &w).unwrap_or((y, size));
            words[k].push((w, wy, wsize));
        }
    }
    let text: Vec<String> = words.iter().map(|w| cell_text(w, math)).collect();
    let mut levels: Vec<f64> = grid.groups.iter().map(|g| g.1).collect();
    levels.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    levels.dedup_by(|a, b| near(*a, *b));
    let mut rows = Vec::new();
    for level in levels {
        let mut row = vec![String::new(); ncols];
        for (k, g) in grid.groups.iter().enumerate().filter(|(_, g)| near(g.1, level)) {
            if let Some((first, _)) = grid.spanned_leaves(g) {
                row[col_base[first]] = text[grid.leaves.len() + k].clone();
            }
        }
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    let mut leaf_row = vec![String::new(); ncols];
    for k in 0..grid.leaves.len() {
        leaf_row[col_base[k]] = text[k].clone();
    }
    if leaf_row.iter().any(|c| !c.is_empty()) {
        rows.push(leaf_row);
    }
    rows
}

/// Lines whose baseline lies inside the header band, as a contiguous index
/// range, or `None` when the band holds no line or a line reaching outside the
/// grid, or when other lines interleave with it.
fn header_lines(lines: &[Vec<Span>], grid: &HeaderGrid) -> Option<Vec<usize>> {
    let in_band = |l: &Vec<Span>| baseline(l).is_some_and(|y| y > grid.bottom && y < grid.top);
    let idx: Vec<usize> = (0..lines.len()).filter(|&i| in_band(&lines[i])).collect();
    let (&first, &last) = (idx.first()?, idx.last()?);
    let contiguous = idx.len() == last - first + 1;
    (contiguous && idx.iter().all(|&i| inside_grid(&lines[i], grid))).then_some(idx)
}

fn hit_overlaps_grid(h: &TableHit, grid: &HeaderGrid) -> bool {
    let b = &h.bbox;
    b.x1 <= b.x0 || (b.x1 > grid.x0 && b.x0 < grid.x1)
}

/// A line that may sit between two parts of one table body: inside the grid
/// and holding no value (a section label the generic passes left out).
fn is_label_line(line: &[Span], grid: &HeaderGrid) -> bool {
    inside_grid(line, grid) && line_words(line).iter().all(|w| !is_value(&w.text))
}

/// Do a later hit's lines read as more of the body: values set apart from
/// their labels, and no text running across the drawn columns? Notes under
/// the table (marker plus prose) do not.
fn continues_body(lines: &[Vec<Span>], h: &TableHit, grid: &HeaderGrid) -> bool {
    let own = &lines[h.start..=h.end.min(lines.len().saturating_sub(1))];
    own.iter().any(|l| has_value_cell(l, grid)) && !own.iter().any(|l| has_spanning_text(l, grid))
}

/// The last body line: the end of the hits the generic passes found directly
/// under the header, chained while they abut or are separated by at most
/// [`MAX_LEAD_LINES`] label lines, and read as body (see [`continues_body`]).
/// `None` when no hit starts within [`MAX_LEAD_LINES`] of the header or one
/// reaches above it.
fn body_end(lines: &[Vec<Span>], hits: &[TableHit], grid: &HeaderGrid, first: usize, last: usize) -> Option<usize> {
    let ours: Vec<&TableHit> = hits.iter().filter(|h| hit_overlaps_grid(h, grid)).collect();
    let seeds: Vec<&&TableHit> = ours.iter().filter(|h| h.end >= first && h.start <= last + 1 + MAX_LEAD_LINES).collect();
    if seeds.is_empty() || seeds.iter().any(|h| h.start < first) {
        return None;
    }
    let mut end = seeds.iter().map(|h| h.end).max()?;
    let mut sorted = ours.clone();
    sorted.sort_by_key(|h| h.start);
    for h in sorted {
        // A table wholly above the header, or one past a gap below the body
        // that is not a short run of label lines, is another table.
        let joins = h.start <= end + 1
            || (h.start - end - 1 <= MAX_LEAD_LINES && (end + 1..h.start).all(|i| is_label_line(&lines[i], grid)));
        let seed = h.start <= last + 1 + MAX_LEAD_LINES;
        if h.end < first || !joins || (!seed && !continues_body(lines, h, grid)) {
            continue;
        }
        if h.start < first {
            return None;
        }
        end = end.max(h.end);
    }
    Some(end)
}

/// The table one drawn header grid heads, or `None` when the page does not
/// hold one there (see [`header_lines`] and [`body_end`]).
fn rebuild(lines: &[Vec<Span>], hits: &[TableHit], grid: &HeaderGrid, rules: &[(f64, f64, f64)], math: bool) -> Option<TableHit> {
    let header = header_lines(lines, grid)?;
    let (first, last) = (header[0], header[header.len() - 1]);
    let end = body_end(lines, hits, grid, first, last)?;
    let body: Vec<usize> = (last + 1..=end).collect();
    if body.len() < MIN_BODY_LINES
        || !body.iter().all(|&i| inside_grid(&lines[i], grid) && baseline(&lines[i]).is_some_and(|y| y < grid.bottom))
    {
        return None;
    }
    let cols = columns(lines, &body, grid);
    let ncols = cols.iter().map(|c| c.len()).sum();
    let mut col_base = Vec::with_capacity(cols.len());
    let mut acc = 0;
    for c in &cols {
        col_base.push(acc);
        acc += c.len();
    }
    let mut rows = header_rows(lines, &header, grid, &col_base, ncols, math);
    rows.extend(body_rows(lines, &body, grid, &cols, &col_base, ncols, rules));
    let bottom = baseline(&lines[end]).unwrap_or(grid.bottom) - line_size(&lines[end]);
    Some(TableHit { start: first, end, rows, bbox: BoundingBox::new(grid.x0, bottom, grid.x1, grid.top) })
}

/// Rebuild every table headed by a drawn header grid (see the module docs).
/// The hits the generic passes found inside the rebuilt region are replaced.
/// `math` renders a header label's footnote marker as inline LaTeX, as the
/// cell footnote pass does for body labels.
pub fn apply_header_grid_model(
    lines: &[Vec<Span>],
    mut hits: Vec<TableHit>,
    cell_rects: &[CellRect],
    rules: &[(f64, f64, f64)],
    math: bool,
) -> Vec<TableHit> {
    for grid in find_grids(cell_rects) {
        let Some(table) = rebuild(lines, &hits, &grid, rules, math) else { continue };
        hits.retain(|h| !(h.start <= table.end && table.start <= h.end && hit_overlaps_grid(h, &grid)));
        hits.push(table);
    }
    hits.sort_by_key(|h| h.start);
    hits
}

#[cfg(test)]
#[path = "header_grid_tests.rs"]
mod tests;
