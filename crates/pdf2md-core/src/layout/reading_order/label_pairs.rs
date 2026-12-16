// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labels with their values far to the right, which are rows and no columns.
//!
//! The totals of an invoice ("Subtotal:   $139.50") and its box of numbers and
//! dates leave a white corridor from top to bottom, just as two text columns
//! do. Read as columns, every label comes first and every amount after, and
//! no amount can be told to belong to its label any more.

use super::*;

/// Share of the right side's rows that must stand beside a row on the left.
const MIN_PAIRED_SHARE: f64 = 0.8;
/// Baselines this close, in em, are one row.
const ROW_TOL_EM: f64 = 0.25;
/// Values set flush right end within this many em of each other.
const FLUSH_TOL_EM: f64 = 0.3;
/// White that separates two words, in em.
const WORD_GAP_EM: f64 = 0.15;
/// A value is brief, and so is a label.
const MAX_VALUE_WORDS: usize = 4;
const MAX_LABEL_WORDS: usize = 8;
/// Half of the labels or more have at most this many words. The lines of a
/// narrow column of prose have more.
const USUAL_LABEL_WORDS: usize = 4;
/// Share of the rows from the first value to the last that must have one.
/// Line numbers and margin references stand beside some lines only.
const MIN_VALUED_SHARE: f64 = 0.6;
/// With this share of pairs alike (`1. Ada Holm | 11. Bo Lind`), the sides are
/// two lists.
const MAX_ALIKE_SHARE: f64 = 0.5;
/// A lone figure, its currency apart (`$ 139.50`).
const MAX_FIGURE_WORDS: usize = 2;

/// Fewest rows of figures that show the body of a table.
const MIN_FIGURE_ROWS: usize = 3;
/// Share of the labels with figures beside them; the others are headings.
const MIN_LABELS_WITH_FIGURES: f64 = 0.5;
/// A figure may carry a mark or a unit (`150e`, `3.2bn`).
const MAX_FIGURE_LETTERS: usize = 2;

/// The row's text, with a blank wherever white of a word space is left: some
/// producers draw every letter by itself.
fn text_of(row: &[Span]) -> String {
    let mut text = String::new();
    let mut end = f64::INFINITY;
    for s in row {
        if s.x - end > WORD_GAP_EM * s.size {
            text.push(' ');
        }
        text.push_str(&s.text);
        end = s.x + s.advance;
    }
    text
}

/// Words of the row; the dots of a leader are none.
fn words_of(row: &[Span]) -> usize {
    text_of(row).split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count()
}

/// The row with every run of letters as `a` and every run of digits as `9`.
fn shape_of(row: &[Span]) -> String {
    let mut shape = String::new();
    for c in text_of(row).trim().chars() {
        let class = match c {
            c if c.is_numeric() => '9',
            c if c.is_alphabetic() => 'a',
            c => c,
        };
        if !(matches!(class, '9' | 'a') && shape.ends_with(class)) {
            shape.push(class);
        }
    }
    shape
}

fn ink_of(row: &[Span]) -> (f64, f64) {
    let inked = || row.iter().filter(|s| !is_blank_span(s));
    (inked().map(|s| s.x).fold(f64::INFINITY, f64::min), inked().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max))
}

fn size_of(row: &[Span]) -> f64 {
    row.iter().map(|s| s.size).fold(0.1, f64::max)
}

/// Index of the row of `rows` nearest to the baseline of `value`, if it is on
/// the same one.
fn row_beside(rows: &[Vec<Span>], value: &[Span]) -> Option<usize> {
    let y = value.first()?.y;
    let off = |row: &Vec<Span>| row.first().map(|s| (s.y - y).abs());
    let near = rows.iter().enumerate().filter_map(|(i, row)| Some((i, off(row)?, size_of(row))));
    near.filter(|(_, off, size)| *off <= ROW_TOL_EM * size.max(size_of(value))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, ..)| i)
}

