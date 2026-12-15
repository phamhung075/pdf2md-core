// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Drawn cells that hold more than one cell of the table. See [`super`].
//!
//! An invoice draws one tall row around all its item lines, a trial report one
//! cell around a list of products with their rates. The rules then close a
//! group of rows, or of columns, and the text states the rest:
//!
//! - *Columns*: the lines of a drawn cell leave the same white gutter open,
//!   and the words after it line up ([`with_inner_columns`]).
//! - *Rows*: several lines of a drawn row each start an entry in two or more
//!   of its cells ([`split_records`]).
//!
//! Wrapped text does neither. Its lines break where the next word no longer
//! fits, or run on in lower case, and its word spaces do not line up.

use super::cells::{line_cells, Piece};
use super::geometry::Grid;
use crate::layout::glyph_stream::Span;
use crate::layout::tables::rulers::{line_words, WordTok};

/// A stack has at least this many lines.
const MIN_STACK_LINES: usize = 3;
/// White space this many em wide, left open by every line of a drawn cell,
/// parts two columns in it.
pub(super) const INNER_GUTTER_EM: f64 = 0.7;
/// The words after an inner gutter start, end or centre within this many em of
/// each other.
const ALIGN_EM: f64 = 0.25;
/// A word space, in em.
const WORD_SPACE_EM: f64 = 0.25;
/// A figure with its sign, currency or unit has at most this many words ...
const MAX_FIGURE_WORDS: usize = 3;
/// ... and units and currency codes at most this many characters. (A longer
/// capitalised word is a name: `12 Low Lane`.)
const MAX_UNIT_CHARS: usize = 4;
/// `1.`, `12)`, `iv.`: at most this many characters before the mark.
const MAX_ENUMERATOR_CHARS: usize = 3;
/// Pieces this many em apart stand on one baseline (or near it).
const MAX_BASELINE_EM: f64 = 0.5;
/// Signs that stand alone before or after a figure: no bullets.
const VALUE_SIGNS: [char; 12] = ['%', '$', '\u{20ac}', '\u{a3}', '<', '>', '=', '~', '\u{b1}', '\u{2248}', '\u{2264}', '\u{2265}'];
const DASHES: [&str; 4] = ["-", "\u{2212}", "\u{2013}", "\u{2014}"];

/// A list's bullet or number at the head of `text`, with text after it.
fn is_list_item(text: &str) -> bool {
    let Some((head, _)) = text.trim().split_once(char::is_whitespace) else { return false };
    is_list_mark(head)
}

fn is_list_mark(word: &str) -> bool {
    let number = word.strip_suffix(['.', ')']).map(|n| n.trim_start_matches('('));
    let enumerator = number.is_some_and(|n| (1..=MAX_ENUMERATOR_CHARS).contains(&n.len()) && n.chars().all(char::is_alphanumeric));
    enumerator || (word.chars().count() == 1 && !word.chars().all(|c| c.is_alphanumeric() || VALUE_SIGNS.contains(&c)))
}

/// Is `text` one value as a column of values sets it: a figure with its sign,
/// currency and unit (`12 pcs`, `EUR 3.20`, `(0.12)`), or the dash of a
/// missing one?
pub(super) fn is_figure(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = |w: &str| w.trim_start_matches(|c: char| !c.is_alphanumeric()).starts_with(|c: char| c.is_ascii_digit());
    let name = |w: &str| w.chars().count() > 2 && w.starts_with(char::is_uppercase) && w.chars().any(char::is_lowercase);
    let unit = |w: &&str| number(w) || (w.chars().count() <= MAX_UNIT_CHARS && !name(w));
    match words[..] {
        [w] if DASHES.contains(&w) => true,
        [] => false,
        [head, ..] if number(head) => words.len() <= MAX_FIGURE_WORDS && !is_list_item(text) && words.iter().all(unit),
        [code, next, ..] => {
            let currency = code.chars().count() < MAX_UNIT_CHARS && !code.chars().any(char::is_lowercase);
            currency && number(next) && words.len() <= MAX_FIGURE_WORDS && words.iter().all(unit)
        }
        _ => false,
    }
}

