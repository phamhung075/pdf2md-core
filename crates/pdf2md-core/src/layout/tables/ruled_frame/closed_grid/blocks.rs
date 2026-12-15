// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Boxes that each hold a text of their own: the cards of a slide, paragraphs
//! in frames. Their rules form a grid, but no cell says what another one is
//! about. A table has a header row or a label column of short cells. See
//! [`super`].

use super::cells::Piece;
use super::geometry::Grid;

/// A heading is at least this many times the size of the text under it.
const MIN_HEADING_RATIO: f64 = 1.1;
/// A paragraph has at least this many lines ...
const MIN_PROSE_LINES: usize = 3;
/// ... of this many words on average.
const MIN_WORDS_PER_LINE: usize = 4;

/// Is the text of one cell (its lines, top to bottom) a block of its own: a
/// heading over smaller or lighter text, or a paragraph?
fn is_block(cell: &[&Piece]) -> bool {
    let [head, body @ ..] = cell else { return false };
    if body.is_empty() {
        return false;
    }
    let under = |p: &&Piece| head.size >= MIN_HEADING_RATIO * p.size || (head.bold && !p.bold);
    let words: usize = cell.iter().map(|p| p.text.split_whitespace().count()).sum();
    body.iter().all(under) || (cell.len() >= MIN_PROSE_LINES && words >= MIN_WORDS_PER_LINE * cell.len())
}

/// Leave out the text of a first or last drawn row that is one block over the
/// whole width: the description boxed under a form's fields, no row of it.
pub(super) fn drop_text_blocks(grid: &Grid, pieces: &mut Vec<Piece>) {
    for end in [false, true] {
        let rows = pieces.iter().map(|p| p.row);
        let Some(row) = (if end { rows.max() } else { rows.min() }) else { return };
        let own: Vec<&Piece> = pieces.iter().filter(|p| p.row == row).collect();
        let cell = grid.cells[own[0].cell];
        if own.iter().all(|p| p.cell == own[0].cell) && (cell.col0, cell.col1 + 1) == (0, grid.ncols()) && is_block(&own) {
            pieces.retain(|p| p.row != row);
        }
    }
}

/// Are the cells of `pieces` blocks: most of them in every row and in every
/// column?
pub(super) fn cells_are_blocks(pieces: &[Piece]) -> bool {
    let mut at: Vec<(usize, usize)> = pieces.iter().map(|p| (p.row, p.col)).collect();
    at.sort_unstable();
    at.dedup();
    let cells: Vec<((usize, usize), bool)> = at
        .into_iter()
        .map(|rc| (rc, is_block(&pieces.iter().filter(|p| (p.row, p.col) == rc).collect::<Vec<_>>())))
        .collect();
    let mostly = |of: &dyn Fn(&(usize, usize)) -> bool| {
        let own = cells.iter().filter(|(rc, _)| of(rc));
        2 * own.clone().filter(|(_, block)| *block).count() > own.count()
    };
    !cells.is_empty() && cells.iter().all(|&((r, c), _)| mostly(&|rc| rc.0 == r) && mostly(&|rc| rc.1 == c))
}
