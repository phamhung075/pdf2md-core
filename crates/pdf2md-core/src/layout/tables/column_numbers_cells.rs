// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column model of a column-numbered table (see [`super::column_numbers`]):
//! the columns its `(1) ... (n)` row states, and how a header-band line or a
//! body line is cut into those columns.

use super::column_numbers::rules::{slot, split_at_rules};
use super::rule_bands::is_value;
use super::rulers::{line_words, min_gutter_for, WordTok};
use crate::layout::glyph_stream::Span;
use crate::models::year_header::is_year;
use crate::xpage::caption_id;

/// A number row numbers at least this many value columns.
const MIN_NUMBERED_COLUMNS: usize = 2;
/// A column number has at most this many digits.
const MAX_NUMBER_DIGITS: usize = 3;
/// A row of bare numbers (`1 2 ... n`, no brackets) numbers at least this
/// many columns, consecutively: a shorter run of small counts is data.
const MIN_BARE_COLUMNS: usize = 3;
/// A rule left of the first marker is the stub column's edge when it lies
/// within this many column steps of the marker.
const MAX_STUB_RULE_STEPS: f64 = 1.5;
/// No-data marks a value cell may hold instead of a figure.
const NO_DATA_MARKS: [&str; 7] = ["-", "\u{2013}", "\u{2014}", ".", "..", "...", "\u{2026}"];
/// A row of figures fills at least this many value cells.
const MIN_DATA_CELLS: usize = 2;
/// A block title inside the body (a label centred across the value columns
/// between value rows, one word such as `Transactions` or several) holds at
/// most this many words.
const MAX_SECTION_WORDS: usize = 16;
/// A block title within one column is centred over the table's text (stub
/// labels to last values) within this many em.
const TITLE_CENTRE_TOL_EM: f64 = 1.0;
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
    /// The markers are bare numbers (`1 2 3`), not bracketed (`(1) (2)`).
    pub bare: bool,
}

/// A header-band label placed in a column; `group` when it spans several
/// value columns (it is then placed in the first one).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Placed {
    pub col: usize,
    pub group: bool,
    pub text: String,
    /// Last column a group label spans when the band's rules state it (the
    /// first column otherwise).
    pub last: usize,
}

/// `Some(n)` when `text` is a bare column number `(n)`.
fn column_number(text: &str) -> Option<usize> {
    let digits = text.strip_prefix('(')?.strip_suffix(')')?;
    let ok = !digits.is_empty() && digits.len() <= MAX_NUMBER_DIGITS && digits.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| digits.parse().ok()).flatten()
}

/// `Some(n)` when `text` is a bare column number.
fn bare_number(text: &str) -> Option<usize> {
    let ok = !text.is_empty() && text.len() <= MAX_NUMBER_DIGITS && text.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| text.parse().ok()).flatten()
}

/// Whether the words are bare numbers counting up by one from their first.
fn counts_up(words: &[WordTok]) -> bool {
    let nums: Option<Vec<usize>> = words.iter().map(|w| bare_number(&w.text)).collect();
    nums.is_some_and(|n| n.len() >= MIN_BARE_COLUMNS && n[0] > 0 && n.windows(2).all(|p| p[1] == p[0] + 1))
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
        let bare = counts_up(&words);
        let mut prev = 0;
        for w in words.iter().filter(|_| !bare) {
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
        Some(Self { labels, centres, cuts, size, bare })
    }

    /// Set the column edges on the rules `xs` crossing the number row: a
    /// rule between two markers separates their columns, one just left of
    /// the first marker ends the stub column, one just right of the last
    /// ends the table.
    pub(super) fn set_edges(&mut self, xs: &[f64]) {
        let n = self.centres.len();
        let step = (self.centres[n - 1] - self.centres[0]) / (n - 1) as f64;
        let near = |lo: f64, hi: f64, at: f64| xs.iter().copied().filter(|&x| x > lo && x < hi).min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
        if let Some(x) = near(self.centres[0] - MAX_STUB_RULE_STEPS * step, self.centres[0], self.centres[0]) {
            self.cuts[0] = x;
        }
        for i in 1..n {
            if let Some(x) = near(self.centres[i - 1], self.centres[i], self.cuts[i]) {
                self.cuts[i] = x;
            }
        }
        if let Some(x) = near(self.centres[n - 1], self.centres[n - 1] + 0.5 * step, self.centres[n - 1]) {
            self.cuts[n] = x;
        }
    }

    /// Value columns (1-based) whose marker lies inside the rule slot
    /// `[left, right]`.
    fn in_slot(&self, (left, right): (f64, f64)) -> Vec<usize> {
        (1..self.ncols()).filter(|&c| self.centres[c - 1] > left && self.centres[c - 1] < right).collect()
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

    pub(super) fn stub_edge(&self) -> f64 {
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
        } else if cell.iter().all(|w| is_value(&w.text) || NO_DATA_MARKS.contains(&w.text.as_str())) {
            for w in &cell {
                add(&mut row, cols.column_at(0.5 * (w.x0 + w.x1)), &w.text);
            }
        } else {
            return None;
        }
    }
    Some(row)
}

/// Whether the line reads as a row of figures in the columns: at least
/// [`MIN_DATA_CELLS`] value cells hold a figure or a no-data mark.
pub(super) fn is_data_row(line: &[Span], cols: &Columns) -> bool {
    let figure = |c: &&String| is_value(c) || NO_DATA_MARKS.contains(&c.as_str());
    body_cells(line, cols).is_some_and(|row| row[1..].iter().filter(figure).count() >= MIN_DATA_CELLS)
}