/// The white gutters every one of `lines` leaves open, each with words lined
/// up after it on at least [`MIN_STACK_LINES`] lines and half of them.
fn gutters(lines: &[Vec<WordTok>], size: f64) -> Vec<(f64, f64)> {
    let mut ink: Vec<(f64, f64)> = lines.iter().flatten().map(|w| (w.x0, w.x1)).collect();
    ink.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut end = f64::INFINITY;
    for (x0, x1) in ink {
        if x0 - end >= INNER_GUTTER_EM * size {
            out.push((end, x0));
        }
        end = if end.is_finite() { end.max(x1) } else { x1 };
    }
    out.retain(|&(a, b)| {
        let parted: Vec<(&WordTok, &WordTok)> = lines
            .iter()
            .filter_map(|l| {
                let before = l.iter().filter(|w| w.x1 <= a + ALIGN_EM).max_by(|p, q| p.x1.total_cmp(&q.x1))?;
                Some((before, l.iter().filter(|w| w.x0 >= b - ALIGN_EM).min_by(|p, q| p.x0.total_cmp(&q.x0))?))
            })
            .collect();
        let spread = |at: &dyn Fn(&WordTok) -> f64| {
            let at = parted.iter().map(|(_, w)| at(w));
            at.clone().fold(f64::NEG_INFINITY, f64::max) - at.fold(f64::INFINITY, f64::min)
        };
        let aligned = spread(&|w| w.x0).min(spread(&|w| w.x1)).min(spread(&|w| 0.5 * (w.x0 + w.x1))) <= ALIGN_EM * size;
        let marks = parted.iter().filter(|(before, _)| is_list_mark(&before.text)).count();
        parted.len() >= MIN_STACK_LINES && 2 * parted.len() >= lines.len() && aligned && 2 * marks < parted.len()
    });
    out
}

/// `grid` with a column line in every gutter that parts the stacks of lines in
/// one of its drawn columns.
pub(super) fn with_inner_columns(lines: &[Vec<Span>], grid: Grid) -> Grid {
    let mut held: Vec<(Vec<Vec<WordTok>>, f64)> = vec![(Vec::new(), 0.0); grid.cells.len()];
    for line in lines {
        // Text that is no table's refuses the grid when it is read.
        let Ok(runs) = line_cells(line, &grid) else { return grid };
        for (cell, run) in runs {
            let words = line_words(&run);
            if !words.is_empty() {
                held[cell].1 = run.iter().map(|s| s.size).fold(held[cell].1, f64::max);
                held[cell].0.push(words);
            }
        }
    }
    let mut inner: Vec<(usize, f64)> = Vec::new();
    for col in 0..grid.ncols() {
        let stacks = (0..grid.cells.len()).filter(|&k| grid.cells[k].col0 == col && grid.cells[k].col1 == col && held[k].0.len() >= MIN_STACK_LINES);
        let parted: Vec<Vec<(f64, f64)>> = stacks.map(|k| gutters(&held[k].0, held[k].1)).collect();
        let n = parted.len();
        let mut open = parted.into_iter().filter(|g| !g.is_empty());
        let Some(mut common) = open.next() else { continue };
        let mut with = 1;
        for other in open {
            let meet = |a: &(f64, f64)| other.iter().map(|b| (a.0.max(b.0), a.1.min(b.1))).find(|(x0, x1)| x0 < x1);
            common = common.iter().filter_map(meet).collect();
            with += 1;
        }
        if 2 * with >= n {
            inner.extend(common.into_iter().map(|(a, b)| (col, 0.5 * (a + b))));
        }
    }
    if inner.is_empty() { grid } else { grid.with_columns(&inner) }
}

/// How a line of a cell follows the line above it in the cell.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Start {
    /// An entry of its own: the break was not needed.
    Entry,
    /// The break was needed, but the line reads like an entry.
    Forced,
    /// Runs on in lower case, though its first word would have fit above.
    Lower,
    /// Wrapped text.
    Runs,
}

