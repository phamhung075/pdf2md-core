// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column model of a column-numbered table (see [`super::column_numbers`]):
//! the columns its `(1) ... (n)` row states, and how a header-band line or a
//! body line is cut into those columns.

use super::rule_bands::is_value;
use super::rulers::{line_words, min_gutter_for, WordTok};
use crate::layout::glyph_stream::Span;
use crate::models::year_header::is_year;
use crate::xpage::caption_id;

/// A number row numbers at least this many value columns.
const MIN_NUMBERED_COLUMNS: usize = 2;
/// A column number has at most this many digits.
const MAX_NUMBER_DIGITS: usize = 3;
/// Lines of the table are set within this fraction of the number row's size.
const SIZE_TOL_FRAC: f64 = 0.1;
/// A label spans a column when it overlaps it by at least this many em; a
/// label reaching this far past the stub column's edge is not a stub label.
const MIN_SPAN_OVERLAP_EM: f64 = 0.5;
/// A header label holds at most this many words (a longer run is prose).
const MAX_LABEL_WORDS: usize = 8;
/// Words of one cell set at least this many em apart are separate labels
/// when each fits a column (a word space inside one label is far narrower).
const MIN_LABEL_GAP_EM: f64 = 0.5;
/// A header-band line holds at most this many values that are not years (a
/// line with more is a data row above the table, not a label line).
const MAX_BAND_VALUES: usize = 1;
/// Bracket pairs that enclose a units note ("[Money amounts in thousands]").
const NOTE_BRACKETS: [(char, char); 2] = [('[', ']'), ('(', ')')];
/// Punctuation that ends a sentence (the last line of a prose paragraph).
const SENTENCE_END: [char; 3] = ['.', '!', '?'];
/// A sentence's last word has at least this many letters (a shorter word
/// before a period is an abbreviation: "No.", "pt.").
const MIN_SENTENCE_WORD: usize = 3;
/// Lower-case abbreviations a column label may end with.
const LABEL_ABBREVIATIONS: [&str; 6] = ["est", "incl", "excl", "avg", "approx", "misc"];

/// The columns a number row states: a stub column left of the first marker
/// and one value column per marker, cut halfway between marker centres.
#[derive(Debug, Clone)]
pub(super) struct Columns {
    /// The markers as printed, left to right.
    labels: Vec<String>,
    /// Marker centres, left to right.
    centres: Vec<f64>,
    /// `cuts[0]` ends the stub column; `cuts[i]` separates value columns
    /// `i` and `i + 1`; the last entry is the right edge of the last column.
    cuts: Vec<f64>,
    /// Font size of the number row.
    pub size: f64,
}

/// A header-band label placed in a column; `group` when it spans several
/// value columns (it is then placed in the first one).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Placed {
    pub col: usize,
    pub group: bool,
    pub text: String,
}

/// `Some(n)` when `text` is a bare column number `(n)`.
fn column_number(text: &str) -> Option<usize> {
    let digits = text.strip_prefix('(')?.strip_suffix(')')?;
    let ok = !digits.is_empty() && digits.len() <= MAX_NUMBER_DIGITS && digits.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| digits.parse().ok()).flatten()
}

impl Columns {
    /// The columns stated by `line` when it is a number row: only `(n)`
    /// markers, at least [`MIN_NUMBERED_COLUMNS`] of them, their numbers
    /// rising left to right (a table split over facing pages numbers each
    /// part's columns on from the other's: `(1) (2) (3) (7) (8)`).
    pub(super) fn from_number_row(line: &[Span]) -> Option<Self> {
        let words = line_words(line);
        if words.len() < MIN_NUMBERED_COLUMNS {
            return None;
        }
        let mut prev = 0;
        for w in &words {
            let n = column_number(&w.text)?;
            if n <= prev {
                return None;
            }
            prev = n;
        }
        let centres: Vec<f64> = words.iter().map(|w| 0.5 * (w.x0 + w.x1)).collect();
        let first_step = centres[1] - centres[0];
        let last_step = centres[centres.len() - 1] - centres[centres.len() - 2];
        if centres.windows(2).any(|w| w[1] <= w[0]) {
            return None;
        }
        let mut cuts = vec![centres[0] - 0.5 * first_step];
        cuts.extend(centres.windows(2).map(|w| 0.5 * (w[0] + w[1])));
        cuts.push(centres[centres.len() - 1] + 0.5 * last_step);
        let size = line.iter().map(|s| s.size).fold(0.0, f64::max).max(1.0);
        let labels = words.into_iter().map(|w| w.text).collect();
        Some(Self { labels, centres, cuts, size })
    }

