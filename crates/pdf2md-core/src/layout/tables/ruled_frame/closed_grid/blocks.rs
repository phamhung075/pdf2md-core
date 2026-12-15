// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Boxes that each hold a text of their own: the cards of a slide, paragraphs
//! in frames. Their rules form a grid, but no cell says what another one is
//! about. A table has a header row or a label column of short cells. See
//! [`super`].

use super::cells::Piece;
use super::geometry::Grid;
use std::collections::BTreeMap;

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
    let mut cells: BTreeMap<(usize, usize), Vec<&Piece>> = BTreeMap::new();
    for p in pieces {
        cells.entry((p.row, p.col)).or_default().push(p);
    }
    // Cells and blocks of each row and of each column.
    let (mut rows, mut cols) = (BTreeMap::new(), BTreeMap::new());
    for (&(row, col), cell) in &cells {
        let block = usize::from(is_block(cell));
        for (n, blocks) in [rows.entry(row).or_insert((0usize, 0usize)), cols.entry(col).or_insert((0, 0))] {
            *n += 1;
            *blocks += block;
        }
    }
    !cells.is_empty() && rows.values().chain(cols.values()).all(|(n, blocks)| 2 * blocks > *n)
}