/// Read how each of `column`'s lines (one cell's, top to bottom) starts.
fn starts(column: &[&Piece]) -> Vec<Start> {
    let Some(first) = column.first() else { return Vec::new() };
    let margin = column.iter().map(|p| (p.x0 - first.left).min(first.right - p.x1)).fold(first.size, f64::min).max(0.0);
    let room = first.right - first.left - 2.0 * margin;
    let forced = |above: &Piece, p: &Piece| {
        let chars = |s: &str| s.chars().count().max(1) as f64;
        let word = p.text.split_whitespace().next().unwrap_or("");
        let width = (p.x1 - p.x0) * chars(word) / chars(&p.text);
        above.x1 - above.x0 + WORD_SPACE_EM * p.size + width > room
    };
    let one_word = |p: &&Piece| !p.text.contains(char::is_whitespace);
    let word_list = column.len() >= MIN_STACK_LINES && column.iter().all(one_word) && !column.windows(2).any(|w| forced(w[0], w[1]));
    let mut out = vec![Start::Entry];
    out.extend(column.windows(2).map(|w| {
        let (above, p) = (w[0], w[1]);
        let joined = above.text.chars().count() > 1 && above.text.ends_with([',', '-', '/', '&', '(']);
        let aside = p.text.starts_with('(') && !is_list_item(&p.text);
        let lower = p.text.starts_with(char::is_lowercase);
        match (lower, forced(above, p)) {
            _ if joined || aside => Start::Runs,
            (true, false) if word_list || is_figure(&above.text) => Start::Entry,
            (true, true) => Start::Runs,
            (true, false) => Start::Lower,
            (false, true) => Start::Forced,
            (false, false) => Start::Entry,
        }
    }));
    out
}

/// The baselines of `own`, top to bottom, and the one each piece stands on.
/// (A visual line's number does not tell: a raised number in one cell can take
/// the words of another to the line above.)
fn baselines(own: &[&Piece]) -> (usize, Vec<usize>) {
    let mut order: Vec<usize> = (0..own.len()).collect();
    order.sort_by(|&a, &b| own[b].y.total_cmp(&own[a].y));
    let mut level = vec![0; own.len()];
    let mut n = 0;
    let mut top = f64::INFINITY;
    for i in order {
        if top - own[i].y > MAX_BASELINE_EM * own[i].size {
            top = own[i].y;
            n += 1;
        }
        level[i] = n - 1;
    }
    stacks_in_step(own).unwrap_or((n, level))
}

/// [`baselines`] when every stack of `own` has the same number of lines at the
/// same pitch, but stands a part of a line above or below the others: the k-th
/// lines of all stacks are one baseline. A line alone in its cell belongs to
/// the nearest of the first stack's.
fn stacks_in_step(own: &[&Piece]) -> Option<(usize, Vec<usize>)> {
    let column = |c: usize| own.iter().filter(move |p| p.col == c);
    let mut tops: Vec<(usize, f64)> = Vec::new();
    for p in own.iter().filter(|p| column(p.col).count() > 1) {
        if !tops.iter().any(|(c, _)| *c == p.col) {
            tops.push((p.col, p.y));
        }
    }
    let &(first, _) = tops.first()?;
    let n = column(first).count();
    let even = tops.iter().all(|&(c, top)| {
        let offset = top - tops[0].1;
        let apart = |(a, b): (&&Piece, &&Piece)| (b.y - a.y - offset).abs() <= ALIGN_EM * a.size;
        column(c).count() == n && column(first).zip(column(c)).all(apart)
    });
    let shifted = tops.iter().any(|t| (t.1 - tops[0].1).abs() > ALIGN_EM * own[0].size);
    let nearest = |p: &Piece| {
        let off = column(first).map(|q| (q.y - p.y).abs()).enumerate();
        off.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(k, _)| k)
    };
    let rank = |i: usize| match column(own[i].col).count() {
        1 => nearest(own[i]),
        _ => own[..i].iter().filter(|p| p.col == own[i].col).count(),
    };
    (even && shifted && n >= MIN_STACK_LINES).then(|| (n, (0..own.len()).map(rank).collect()))
}

