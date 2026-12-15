// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The text of a closed grid: which words each cell holds, line by line. See
//! [`super`].

use super::geometry::{Cell, Grid};
use super::stacks::INNER_GUTTER_EM;
use super::{BODY_EM, CROSS_EM};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::footnote_marks::without_covered_blanks;
use crate::layout::tables::rulers::line_words;
use crate::layout::tables::value_marks::number_join;

/// Two runs on either side of a rule with less white space than this between
/// them are one word the rule cuts.
const WORD_JOIN_EM: f64 = 0.05;
/// Baselines this many em apart at most belong to one line.
const MAX_LEVEL_EM: f64 = 0.6;
/// Runs this many em apart are two cells' text, not words of one.
const GUTTER_EM: f64 = 1.5;
/// White space this wide inside a text may part two columns.
const COLUMN_GAP_EM: f64 = 1.0;
/// A label cell beside several rows labels each of them when it has at least
/// this many lines, every one on the baseline of a row of its own.
const MIN_ROW_LABELS: usize = 3;

/// One visual line's text in one cell: the row and column it is read into.
#[derive(Debug)]
pub(super) struct Piece {
    pub line: usize,
    /// The last visual line it was read from (a raised number is often a line
    /// of its own).
    pub last_line: usize,
    pub row: usize,
    pub col: usize,
    pub cell: usize,
    pub text: String,
    /// The text's extent, and that of the cell or column around it.
    pub x0: f64,
    pub x1: f64,
    pub left: f64,
    pub right: f64,
    pub size: f64,
    pub bold: bool,
    /// The baseline of its widest run (an exponent stands above it).
    pub y: f64,
    /// White space as wide as a column gutter lies inside the text.
    pub gap: bool,
}

pub(super) fn right_end(s: &Span) -> f64 {
    s.x + s.advance
}