    /// Stub column plus one column per marker.
    pub(super) fn ncols(&self) -> usize {
        self.centres.len() + 1
    }

    /// The number row as a table row (empty stub cell).
    pub(super) fn number_row(&self) -> Vec<String> {
        std::iter::once(String::new()).chain(self.labels.iter().cloned()).collect()
    }

    pub(super) fn same_size(&self, size: f64) -> bool {
        (size - self.size).abs() <= SIZE_TOL_FRAC * self.size
    }

    fn slack(&self) -> f64 {
        MIN_SPAN_OVERLAP_EM * self.size
    }

    fn stub_edge(&self) -> f64 {
        self.cuts[0]
    }

    /// Column holding the point `x` (the stub column left of the first cut,
    /// the last column right of the last).
    fn column_at(&self, x: f64) -> usize {
        self.cuts[..self.cuts.len() - 1].iter().take_while(|&&c| x >= c).count()
    }

    /// Value columns (1-based) that `[x0, x1]` overlaps by at least the span
    /// overlap.
    fn spanned(&self, x0: f64, x1: f64) -> Vec<usize> {
        (1..self.ncols())
            .filter(|&c| x1.min(self.cuts[c]) - x0.max(self.cuts[c - 1]) >= self.slack())
            .collect()
    }

    /// Whether `[x0, x1]` reaches past the last column's right edge.
    fn past_right_edge(&self, x1: f64) -> bool {
        x1 > self.cuts[self.cuts.len() - 1] + self.slack()
    }
}

/// The line's words grouped into gutter-separated cells.
fn gutter_cells(line: &[Span], size: f64) -> Vec<Vec<WordTok>> {
    let gutter = min_gutter_for(size);
    let mut cells: Vec<Vec<WordTok>> = Vec::new();
    for w in line_words(line) {
        match cells.last_mut() {
            Some(cell) if w.x0 - cell[cell.len() - 1].x1 < gutter => cell.push(w),
            _ => cells.push(vec![w]),
        }
    }
    cells
}