/// The record each piece of one drawn row (`own`) belongs to, counted from 0,
/// or `None` when the row is one record. The lines of a `header` are no
/// records unless all of them hold figures, or a label in the first column.
/// In a table with other such rows (`among_records`), a row whose cells have an
/// entry on every line is one too.
fn records(own: &[&Piece], header: bool, among_records: bool) -> Option<Vec<usize>> {
    let (lines, level) = baselines(own);
    if lines < 2 {
        return None;
    }
    let mut cols: Vec<usize> = own.iter().map(|p| p.col).collect();
    cols.sort_unstable();
    cols.dedup();
    // Every piece with its baseline and how it starts.
    let mut read: Vec<(&Piece, usize, Start)> = Vec::new();
    for &c in &cols {
        let column: Vec<usize> = (0..own.len()).filter(|&i| own[i].col == c).collect();
        let how = starts(&column.iter().map(|&i| own[i]).collect::<Vec<_>>());
        read.extend(column.into_iter().zip(how).map(|(i, s)| (own[i], level[i], s)));
    }
    let on = |line: usize| read.iter().filter(move |(_, l, _)| *l == line).map(|(p, _, s)| (*p, *s));
    let figures = |line: usize| on(line).any(|(p, _)| is_figure(&p.text));
    let cells = |line: usize| on(line).count();
    let entry = |&line: &usize| {
        let text = |how: Start| on(line).filter(|(p, s)| *s == how && !is_figure(&p.text)).count();
        let list = on(line).filter(|(p, _)| is_list_item(&p.text)).count() > 1;
        let labels = !header || on(line).any(|(p, _)| p.col == 0);
        // Beside figures, a short text in a narrow column (a unit) only looks
        // wrapped.
        let starts = if figures(line) { 2 * text(Start::Runs) < cells(line) } else { labels && text(Start::Runs) + text(Start::Lower) == 0 && text(Start::Entry) > 0 };
        cells(line) > 1 && !list && starts
    };
    let entries: Vec<usize> = (0..lines).filter(entry).collect();
    let others = (1..lines).filter(|l| cells(*l) > 1 && !entries.contains(l)).count();
    // The entries are told apart by the first column, or by names beside a
    // column of figures. (Values alone, or words alone, under one label are its
    // own: an estimate and its error, a lesson with its room.)
    let all = |c: usize, figures: bool| {
        let mut held = read.iter().filter(|(p, l, _)| p.col == c && entries.contains(l));
        held.clone().count() >= MIN_STACK_LINES && held.all(|(p, ..)| is_figure(&p.text) == figures)
    };
    let first = read.iter().filter(|(p, l, _)| p.col == cols[0] && entries.contains(l)).count();
    let told_apart = first >= MIN_STACK_LINES || (cols.iter().any(|&c| all(c, false)) && cols.iter().any(|&c| all(c, true)));
    let stacked = entries.len() >= MIN_STACK_LINES && entries.len() > others && told_apart;
    // So are two lines when each has a label beside a value (not the bracketed
    // error of the value above it).
    let labelled = |line: &usize| {
        let label = |(p, s): &(&Piece, Start)| matches!(s, Start::Entry | Start::Lower) && !is_figure(&p.text);
        let value = |p: &Piece| is_figure(&p.text) && !p.text.starts_with(['(', '[']) && !DASHES.contains(&p.text.as_str());
        on(*line).find(label).is_some_and(|(l, _)| on(*line).any(|(p, _)| p.col > l.col && value(p)))
    };
    let pair = others == 0 && entries.iter().filter(|l| labelled(l)).count() >= 2;
    let in_step = among_records && !header && entries.len() == lines && read.iter().all(|(_, _, s)| *s == Start::Entry);
    if !(stacked || pair || in_step) {
        return None;
    }
    // A line of text alone is an item without values, unless it runs on.
    let alone = |line: usize| {
        let runs_on = |(p, s): (&Piece, Start)| match s {
            Start::Entry => false,
            Start::Forced => p.text.starts_with(|c: char| c.is_ascii_digit()),
            Start::Lower | Start::Runs => true,
        };
        cells(line) == 1 && !on(line).any(runs_on)
    };
    let first: Vec<usize> = (0..lines).filter(|l| *l == 0 || entries.contains(l) || alone(*l)).collect();
    Some(level.iter().map(|l| first.iter().filter(|f| *f <= l).count() - 1).collect())
}