/// The rows on the right that hold ink, and each beside its row on the left.
#[allow(clippy::type_complexity)]
fn paired<'a>(left: &'a [Vec<Span>], right: &'a [Vec<Span>]) -> (Vec<&'a Vec<Span>>, Vec<(&'a Vec<Span>, &'a Vec<Span>)>) {
    let values: Vec<&Vec<Span>> = right.iter().filter(|r| r.iter().any(|s| !is_blank_span(s))).collect();
    let pairs: Vec<_> = values.iter().filter_map(|v| row_beside(left, v).map(|i| (&left[i], *v))).collect();
    let most = (pairs.len() as f64) >= MIN_PAIRED_SHARE * values.len() as f64;
    if most { (values, pairs) } else { (values, Vec::new()) }
}

fn has_rows_of_figures(left: &[Vec<Span>], right: &[Vec<Span>]) -> bool {
    let (values, pairs) = paired(left, right);
    are_rows_of_figures(left, &values, &pairs)
}

/// Whether the two sides of a split are labels and their values: the rows on
/// the right are brief values, each beside a brief label, and either they are
/// set flush right or the labels end in a colon. Two lists or address blocks
/// side by side are neither, though their baselines may match.
pub(super) fn are_label_pairs(left: &[Vec<Span>], right: &[Vec<Span>]) -> bool {
    let (values, pairs) = paired(left, right);
    if pairs.len() < 2 {
        return false;
    }
    if are_rows_of_figures(left, &values, &pairs) {
        return true;
    }
    if values.iter().any(|v| words_of(v) > MAX_VALUE_WORDS) || pairs.iter().any(|(l, _)| words_of(l) > MAX_LABEL_WORDS) {
        return false;
    }
    if is_prose_or_a_list(left, &pairs) {
        return false;
    }
    let colons = pairs.iter().filter(|(l, _)| text_of(l).trim_end().ends_with(':')).count();
    colons + 1 >= pairs.len() && colons >= 2 || flush_right(&values)
}

/// Whether the right side is the body of a table whose labels stand on the left:
/// figures alone, two or more in nearly every row. Such labels may be long.
fn are_rows_of_figures(left: &[Vec<Span>], values: &[&Vec<Span>], pairs: &[(&Vec<Span>, &Vec<Span>)]) -> bool {
    let words: Vec<String> = values.iter().flat_map(|v| text_of(v).split_whitespace().map(String::from).collect::<Vec<_>>()).collect();
    let has_digit = |w: &&String| w.chars().any(|c| c.is_ascii_digit());
    let letters = |w: &String| w.chars().filter(|c| c.is_alphabetic()).count();
    let of_digits = words.iter().filter(has_digit).count();
    let plain = words.iter().filter(has_digit).filter(|w| letters(w) == 0).count();
    let only_figures = words.iter().all(|w| letters(w) == 0 || has_digit(&w) && letters(w) <= MAX_FIGURE_LETTERS)
        && plain as f64 >= MIN_PAIRED_SHARE * of_digits as f64;
    let figures = |v: &Vec<Span>| text_of(v).split_whitespace().filter(|w| w.chars().any(|c| c.is_ascii_digit())).count();
    let many = values.iter().filter(|v| figures(v) >= 2).count();
    let long = pairs.iter().filter(|(l, _)| words_of(l) > MAX_LABEL_WORDS).count();
    pairs.len() >= MIN_FIGURE_ROWS
        && 2 * long <= pairs.len()
        && many as f64 >= MIN_PAIRED_SHARE * values.len() as f64
        && only_figures
        && valued_share(left, pairs) >= MIN_LABELS_WITH_FIGURES
}

/// Share of the left rows from the first pair to the last that have a value.
fn valued_share(left: &[Vec<Span>], pairs: &[(&Vec<Span>, &Vec<Span>)]) -> f64 {
    let ys = || pairs.iter().map(|(l, _)| l[0].y);
    let (top, bottom) = (ys().fold(f64::NEG_INFINITY, f64::max), ys().fold(f64::INFINITY, f64::min));
    let between = left.iter().filter(|l| l.first().is_some_and(|s| s.y <= top && s.y >= bottom)).count();
    pairs.len() as f64 / between.max(1) as f64
}