/// One line's text in a cell; a number set off the baseline of a value's digits is
/// kept off them (`4^13`), and a blank laid under two touching glyphs parts no
/// word.
pub(super) fn joined(run: &[Span]) -> String {
    let mut run = without_covered_blanks(run);
    for i in 1..run.len() {
        if let Some(join) = number_join(&run[i - 1], &run[i]) {
            run[i].text.insert(0, join);
        }
    }
    line_words(&run).iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// The spans of `line` inside `grid`, grouped by the cell that encloses them,
/// or why they are not the text of a table's cells.
pub(super) fn line_cells(line: &[Span], grid: &Grid) -> Result<Vec<(usize, Vec<Span>)>, String> {
    let mut runs: Vec<(usize, Vec<Span>)> = Vec::new();
    for span in line.iter().filter(|s| !s.text.is_empty()) {
        let (x0, x1) = (span.x, right_end(span));
        let Some((r, c)) = grid.square_at(0.5 * (x0 + x1), span.y + BODY_EM * span.size) else {
            continue;
        };
        let cell = grid.cell_at(r, c);
        if !span.text.trim().is_empty() {
            let Some(Cell { col0, col1, rectangular: true, .. }) = cell.map(|k| grid.cells[k]) else {
                return Err(format!("{:?} lies in no closed rectangle", span.text));
            };
            let slack = CROSS_EM * span.size;
            let left = col0 > 0 && x0 < grid.xs[col0] - slack;
            let right = col1 + 1 < grid.ncols() && x1 > grid.xs[col1 + 1] + slack;
            if left || right {
                return Err(format!("{:?} crosses a column rule", span.text));
            }
        }
        let Some(cell) = cell else { continue };
        if let Some(p) = runs.last().filter(|(k, _)| *k != cell).and_then(|(_, run)| run.last()) {
            let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
            let touching = x0 - right_end(p) < WORD_JOIN_EM * span.size;
            if touching && letter(p.text.chars().last()) && letter(span.text.chars().next()) {
                return Err(format!("a rule cuts {:?}{:?}", p.text, span.text));
            }
        }
        match runs.iter_mut().find(|(k, _)| *k == cell) {
            Some((_, run)) => run.push(span.clone()),
            None => runs.push((cell, vec![span.clone()])),
        }
    }
    Ok(runs)
}

/// The runs of one line in a cell that stand a gutter apart, each with the
/// column it starts in.
pub(super) fn runs_by_column(run: &[Span], grid: &Grid, cell: &Cell) -> Vec<(usize, Vec<Span>)> {
    // Columns set without rules inside one drawn column stand closer, and
    // their headers are centred over them.
    if grid.drawn_col[cell.col0] == grid.drawn_col[cell.col1] {
        return runs_by_inner_column(run, grid, cell);
    }
    let mut out: Vec<(usize, Vec<Span>)> = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for span in run.iter().filter(|s| !s.text.trim().is_empty()) {
        let start = span.x + BODY_EM * span.size;
        let col = (cell.col0..=cell.col1).rev().find(|&c| start >= grid.xs[c]).unwrap_or(cell.col0);
        let apart = span.x - end > GUTTER_EM * span.size;
        match out.last_mut() {
            Some((c, part)) if !apart || *c == col => part.push(span.clone()),
            _ => out.push((col, vec![span.clone()])),
        }
        end = end.max(right_end(span));
    }
    out
}

/// [`runs_by_column`] for a cell whose columns have no rules between them.
fn runs_by_inner_column(run: &[Span], grid: &Grid, cell: &Cell) -> Vec<(usize, Vec<Span>)> {
    let mut parts: Vec<Vec<Span>> = Vec::new();
    for span in run.iter().filter(|s| !s.text.trim().is_empty()) {
        match parts.last_mut() {
            Some(part) if part.last().is_some_and(|p| span.x - right_end(p) < INNER_GUTTER_EM * span.size) => part.push(span.clone()),
            _ => parts.push(vec![span.clone()]),
        }
    }
    let column_of = |x: f64| (cell.col0..=cell.col1).rev().find(|&c| x >= grid.xs[c]).unwrap_or(cell.col0);
    let alone = parts.len() == 1;
    let mut out: Vec<(usize, Vec<Span>)> = Vec::new();
    for part in parts {
        let (x0, x1) = (part[0].x, part.iter().map(right_end).fold(0.0, f64::max));
        let col = column_of(if alone { x0 + BODY_EM * part[0].size } else { 0.5 * (x0 + x1) });
        match out.last_mut() {
            Some((c, own)) if *c >= col => own.extend(part),
            _ => out.push((col, part)),
        }
    }
    out
}

/// The spans one cell holds of the visual lines `first..=last`.
struct Run {
    first: usize,
    last: usize,
    cell: usize,
    spans: Vec<Span>,
}

/// Join the runs of one cell whose baselines lie closer than any two lines are
/// set and which stand side by side: an exponent raised so far that it was read
/// as a visual line of its own.
fn rejoin_raised(runs: &mut Vec<Run>) {
    let blank = |s: &Span| s.text.trim().is_empty();
    let mut out: Vec<Run> = Vec::new();
    for run in runs.drain(..) {
        if run.spans.iter().all(blank) {
            continue;
        }
        let beside = |other: &[Span]| {
            let apart = |a: &Span, b: &Span| {
                let slack = CROSS_EM * a.size.min(b.size);
                right_end(a) <= b.x + slack || right_end(b) <= a.x + slack
            };
            let inked = |s: &&Span| !blank(s);
            // Each read at its widest run: scripts stand off it on both sides.
            let body = |run: &[Span]| run.iter().filter(inked).max_by(|a, b| a.advance.total_cmp(&b.advance)).map_or((0.0, 0.0), |s| (s.y, s.size));
            let ((y0, size0), (y1, size1)) = (body(other), body(&run.spans));
            (y0 - y1).abs() <= MAX_LEVEL_EM * size0.max(size1) && other.iter().filter(inked).all(|a| run.spans.iter().filter(inked).all(|b| apart(a, b)))
        };
        match out.iter_mut().rev().find(|r| r.cell == run.cell).filter(|r| beside(&r.spans)) {
            Some(other) => {
                other.last = run.last;
                other.spans.extend(run.spans);
                other.spans.sort_by(|a, b| a.x.total_cmp(&b.x));
            }
            None => out.push(run),
        }
    }
    *runs = out;
}

/// Read the page's lines into the cells of `grid`, or say why they are not a
/// table's cells.
pub(super) fn read_cells(lines: &[Vec<Span>], grid: &Grid) -> Result<Vec<Piece>, String> {
    let mut runs: Vec<Run> = Vec::new();
    for (line, spans) in lines.iter().enumerate() {
        runs.extend(line_cells(spans, grid)?.into_iter().map(|(cell, spans)| Run { first: line, last: line, cell, spans }));
    }
    rejoin_raised(&mut runs);
    // A row drawn without its column rules still sets its text under the
    // columns, a gutter apart; a spanning cell without gutters is one text.
    let in_columns = |r: &&Run| runs_by_column(&r.spans, grid, &grid.cells[r.cell]).len() > 1;
    let columned: Vec<usize> = runs.iter().filter(in_columns).map(|r| r.cell).collect();
    let mut pieces = Vec::new();
    for Run { first: line, last: last_line, cell, spans: run } in runs {
        let Cell { row0: row, col0, col1, .. } = grid.cells[cell];
        let parted = columned.contains(&cell);
        let parts = if parted { runs_by_column(&run, grid, &grid.cells[cell]) } else { vec![(col0, run)] };
        for (col, part) in parts {
            let text = joined(&part);
            let inked = || part.iter().filter(|s| !s.text.trim().is_empty());
            if text.is_empty() {
                continue;
            }
            pieces.push(Piece {
                line,
                last_line,
                row,
                col,
                cell,
                text,
                x0: inked().map(|s| s.x).fold(f64::INFINITY, f64::min),
                x1: inked().map(right_end).fold(f64::NEG_INFINITY, f64::max),
                left: grid.xs[col],
                right: grid.xs[if parted { col } else { col1 } + 1],
                size: inked().map(|s| s.size).fold(0.0, f64::max),
                bold: inked().all(|s| s.is_bold),
                y: inked().max_by(|a, b| a.advance.total_cmp(&b.advance)).map_or(0.0, |s| s.y),
                gap: inked().zip(inked().skip(1)).any(|(a, b)| b.x - right_end(a) > COLUMN_GAP_EM * b.size),
            });
        }
    }
    label_each_row(grid, &mut pieces);
    Ok(pieces)
}

/// A tall cell whose every line stands on the baseline of another row beside
/// it is a column of row labels drawn without row rules: each line goes to its
/// own row. (The lines of one wrapped label run at their own pitch.)
fn label_each_row(grid: &Grid, pieces: &mut [Piece]) {
    for k in (0..grid.cells.len()).filter(|&k| grid.cells[k].row0 < grid.cells[k].row1) {
        let own: Vec<usize> = (0..pieces.len()).filter(|&i| pieces[i].cell == k).collect();
        let row_beside = |i: &usize| {
            let level = |p: &&Piece| p.line == pieces[*i].line && grid.cells[p.cell].row0 == grid.cells[p.cell].row1;
            pieces.iter().find(level).map(|p| p.row)
        };
        let Some(rows) = own.iter().map(row_beside).collect::<Option<Vec<usize>>>() else { continue };
        if rows.len() >= MIN_ROW_LABELS && rows.windows(2).all(|w| w[0] < w[1]) {
            for (i, row) in own.into_iter().zip(rows) {
                pieces[i].row = row;
            }
        }
    }
}