/// The last of the rows from `row` on that cells with a stack of entries span,
/// most of them on the baselines of other cells' text. (A wrapped label beside
/// several rows is one text, set at its own pitch.)
fn stacked_rows(grid: &Grid, pieces: &[Piece], row: usize) -> usize {
    let beside = |p: &&&Piece| pieces.iter().any(|q| q.cell != p.cell && (q.y - p.y).abs() <= MAX_BASELINE_EM * p.size);
    let stack = |k: usize| {
        let Some(col) = pieces.iter().find(|p| p.cell == k).map(|p| p.col) else { return false };
        let own: Vec<&Piece> = pieces.iter().filter(|p| p.cell == k && p.col == col).collect();
        let level = own.iter().filter(beside).count();
        level >= MIN_STACK_LINES && 2 * level >= own.len() && starts(&own).iter().all(|s| *s == Start::Entry)
    };
    let mut last = row;
    for (k, cell) in grid.cells.iter().enumerate() {
        if (row..=last).contains(&cell.row0) && cell.row1 > last && stack(k) {
            last = cell.row1;
        }
    }
    last
}

/// Give each record of a drawn row that holds several a row of its own, and
/// return the number of rows. An error when the records also hold columns that
/// [`with_inner_columns`] could not part: the passes that read such columns
/// from the text alone do better.
pub(super) fn split_records(grid: &Grid, pieces: &mut [Piece]) -> Result<usize, String> {
    let header = pieces.iter().map(|p| p.row).min();
    let single = |p: &Piece| grid.cells[p.cell].row0 == grid.cells[p.cell].row1;
    let of_row = |row: usize| pieces.iter().filter(|p| p.row == row && single(p)).collect::<Vec<&Piece>>();
    let among_records = (0..grid.nrows()).any(|row| records(&of_row(row), Some(row) == header, false).is_some());
    let mut to = vec![0; pieces.len()];
    let mut n = 0;
    let mut row = 0;
    while row < grid.nrows() {
        let last = stacked_rows(grid, pieces, row);
        let at: Vec<usize> = (0..pieces.len()).filter(|&i| (row..=last).contains(&pieces[i].row)).collect();
        // A stack beside rows of other columns is their records as well.
        let whole = if last > row { records(&at.iter().map(|&i| &pieces[i]).collect::<Vec<_>>(), Some(row) == header, true) } else { None };
        let (own, record, next) = match whole {
            Some(record) => (at.clone(), Some(record), last + 1),
            None => {
                let own: Vec<usize> = (0..pieces.len()).filter(|&i| pieces[i].row == row && single(&pieces[i])).collect();
                let record = records(&of_row(row), Some(row) == header, among_records);
                (own, record, row + 1)
            }
        };
        let mut parted: Vec<usize> = own.iter().filter(|&&i| pieces[i].gap).map(|&i| pieces[i].col).collect();
        parted.sort_unstable();
        if record.is_some() && parted.windows(2).any(|w| w[0] == w[1]) {
            return Err("a drawn row holds several records of undrawn columns".to_string());
        }
        let record = record.unwrap_or_default();
        at.iter().filter(|&&i| pieces[i].row < next).for_each(|&i| to[i] = n);
        own.iter().zip(&record).for_each(|(&i, r)| to[i] = n + r);
        n += record.iter().max().map_or(1, |r| r + 1);
        row = next;
    }
    pieces.iter_mut().zip(to).for_each(|(p, row)| p.row = row);
    Ok(n)
}

#[cfg(test)]
#[path = "stacks_tests.rs"]
mod tests;
