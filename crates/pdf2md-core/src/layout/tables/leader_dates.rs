// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Date columns among the values of a dot-leader table.
//!
//! A price index release says since when a change is the largest: the cell
//! between two figures reads "L-Sep.2024" or "S-May 2024". Every token after
//! a leader must be a value, so each such row was refused and the table fell
//! apart into a list of labels and a list of figures.
//!
//! One date after a figure proves nothing (a sentence, the row of a table set
//! beside this one). Dates standing at the same place in several leader rows
//! are a column, and any short text at that place ("L-EVER") is a cell of it.

use super::leader_code_column::{code_columns, has_code, is_code};
use super::leader_rows::{is_value_text, leader_run, parse_leader_row, parse_leader_row_in, LeaderRow, ValueColumn};
use super::rulers::{line_words, WordTok};
use crate::layout::glyph_stream::Span;

/// A date column holds a date in at least this many rows.
const MIN_DATE_ROWS: usize = 3;
/// A cell of a date column holds at most this many words.
const MAX_DATE_WORDS: usize = 3;
/// Words of one cell are closer than this many em, two cells farther apart.
const CELL_GAP_EM: f64 = 1.0;

/// A column of text among the values: dates, or codes.
#[derive(Debug, Clone, Copy)]
pub(super) struct TextColumn {
    pub(super) x: ValueColumn,
    pub(super) code: bool,
}

impl TextColumn {
    /// Whether `v` stands in the column.
    pub(super) fn holds(&self, v: &WordTok) -> bool {
        v.x0 < self.x.x1 && v.x1 > self.x.x0
    }
}

/// Whether `cell` names a year next to letters ("L-Sep.2024", "May 2024").
fn is_date(cell: &str) -> bool {
    let is_year = |run: &str| run.len() == 4 && (run.starts_with("19") || run.starts_with("20"));
    cell.chars().any(char::is_alphabetic)
        && cell.split_whitespace().count() <= MAX_DATE_WORDS
        && cell.split(|c: char| !c.is_ascii_digit()).any(is_year)
}

/// Whether `text` is a value that is no part of a date: anything but a day or
/// a year ("3,", "12", "2031").
fn is_figure(text: &str) -> bool {
    let digits = text.trim().trim_end_matches(',');
    is_value_text(text) && !(matches!(digits.len(), 1 | 2 | 4) && digits.chars().all(|c| c.is_ascii_digit()))
}

/// The cells of `line` after its leader and first figure: neighbouring words
/// joined while they stay a word space apart.
fn cells_after_leader(line: &[Span]) -> Vec<WordTok> {
    let words = line_words(line);
    let Some(leader) = words.iter().position(|w| leader_run(&w.text).is_some()) else { return Vec::new() };
    let size = line.iter().map(|s| s.size).fold(0.0, f64::max);
    let mut cells: Vec<WordTok> = Vec::new();
    for w in words.into_iter().skip(leader + 1).skip_while(|w| !is_value_text(&w.text)) {
        match cells.last_mut() {
            Some(c) if w.x0 - c.x1 < CELL_GAP_EM * size && !is_figure(&c.text) && !is_figure(&w.text) => {
                c.text = format!("{} {}", c.text, w.text);
                c.x1 = w.x1;
            }
            _ => cells.push(w),
        }
    }
    cells
}

/// The date columns of the leader rows in `lines`.
fn date_columns(lines: &[&Vec<Span>]) -> Vec<TextColumn> {
    let mut dates: Vec<(f64, f64)> = lines
        .iter()
        .flat_map(|l| cells_after_leader(l))
        .filter(|c| is_date(&c.text))
        .map(|c| (c.x0, c.x1))
        .collect();
    dates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cols: Vec<(ValueColumn, usize)> = Vec::new();
    for (x0, x1) in dates {
        match cols.last_mut() {
            Some((c, rows)) if x0 <= c.x1 => {
                c.x1 = c.x1.max(x1);
                *rows += 1;
            }
            _ => cols.push((ValueColumn { x0, x1 }, 1)),
        }
    }
    cols.into_iter().filter(|(_, rows)| *rows >= MIN_DATE_ROWS).map(|(x, _)| TextColumn { x, code: false }).collect()
}

/// Every line read as a statistical-table row; a line refused for a text cell
/// is read again with the page's date and code columns, and so is a row whose leader is
/// too short to count.
///
/// The second result tells whether any line was read with such a column.
pub(super) fn parse_rows(lines: &[Vec<Span>]) -> (Vec<Option<LeaderRow>>, bool) {
    let mut rows: Vec<Option<LeaderRow>> = lines.iter().map(|l| parse_leader_row(l)).collect();
    let refused: Vec<usize> = (0..lines.len()).filter(|&i| rows[i].is_none() && !lines[i].is_empty()).collect();
    let mut cols = date_columns(&refused.iter().map(|&i| &lines[i]).collect::<Vec<_>>());
    cols.extend(code_columns(lines));
    if cols.is_empty() {
        return (rows, false);
    }
    for i in refused {
        rows[i] = parse_leader_row_in(&lines[i], &cols);
    }
    for (row, line) in rows.iter_mut().zip(lines) {
        if row.as_ref().is_some_and(|r| !r.leader) {
            if let Some(read) = parse_leader_row_in(line, &cols).filter(|r| is_dated_row(r) || has_code(r, &cols)) {
                *row = Some(read);
            }
        }
    }
    (rows, true)
}

/// Whether a row without a leader carries a date between two figures. Running
/// text under the table has no figure of its own before the date.
fn is_dated_row(row: &LeaderRow) -> bool {
    row.values.iter().position(|v| is_date(&v.text)).is_some_and(|d| d > 0 && d + 1 < row.values.len())
}

/// `values` with the words standing in one date column joined into its cell.
pub(super) fn join_date_cells(values: Vec<WordTok>, cols: &[TextColumn]) -> Vec<WordTok> {
    let mut out: Vec<WordTok> = Vec::with_capacity(values.len());
    let mut last: Option<usize> = None;
    for v in values {
        let col = column_of(&v, cols).filter(|&c| !cols[c].code);
        match out.last_mut() {
            Some(prev) if col.is_some() && col == last && !is_figure(&prev.text) && !is_figure(&v.text) => {
                prev.text = format!("{} {}", prev.text, v.text);
                prev.x1 = v.x1;
            }
            _ => out.push(v),
        }
        last = col;
    }
    out
}

/// Whether `v` is a short text in a date column, or a code in a code column.
pub(super) fn is_text_cell(v: &WordTok, cols: &[TextColumn]) -> bool {
    let fits = |c: &TextColumn| if c.code { is_code(&v.text) } else { v.text.split_whitespace().count() <= MAX_DATE_WORDS };
    cols.iter().any(|c| c.holds(v) && fits(c))
}

fn column_of(v: &WordTok, cols: &[TextColumn]) -> Option<usize> {
    cols.iter().position(|c| c.holds(v))
}

#[cfg(test)]
#[path = "leader_dates_tests.rs"]
mod tests;
