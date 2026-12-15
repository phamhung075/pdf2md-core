// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Closed grids: a table whose every cell is bounded by drawn rules.
//!
//! Such a grid states its rows, columns and spanning cells exactly, so it
//! needs no evidence from the text: not an earlier hit of the word-gap scan
//! (which refuses rows of words only), not a minimum column count, and no
//! aligned words. Every word is read into the cell whose rules enclose it; the
//! lines of a wrapped cell stay together, and a spanning cell keeps its text
//! in its first row and column.
//!
//! What makes it a table is that the grid holds *all* the text inside it: text
//! in an area the rules leave open, or running across a column rule, means the
//! strokes are something else (the gridlines of a chart, a figure, a frame
//! around prose). And the grid must hold the *whole* table: a boxed header over
//! a body without rules, or a ruled block inside a wider table, is left to the
//! passes that read the text around it.
//!
//! A drawn cell can hold more than one cell of the table: the item lines of an
//! invoice in one tall row, columns set without rules. [`stacks`] parts them.
//!
//! The page's closed grids are also known before its lines are taken apart
//! ([`closed_table_areas`]): their rules are no plot ink beside a stack of row
//! numbers, and no column gutter runs through them.

mod blocks;
mod cells;
mod geometry;
mod stacks;

use std::collections::BTreeSet;

use self::blocks::{cells_are_blocks, drop_text_blocks};
use self::cells::{joined, read_cells, right_end, runs_by_column, Piece};
use self::geometry::{drawn_grids, Cell, Grid};
pub(crate) use self::geometry::TableArea;
use self::stacks::{split_records, with_inner_columns};
use super::rows::{build_row, cell_is_value, populated};
use super::{line_size, t, EDGE_EPS_PT};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{line_words, TableHit};
use crate::models::{BoundingBox, CELL_LINE_BREAK_PENDING};

/// A table has text in at least this many columns ...
const MIN_TEXT_COLS: usize = 2;
/// ... and this many rows ...
const MIN_TEXT_ROWS: usize = 3;
/// ... of which this many have text in two cells.
const MIN_TABULAR_ROWS: usize = 2;
/// A glyph's body sits this many em above its baseline.
const BODY_EM: f64 = 0.3;
/// Text reaching this many em past a rule crosses it (advance widths and
/// tight cells overlap a stroke by less).
const CROSS_EM: f64 = 0.5;
/// More lines than this per cell, on average, and the rules lay out a page of
/// reading columns.
const MAX_MEAN_CELL_LINES: f64 = 8.0;
/// ... unless the lines are records, which then have at most this many lines
/// per cell.
const MAX_MEAN_RECORD_LINES: f64 = 2.0;
/// The table goes on below its grid when the next line starts within this many
/// em of the grid's bottom rule and reads as a row of its columns.
const BODY_BELOW_EM: f64 = 2.5;
/// The body starts at most this many lines below its boxed header.
const MAX_LINES_TO_BODY: usize = 3;
/// A highlight starts this many points inside the box around it, ...
const MIN_HIGHLIGHT_INSET_PT: f64 = 3.0;
/// ... its text at most this many em after it.
const HIGHLIGHT_PADDING_EM: f64 = 0.1;
/// Lines with text of one hit beside the grid that make the grid a block
/// inside a wider table.
const MIN_LINES_BESIDE: usize = 2;
/// A column without text narrower than this is the gap of a double rule.
const MIN_EMPTY_PT: f64 = 8.0;
/// A column without text is the table's own when at least this many cells
/// start in it.
const MIN_EMPTY_COL_CELLS: usize = 2;

/// Does the table run on below the grid's last rule? A line right under it
/// then reads as one more row of its columns (the grid is the boxed header, or
/// the ruled part, of a longer table): the next line, or a row of values after
/// a section title.
fn runs_on_below(lines: &[Vec<Span>], grid: &Grid) -> bool {
    let inside = |s: &Span| s.x < grid.xs[grid.ncols()] && right_end(s) > grid.xs[0] && !s.text.trim().is_empty();
    let below = |l: &&Vec<Span>| l.iter().any(|s| s.y + BODY_EM * s.size < grid.ys[grid.nrows()] && inside(s));
    let mut edge = grid.ys[grid.nrows()];
    for (k, l) in lines.iter().filter(below).take(MAX_LINES_TO_BODY).enumerate() {
        let size = line_size(l);
        if edge - l[0].y > BODY_BELOW_EM * size {
            break;
        }
        edge = l[0].y;
        let row = build_row(&line_words(l), size, &grid.xs);
        if populated(&row) >= MIN_TEXT_COLS && (k == 0 || row.iter().skip(1).any(|c| cell_is_value(c))) {
            return true;
        }
    }
    false
}

