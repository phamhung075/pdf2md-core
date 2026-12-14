// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Cells of a visual line, figures, and the column grid of a wrapped-stub
//! table (see [`super::wrapped_stub`]).

use super::header_rows::line_font_size;
use super::rulers::line_words;
use crate::layout::glyph_stream::Span;
use crate::models::NO_DATA_MARKS;

/// Words further apart than this many em are separate cells.
const CELL_GAP_EM: f64 = 0.6;
/// Punctuation a figure may carry: separators, sign, brackets, percent.
const FIGURE_PUNCTUATION: &str = ",.%()+-–\u{2212}";
/// Digits in a thousands group set off by a space (`1 022`, `1 480,27`).
const THOUSANDS_GROUP_DIGITS: usize = 3;

/// A vulgar fraction glyph (`¼ ½ ¾`, `⅓ ... ⅞`).
fn is_fraction(c: char) -> bool {
    matches!(c, '\u{bc}'..='\u{be}' | '\u{2150}'..='\u{215e}')
}

/// One number: digits or vulgar fractions with sign, separators, brackets
/// or percent.
fn is_number(piece: &str) -> bool {
    piece.chars().any(|c| c.is_ascii_digit() || is_fraction(c))
        && piece.chars().all(|c| c.is_ascii_digit() || is_fraction(c) || FIGURE_PUNCTUATION.contains(c))
}

/// A number's next thousands group after a space (`022`, `480,27`).
fn is_thousands_group(piece: &str) -> bool {
    let group = piece.split(['.', ',', ')', '%']).next().unwrap_or("");
    group.len() == THOUSANDS_GROUP_DIGITS && group.chars().all(|c| c.is_ascii_digit()) && is_number(piece)
}

/// One number set with spaced thousands groups (`1 022`).
fn is_spaced_number(pieces: &[&str]) -> bool {
    pieces.first().is_some_and(|p| is_number(p)) && pieces[1..].iter().all(|p| is_thousands_group(p))
}

/// A cell of figures: one number (digits or vulgar fractions with their
/// sign, separators, brackets or percent; thousands groups set off by
/// spaces), optionally followed by one bracketed number, the previous
/// figure (`2 (1¾)`, `-7 (-7½)`, `62¾`, `4.8 (4.9)`, `1 022`). Numbers of
/// neighbouring columns run together (`32,1 31,9`) are not one figure.
pub(crate) fn is_figure_cell(text: &str) -> bool {
    let pieces: Vec<&str> = text.split_whitespace().collect();
    let bracket = pieces.iter().position(|p| p.starts_with('(')).filter(|&i| i > 0);
    match bracket {
        Some(i) => {
            let tail = &pieces[i..];
            is_spaced_number(&pieces[..i]) && tail.last().is_some_and(|p| p.ends_with(')')) && is_spaced_number(tail)
        }
        None => is_spaced_number(&pieces),
    }
}

/// A figure only a projection table prints, the forms a chart's tick label
/// never takes: a vulgar fraction (`2¼`) or a figure followed by its
/// bracketed previous value (`2 (1¾)`). Plain decimal-comma figures
/// (`2,21`) are not among them: the chart-axis veto keeps to tick-shaped
/// numbers there.
pub(crate) fn is_projection_figure(text: &str) -> bool {
    let bracketed = text.split_whitespace().skip(1).any(|p| p.starts_with('('));
    is_figure_cell(text) && (text.chars().any(is_fraction) || bracketed)
}

/// One cell of a visual line: words closer than [`CELL_GAP_EM`].
#[derive(Clone, Debug)]
pub(super) struct Cell {
    pub text: String,
    pub x0: f64,
    pub x1: f64,
}

/// The cells of `line`, left to right.
pub(super) fn line_cells(line: &[Span]) -> Vec<Cell> {
    let gap = CELL_GAP_EM * line_font_size(line);
    let mut cells: Vec<Cell> = Vec::new();
    for w in line_words(line) {
        match cells.last_mut() {
            Some(c) if w.x0 - c.x1 <= gap => {
                c.text.push(' ');
                c.text.push_str(&w.text);
                c.x1 = c.x1.max(w.x1);
            }
            _ => cells.push(Cell { text: w.text, x0: w.x0, x1: w.x1 }),
        }
    }
    cells
}

/// Joins a wrapped label's next line: a line-end hyphen after a letter is a
/// compound hyphen in a narrow stub column (`UK-` / `weighted`) and is kept
/// without a space.
pub(super) fn join_label(label: &mut String, next: &str) {
    let mut rev = label.chars().rev();
    let compound = rev.next().is_some_and(crate::reflow::is_wrap_hyphen) && rev.next().is_some_and(char::is_alphabetic);
    if !label.is_empty() && !compound {
        label.push(' ');
    }
    label.push_str(next);
}

/// The value columns of a table: horizontal extents, left to right, grown
/// by every value cell placed in them; and the left edge of its labels.
#[derive(Clone, Debug)]
pub(super) struct Grid {
    pub cols: Vec<(f64, f64)>,
    pub stub_x: f64,
}