/// A block title inside the body: one run of words (not all figures) set
/// right of the stub column across several value columns, or a word set
/// within one column but centred over the table's text `extent` (`left`,
/// `right`) so far, or `None`. Its text is the row's label.
pub(super) fn section_cells(line: &[Span], cols: &Columns, extent: Option<(f64, f64)>) -> Option<Vec<String>> {
    let cells = gutter_cells(line, cols.size);
    let [cell] = cells.as_slice() else { return None };
    let (x0, x1) = (cell[0].x0, cell[cell.len() - 1].x1);
    let text = joined(cell);
    let centred = extent.is_some_and(|(l, r)| (0.5 * (x0 + x1) - 0.5 * (l + r)).abs() <= TITLE_CENTRE_TOL_EM * cols.size)
        && text.chars().any(char::is_alphabetic);
    let title = x0 >= cols.stub_edge()
        && !cols.past_right_edge(x1)
        && (cols.spanned(x0, x1).len() > 1 || centred)
        && !cell.iter().all(|w| is_value(&w.text));
    let words = text.split_whitespace().count();
    let mut row = vec![String::new(); cols.ncols()];
    row[0] = text;
    let title = title && words <= MAX_SECTION_WORDS;
    title.then_some(row)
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
        labels.push(Placed { col, group: false, text: w.text.clone(), last: col });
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
fn not_a_label_line(cells: &[Vec<WordTok>], cols: &Columns, ruled: bool) -> bool {
    let text = cells.iter().map(|c| joined(c)).collect::<Vec<_>>().join(" ");
    if caption_id(&text).is_some() || ends_sentence(&text) {
        return true;
    }
    let (x0, x1) = (cells[0][0].x0, cells[cells.len() - 1][cells[cells.len() - 1].len() - 1].x1);
    let one_column = x0 >= cols.stub_edge() && cols.spanned(x0, x1).len() <= 1;
    // A bracketed line between the band's own rules is a spanner's units
    // line, not a units note over the table.
    if !ruled && !one_column && NOTE_BRACKETS.iter().any(|&(o, c)| text.starts_with(o) && text.ends_with(c)) {
        return true;
    }
    let stub = cells[0][0].x0 < cols.stub_edge();
    let own_value = cells.iter().any(|c| c.iter().all(|w| is_value(&w.text) && !is_year(&w.text)));
    stub && cells.len() > 1 && own_value
}

/// Place a header-band line's labels in the columns, or `None` when the line
/// does not read as a line of labels inside them.
#[cfg(test)]
pub(super) fn band_cells(line: &[Span], cols: &Columns) -> Option<Vec<Placed>> {
    band_cells_ruled(line, cols, &[])
}

/// [`band_cells`] on a line crossed by the band's vertical rules at `xs`: a
/// label between two rules heads the columns between them.
pub(super) fn band_cells_ruled(line: &[Span], cols: &Columns, xs: &[f64]) -> Option<Vec<Placed>> {
    let mut placed = Vec::new();
    let mut values = 0;
    let cells = split_at_rules(gutter_cells(line, cols.size), xs);
    if cells.is_empty() || not_a_label_line(&cells, cols, !xs.is_empty()) {
        return None;
    }
    // A slot holding several of the line's labels is no spanner's: they are
    // the labels of the columns inside it.
    let slots: Vec<Option<(f64, f64)>> = cells.iter().map(|c| slot(xs, c[0].x0, c[c.len() - 1].x1)).collect();
    let own_slot = |k: usize| slots[k].filter(|s| slots.iter().filter(|o| **o == Some(*s)).count() == 1);
    for (k, cell) in cells.into_iter().enumerate() {
        let (x0, x1) = (cell[0].x0, cell[cell.len() - 1].x1);
        let text = joined(&cell);
        if text.split_whitespace().count() > MAX_LABEL_WORDS || cols.past_right_edge(x1) {
            return None;
        }
        let figures = cell.iter().filter(|w| is_value(&w.text) && !is_year(&w.text)).count();
        // Between the band's rules a figure inside a label (`Up to 1`) is
        // label text: only a cell of figures alone is a value.
        values += if xs.is_empty() { figures } else { usize::from(figures == cell.len()) };
        if x0 < cols.stub_edge() {
            if x1 > cols.stub_edge() + cols.slack() {
                return None;
            }
            placed.push(Placed { col: 0, group: false, text, last: 0 });
            continue;
        }
        let ruled = own_slot(k).map(|s| cols.in_slot(s)).filter(|c| !c.is_empty());
        if let Some(ruled) = ruled {
            let (col, last) = (ruled[0], ruled[ruled.len() - 1]);
            placed.push(Placed { col, group: last > col, text, last });
            continue;
        }
        let spanned = cols.spanned(x0, x1);
        match spanned.first() {
            Some(&first) if spanned.len() > 1 => match own_column_labels(&cell, cols) {
                Some(labels) => placed.extend(labels),
                None => placed.push(Placed { col: first, group: true, text, last: first }),
            },
            _ => {
                let col = cols.column_at(0.5 * (x0 + x1));
                placed.push(Placed { col, group: false, text, last: col });
            }
        }
    }
    (!placed.is_empty() && values <= MAX_BAND_VALUES).then_some(placed)
}