/// The row a line above the grid reads as: text over at least two of the
/// grid's columns, none of it running across a column line.
fn header_row(line: &[Span], grid: &Grid) -> Option<Vec<String>> {
    let whole = Cell { row0: 0, row1: 0, col0: 0, col1: grid.ncols() - 1, rectangular: true };
    let mut row = vec![String::new(); grid.ncols()];
    for (col, run) in runs_by_column(line, grid, &whole) {
        let (first, last) = (run.first()?, run.last()?);
        if first.x < grid.xs[0] - first.size || right_end(last) > grid.xs[col + 1] + CROSS_EM * last.size || !row[col].is_empty() {
            return None;
        }
        row[col] = joined(&run);
    }
    (populated(&row) >= MIN_TEXT_COLS).then_some(row)
}

/// Does `hit` hold text beside the grid on the grid's own lines?
fn continues_beside(lines: &[Vec<Span>], table: &TableHit, hit: &TableHit) -> bool {
    let beside = |s: &Span| {
        let x = 0.5 * (s.x + right_end(s));
        !s.text.trim().is_empty()
            && (hit.bbox.x0..=hit.bbox.x1).contains(&x)
            && !(table.bbox.x0..=table.bbox.x1).contains(&x)
    };
    let (from, to) = (hit.start.max(table.start), hit.end.min(table.end));
    from <= to && lines[from..=to].iter().filter(|l| l.iter().any(beside)).count() >= MIN_LINES_BESIDE
}

/// Build the table drawn by `grid`, or say why it is none.
fn build(lines: &[Vec<Span>], grid: &Grid) -> Result<TableHit, String> {
    let mut pieces = read_cells(lines, grid)?;
    drop_text_blocks(grid, &mut pieces);
    let (Some(start), Some(end)) = (pieces.iter().map(|p| p.line).min(), pieces.iter().map(|p| p.last_line).max()) else {
        return Err("no text".to_string());
    };
    let per_cell = |pieces: &[Piece]| pieces.len() as f64 / pieces.iter().map(|p| (p.row, p.col)).collect::<BTreeSet<_>>().len() as f64;
    let drawn = per_cell(&pieces);
    let nrows = split_records(grid, &mut pieces)?;
    let split = per_cell(&pieces);
    if split > MAX_MEAN_CELL_LINES || (drawn > MAX_MEAN_CELL_LINES && split > MAX_MEAN_RECORD_LINES) {
        return Err(format!("{drawn:.0} lines to a cell"));
    }
    let mut rows = vec![vec![String::new(); grid.ncols()]; nrows];
    for p in &pieces {
        let cell = &mut rows[p.row][p.col];
        if !cell.is_empty() {
            cell.push(CELL_LINE_BREAK_PENDING);
        }
        cell.push_str(&p.text);
    }
    let distinct = |at: &dyn Fn(&Piece) -> (usize, usize)| pieces.iter().map(at).collect::<BTreeSet<_>>();
    // Columns set without rules are no evidence of a drawn table.
    let text_cols = distinct(&|p| (0, grid.drawn_col[p.col])).len();
    let text_rows = distinct(&|p| (0, p.row)).len();
    let filled = distinct(&|p| (p.row, grid.drawn_col[p.col]));
    let tabular = (0..nrows).filter(|&r| filled.iter().filter(|(row, _)| *row == r).count() > 1).count();
    if text_cols < MIN_TEXT_COLS || text_rows < MIN_TEXT_ROWS || tabular < MIN_TABULAR_ROWS {
        return Err(format!("text in {text_cols} columns, {text_rows} rows, {tabular} tabular"));
    }
    if cells_are_blocks(&pieces) {
        return Err("every cell is a block of its own".to_string());
    }
    if runs_on_below(lines, grid) {
        return Err("the table runs on below the grid".to_string());
    }
    // A column without text stays when the table draws it: wide enough for a
    // cell, and ruled off in more than one row (a lone box around one cell's
    // text is no column).
    let ruled_off = |c: usize| grid.cells.iter().filter(|k| k.col0 == c).count() >= MIN_EMPTY_COL_CELLS;
    let drawn = |c: usize| grid.xs[c + 1] - grid.xs[c] >= MIN_EMPTY_PT && ruled_off(c);
    let keep: Vec<bool> = (0..grid.ncols()).map(|c| drawn(c) || rows.iter().any(|r| !r[c].is_empty())).collect();
    for row in &mut rows {
        let mut c = keep.iter();
        row.retain(|_| *c.next().unwrap_or(&true));
    }
    rows.retain(|r| populated(r) > 0);
    let ys = lines[start..=end].iter().flatten().map(|s| s.y);
    let (y0, y1) = (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max));
    Ok(TableHit { start, end, rows, bbox: BoundingBox::new(grid.xs[0], y0, grid.xs[grid.ncols()], y1) })
}