impl Grid {
    pub(super) fn new(stub: &Cell, values: &[Cell]) -> Self {
        Grid { cols: values.iter().map(|c| (c.x0, c.x1)).collect(), stub_x: stub.x0 }
    }

    /// Left edge of the first value column: the stub column ends here.
    pub(super) fn stub_end(&self) -> f64 {
        self.cols.first().map_or(f64::INFINITY, |c| c.0)
    }

    /// The one column `cell` overlaps, if exactly one.
    pub(super) fn column_of(&self, cell: &Cell) -> Option<usize> {
        let mut hit = self.cols.iter().enumerate().filter(|(_, c)| cell.x0 < c.1 && c.0 < cell.x1).map(|(k, _)| k);
        let first = hit.next()?;
        hit.next().is_none().then_some(first)
    }

    /// Whether `cell` is a row label: in the stub column, starting at most
    /// `tol` points left of the first row's label (an indented label, "of
    /// which, ...", still is one).
    pub(super) fn in_stub(&self, cell: &Cell, tol: f64) -> bool {
        cell.x0 >= self.stub_x - tol && cell.x1 < self.stub_end()
    }

    /// A labelled line with more cells: a row of this table, read or not.
    pub(super) fn labelled_row(&self, cells: &[Cell], tol: f64) -> bool {
        cells.len() > 1 && self.in_stub(&cells[0], tol)
    }

    /// The value column a header cell heads: it overlaps that column only,
    /// stays clear of the columns beside it (a group label spanning several
    /// columns does not), and does not start at the labels' left edge (a
    /// caption running into the first column does). `tol` is in points.
    pub(super) fn head_column(&self, cell: &Cell, tol: f64) -> Option<usize> {
        let k = self.column_of(cell)?;
        let clear_left = k == 0 || cell.x0 >= self.cols[k - 1].1;
        let clear_right = self.cols.get(k + 1).map_or(true, |next| cell.x1 <= next.0);
        (cell.x0 > self.stub_x + tol && clear_left && clear_right).then_some(k)
    }

    /// Place value cells, one per column: their column indices, or `None`
    /// when a cell overlaps no column, several, or a column twice.
    pub(super) fn place(&self, values: &[Cell]) -> Option<Vec<usize>> {
        let mut used = vec![false; self.cols.len()];
        let mut at = Vec::with_capacity(values.len());
        for v in values {
            let k = self.column_of(v)?;
            if std::mem::replace(&mut used[k], true) {
                return None;
            }
            at.push(k);
        }
        Some(at)
    }

    /// Widen each column by the value cells placed in it.
    pub(super) fn grow(&mut self, values: &[Cell], at: &[usize]) {
        for (v, &k) in values.iter().zip(at) {
            self.cols[k].0 = self.cols[k].0.min(v.x0);
            self.cols[k].1 = self.cols[k].1.max(v.x1);
        }
    }
}

/// A line of the table body: a stub label followed by at least
/// `min_values` value cells, figures or no-data marks (`...`), one a
/// figure. Returns the stub and the value cells.
pub(super) fn value_line(cells: &[Cell], min_values: usize) -> Option<(&Cell, &[Cell])> {
    let (stub, values) = cells.split_first()?;
    let labelled = stub.text.chars().any(char::is_alphabetic);
    let value = |c: &Cell| is_figure_cell(&c.text) || NO_DATA_MARKS.contains(&c.text.as_str());
    let any_figure = values.iter().any(|c| is_figure_cell(&c.text));
    (labelled && values.len() >= min_values && any_figure && values.iter().all(value)).then_some((stub, values))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_take_fractions_brackets_and_signs() {
        for f in ["2 (1¾)", "-7 (-7½)", "62¾ (62½)", "4.8 (4.9)", "¾", "1,204.7", "-¼", "1 022", "1 480,27", "(-1½)"] {
            assert!(is_figure_cell(f), "{f}");
        }
        for t in ["World GDP", "(c)", "2024 Q4", "1 2 3 4", "", "(-)", "32,1 31,9 32,0", "2 (1¾) 3"] {
            assert!(!is_figure_cell(t), "{t}");
        }
    }

    #[test]
    fn projection_figures_are_fractions_or_carry_a_previous_value() {
        for f in ["2 (1¾)", "2¼", "4.8 (4.9)", "-¼", "2,1 (2,0)"] {
            assert!(is_projection_figure(f), "{f}");
        }
        for t in ["2,21", "63,2", "1 022", "4.8", "(-1½) x", "(p) 2,21"] {
            assert!(!is_projection_figure(t), "{t}");
        }
    }

    #[test]
    fn a_compound_hyphen_joins_without_a_space() {
        let mut l = String::from("(UK-");
        join_label(&mut l, "weighted) (c)");
        assert_eq!(l, "(UK-weighted) (c)");
        let mut l = String::from("Contribution of");
        join_label(&mut l, "net trade");
        assert_eq!(l, "Contribution of net trade");
        let mut l = String::from("2010-");
        join_label(&mut l, "19");
        assert_eq!(l, "2010- 19");
    }
}