fn joined(words: &[WordTok]) -> String {
    words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

fn add(row: &mut [String], col: usize, text: &str) {
    if !row[col].is_empty() {
        row[col].push(' ');
    }
    row[col].push_str(text);
}

/// Cut a body line into the columns, or `None` when it reads as prose: a stub
/// run reaching into the value columns, a multi-word run spanning several
/// value columns, or anything past the last column.
pub(super) fn body_cells(line: &[Span], cols: &Columns) -> Option<Vec<String>> {
    let mut row = vec![String::new(); cols.ncols()];
    for cell in gutter_cells(line, cols.size) {
        let (x0, x1) = (cell[0].x0, cell[cell.len() - 1].x1);
        if cols.past_right_edge(x1) {
            return None;
        }
        if x0 < cols.stub_edge() {
            // A stub label may carry the first values fused onto it.
            let split = cell.iter().rposition(|w| w.x0 < cols.stub_edge() || !is_value(&w.text)).map_or(0, |p| p + 1);
            if cell[split - 1].x1 > cols.stub_edge() + cols.slack() {
                return None;
            }
            add(&mut row, 0, &joined(&cell[..split]));
            for w in &cell[split..] {
                add(&mut row, cols.column_at(0.5 * (w.x0 + w.x1)), &w.text);
            }
        } else if cell.len() == 1 || cols.spanned(x0, x1).len() <= 1 {
            add(&mut row, cols.column_at(0.5 * (x0 + x1)), &joined(&cell));
        } else if cell.iter().all(|w| is_value(&w.text)) {
            for w in &cell {
                add(&mut row, cols.column_at(0.5 * (w.x0 + w.x1)), &w.text);
            }
        } else {
            return None;
        }
    }
    Some(row)
}

/// The words of a cell that spans several columns as labels of their own,
/// when the words are set further apart than a word space, every word fits
/// one column and no two share one: column labels set closer than a gutter (`income taxes [2]` `income tax [3]`), not one label
/// over a column group.
fn own_column_labels(cell: &[WordTok], cols: &Columns) -> Option<Vec<Placed>> {
    if cell.len() < 2 {
        return None;
    }
    if cell.windows(2).any(|p| p[1].x0 - p[0].x1 < MIN_LABEL_GAP_EM * cols.size) {
        return None;
    }
    let mut prev = 0;
    let mut labels = Vec::with_capacity(cell.len());
    for w in cell {
        if cols.spanned(w.x0, w.x1).len() > 1 {
            return None;
        }
        let col = cols.column_at(0.5 * (w.x0 + w.x1));
        if col <= prev {
            return None;
        }
        prev = col;
        labels.push(Placed { col, group: false, text: w.text.clone() });
    }
    Some(labels)
}

/// Whether `text` ends a sentence: sentence punctuation after a lower-case
/// word that is not an abbreviation ("of the year.", "See notes.").
fn ends_sentence(text: &str) -> bool {
    let Some(body) = text.strip_suffix(SENTENCE_END) else { return false };
    let last = body.rsplit(' ').next().unwrap_or("");
    last.chars().count() >= MIN_SENTENCE_WORD
        && last.chars().all(|c| c.is_lowercase())
        && !LABEL_ABBREVIATIONS.contains(&last)
}

/// Whether the line above a header band is something other than column
/// labels, though set at the body size: a table caption, a units note
/// bracketed whole and set over several columns or at the margin, the last
/// line of a prose paragraph, or a data row (a stub label with a value of its
/// own beside it, as a previous table's total row).
fn not_a_label_line(cells: &[Vec<WordTok>], cols: &Columns) -> bool {
    let text = cells.iter().map(|c| joined(c)).collect::<Vec<_>>().join(" ");
    if caption_id(&text).is_some() || ends_sentence(&text) {
        return true;
    }
    let (x0, x1) = (cells[0][0].x0, cells[cells.len() - 1][cells[cells.len() - 1].len() - 1].x1);
    let one_column = x0 >= cols.stub_edge() && cols.spanned(x0, x1).len() <= 1;
    if !one_column && NOTE_BRACKETS.iter().any(|&(o, c)| text.starts_with(o) && text.ends_with(c)) {
        return true;
    }
    let stub = cells[0][0].x0 < cols.stub_edge();
    let own_value = cells.iter().any(|c| c.iter().all(|w| is_value(&w.text) && !is_year(&w.text)));
    stub && cells.len() > 1 && own_value
}

/// Place a header-band line's labels in the columns, or `None` when the line
/// does not read as a line of labels inside them.
pub(super) fn band_cells(line: &[Span], cols: &Columns) -> Option<Vec<Placed>> {
    let mut placed = Vec::new();
    let mut values = 0;
    let cells = gutter_cells(line, cols.size);
    if cells.is_empty() || not_a_label_line(&cells, cols) {
        return None;
    }
    for cell in cells {
        let (x0, x1) = (cell[0].x0, cell[cell.len() - 1].x1);
        let text = joined(&cell);
        if text.split_whitespace().count() > MAX_LABEL_WORDS || cols.past_right_edge(x1) {
            return None;
        }
        values += cell.iter().filter(|w| is_value(&w.text) && !is_year(&w.text)).count();
        if x0 < cols.stub_edge() {
            if x1 > cols.stub_edge() + cols.slack() {
                return None;
            }
            placed.push(Placed { col: 0, group: false, text });
            continue;
        }
        let spanned = cols.spanned(x0, x1);
        match spanned.first() {
            Some(&first) if spanned.len() > 1 => match own_column_labels(&cell, cols) {
                Some(labels) => placed.extend(labels),
                None => placed.push(Placed { col: first, group: true, text }),
            },
            _ => placed.push(Placed { col: cols.column_at(0.5 * (x0 + x1)), group: false, text }),
        }
    }
    (!placed.is_empty() && values <= MAX_BAND_VALUES).then_some(placed)
}