/// The closed grids on the page that hold a table, read from all its `lines`.
pub(crate) fn closed_table_areas(
    lines: &[Vec<Span>],
    vertical_rules: &[(f64, f64, f64)],
    horizontal_rules: &[(f64, f64, f64)],
    cell_rects: &[(f64, f64, f64, f64)],
) -> Vec<TableArea> {
    let boxes = without_highlights(lines, cell_rects);
    let grids = drawn_grids(horizontal_rules, vertical_rules, &boxes);
    let mut grids: Vec<Grid> = grids.into_iter().map(|g| with_inner_columns(lines, g)).collect();
    grids.retain(|grid| {
        let table = build(lines, grid);
        t(|| format!("closed grid {}x{} at {:.0?}: {:?}", grid.nrows(), grid.ncols(), (grid.xs[0], grid.ys[0]), table.as_ref().map(|h| h.rows.len())));
        table.is_ok()
    });
    grids.into_iter().map(|grid| TableArea { grid }).collect()
}

/// Boxes painted behind text inside a larger box are highlights, not cells: a
/// highlight starts with its text, a cell has padding before it.
fn without_highlights(lines: &[Vec<Span>], boxes: &[(f64, f64, f64, f64)]) -> Vec<(f64, f64, f64, f64)> {
    let inset = |a: &(f64, f64, f64, f64), b: &(f64, f64, f64, f64)| {
        a.0 > b.0 + MIN_HIGHLIGHT_INSET_PT && a.2 < b.2 && a.1 >= b.1 - 1.0 && a.3 <= b.3 + 1.0
    };
    let hugs = |b: &(f64, f64, f64, f64)| {
        let within = |s: &&Span| (b.1..=b.3).contains(&(s.y + BODY_EM * s.size)) && (b.0 - s.size..=b.2).contains(&s.x);
        let first = lines.iter().flatten().filter(within).filter(|s| !s.text.trim().is_empty()).min_by(|a, b| a.x.total_cmp(&b.x));
        first.is_some_and(|s| (s.x - b.0).abs() <= HIGHLIGHT_PADDING_EM * s.size)
    };
    let inside = |b: &(f64, f64, f64, f64)| boxes.iter().any(|c| inset(b, c));
    // Both must hold; the one with less to read goes first.
    let text_first = lines.iter().map(Vec::len).sum::<usize>() < boxes.len();
    let highlight = |b: &(f64, f64, f64, f64)| if text_first { hugs(b) && inside(b) } else { inside(b) && hugs(b) };
    boxes.iter().filter(|b| !highlight(b)).copied().collect()
}

/// Read every closed grid of the page ([`closed_table_areas`]) standing in
/// `lines` cell by cell; a grid table replaces the hits it overlaps.
pub(crate) fn apply_closed_grid_model(lines: &[Vec<Span>], mut hits: Vec<TableHit>, areas: &[TableArea]) -> Vec<TableHit> {
    for TableArea { grid } in areas {
        let shape = format!("closed grid {}x{}", grid.nrows(), grid.ncols());
        let Ok(mut table) = build(lines, grid) else { continue };
        let overlaps = |h: &TableHit| {
            let x = h.bbox.x0 < table.bbox.x1 - EDGE_EPS_PT && h.bbox.x1 > table.bbox.x0 + EDGE_EPS_PT;
            x && h.start <= table.end && h.end >= table.start
        };
        if hits.iter().any(|h| overlaps(h) && continues_beside(lines, &table, h)) {
            t(|| format!("{shape}: a block inside a wider table"));
            continue;
        }
        // A header set above the first rule (on a shade, say), which the pass
        // that found the table has read, is the grid's first row.
        let above = hits.iter().filter(|h| overlaps(h)).map(|h| h.start).min().unwrap_or(table.start);
        let heads: Vec<Vec<String>> = (above..table.start).rev().map_while(|i| header_row(&lines[i], grid)).collect();
        if heads.len() > 1 {
            t(|| format!("{shape}: several header lines above the grid"));
            continue;
        }
        t(|| format!("{shape}: table on lines {}..{}", table.start, table.end));
        hits.retain(|h| !overlaps(h));
        if let Some(head) = heads.into_iter().next().filter(|h| h.len() == table.rows[0].len()) {
            table.start -= 1;
            table.bbox.y1 = table.bbox.y1.max(lines[table.start][0].y);
            table.rows.insert(0, head);
        }
        hits.push(table);
    }
    hits.sort_by_key(|h| h.start);
    hits
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