/// Whether the left side is a text of its own: lines of prose, rows that
/// mostly have nothing beside them, or a list like the one on the right.
fn is_prose_or_a_list(left: &[Vec<Span>], pairs: &[(&Vec<Span>, &Vec<Span>)]) -> bool {
    let share = |n: usize, of: usize| n as f64 / of.max(1) as f64;
    let long = pairs.iter().filter(|(l, _)| words_of(l) > USUAL_LABEL_WORDS).count();
    let alike = pairs.iter().filter(|(l, v)| shape_of(l) == shape_of(v)).count();
    valued_share(left, pairs) < MIN_VALUED_SHARE
        || 2 * long > pairs.len()
        || share(alike, pairs.len()) >= MAX_ALIKE_SHARE
}

/// Whether the values end at one edge while their lengths differ, or each is a
/// lone figure: a text column starts at one edge. At least half of them hold
/// figures, for an address can be set flush right too.
fn flush_right(values: &[&Vec<Span>]) -> bool {
    let tol = FLUSH_TOL_EM * values.iter().map(|v| size_of(v)).fold(0.1, f64::max);
    let spread = |edge: fn((f64, f64)) -> f64| {
        let edges = || values.iter().map(|v| edge(ink_of(v)));
        edges().fold(f64::NEG_INFINITY, f64::max) - edges().fold(f64::INFINITY, f64::min)
    };
    let has_digit = |v: &&Vec<Span>| text_of(v).chars().any(|c| c.is_ascii_digit());
    let figure = |v: &&Vec<Span>| words_of(v) <= MAX_FIGURE_WORDS && has_digit(v);
    let with_digits = values.iter().filter(|v| has_digit(v)).count();
    2 * with_digits >= values.len() && spread(|e| e.1) <= tol && (spread(|e| e.0) > tol || values.iter().all(figure))
}

/// The rows of a split put together again, top to bottom.
pub(super) fn rejoin_rows(left: Vec<Vec<Span>>, right: Vec<Vec<Span>>) -> Vec<Vec<Span>> {
    let mut rows = left;
    for value in right {
        match row_beside(&rows, &value) {
            Some(i) => rows[i].extend(value),
            None => rows.push(value),
        }
    }
    rows.iter_mut().for_each(|row| row.sort_by(|a, b| a.x.total_cmp(&b.x)));
    rows.sort_by(|a, b| b[0].y.total_cmp(&a[0].y));
    rows
}

/// `band` with the figures of a table back beside their labels, for the table
/// scanner: cut apart, the figures make a table without labels.
pub(super) fn keep_figure_rows(band: ColumnBand) -> ColumnBand {
    match band {
        ColumnBand::Columns { left, right } if has_rows_of_figures(&left, &right) => ColumnBand::Full(rejoin_rows(left, right)),
        band => band,
    }
}

/// `band` with every column of values back beside the labels it belongs to.
pub(super) fn keep_label_pairs(band: ColumnBand) -> ColumnBand {
    let columns = match band {
        ColumnBand::Full(_) => return band,
        ColumnBand::Columns { left, right } if !are_label_pairs(&left, &right) => return ColumnBand::Columns { left, right },
        ColumnBand::Columns { left, right } => vec![left, right],
        ColumnBand::Stacks(columns) => columns,
    };
    let mut kept: Vec<Vec<Vec<Span>>> = Vec::with_capacity(columns.len());
    for column in columns {
        match kept.pop() {
            Some(labels) if are_label_pairs(&labels, &column) => kept.push(rejoin_rows(labels, column)),
            before => {
                kept.extend(before);
                kept.push(column);
            }
        }
    }
    if kept.len() == 1 {
        return ColumnBand::Full(kept.remove(0));
    }
    ColumnBand::Stacks(kept)
}

#[cfg(test)]
#[path = "label_pairs_tests.rs"]
mod tests;
