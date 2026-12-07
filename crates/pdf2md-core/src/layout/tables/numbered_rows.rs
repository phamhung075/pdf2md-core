// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Line-number column of a statistical table.
//!
//! National-accounts and tax tables number every row ("1 Gross output", "2
//! Personal outlays", ...) in a column of its own left of the labels. Read as
//! part of the label, the number glues onto the label text and the table
//! loses its row references. When most of a table's value rows open with a
//! line number set off from the label, the numbers form their own first
//! column.
//!
//! The numbers also tell a wrapped label apart from a section label: a
//! numbered line without values whose next line carries the values but no
//! number is one row whose label wrapped ("22 Public outlays" over "on works
//! and services 1.0 2.0 ..."), so the lines are joined into that one row.

use super::leader_rows::{is_line_number_text, LeaderRow, LineNumber};
use super::rulers::line_words;
use crate::layout::glyph_stream::Span;

/// At least this share of the value rows must open with a line number.
const MIN_NUMBERED_SHARE: f64 = 0.75;
/// At least this many value rows must open with a line number.
const MIN_NUMBERED_ROWS: usize = 3;
/// A wrapped label runs over at most this many continuation lines.
const MAX_WRAP_CONTINUATIONS: usize = 2;

/// One table row: the line it came from and its cells (label column first).
pub(super) type Row = (usize, Vec<String>);

fn has_values(cells: &[String]) -> bool {
    cells.iter().skip(1).any(|c| !c.is_empty())
}

/// Line number of body row `i` (label column first), if its label opens with one.
fn number_of<'a>(rows: &'a [Option<LeaderRow>], body: &[Row], k: usize) -> Option<&'a LineNumber> {
    rows[body[k].0].as_ref()?.number.as_ref()
}

/// Whether a value row's label is nothing but its line number: the number
/// and values set vertically centred between the label's lines above and
/// below them.
/// The number must lie in the number column, left of `edge` (a footnote mark
/// raised onto the values' line sits further right, after the label).
fn bare_number(row: Option<&LeaderRow>, cells: &[String], edge: f64) -> bool {
    has_values(cells) && is_line_number_text(&cells[0]) && row.is_some_and(|r| r.label_x1 < edge)
}

/// Whether each value row of `body` is numbered: it opens with a line number
/// itself, or ends a wrapped label whose first line opens with one.
fn numbered_value_rows(rows: &[Option<LeaderRow>], body: &[Row], edge: f64) -> Vec<bool> {
    let mut out = Vec::new();
    let mut pending: Option<usize> = None;
    for (k, (_, cells)) in body.iter().enumerate() {
        let numbered = number_of(rows, body, k).is_some() || bare_number(rows[body[k].0].as_ref(), cells, edge);
        if has_values(cells) {
            out.push(numbered || pending.is_some_and(|p| k - p <= MAX_WRAP_CONTINUATIONS));
            pending = None;
        } else if numbered {
            pending = Some(k);
        }
    }
    out
}

/// Left edge of the label text after the numbers, when the body's value rows
/// carry a line-number column: enough of them are numbered and every number
/// lies left of every numbered label.
fn number_column_edge(rows: &[Option<LeaderRow>], body: &[Row]) -> Option<f64> {
    let numbers: Vec<&LineNumber> = (0..body.len()).filter_map(|k| number_of(rows, body, k)).collect();
    let rest = numbers.iter().map(|n| n.rest_x0).fold(f64::INFINITY, f64::min);
    let right = numbers.iter().map(|n| n.center).fold(f64::NEG_INFINITY, f64::max);
    if right >= rest {
        return None;
    }
    let flags = numbered_value_rows(rows, body, rest);
    let numbered = flags.iter().filter(|&&f| f).count();
    (numbered >= MIN_NUMBERED_ROWS && (numbered as f64) >= MIN_NUMBERED_SHARE * flags.len() as f64).then_some(rest)
}

/// A header row with its label-column text split at `edge`: words centred
/// left of it are the number column's header ("Line").
fn split_header(line: &[Span], cells: &[String], edge: f64, value_left: f64) -> Vec<String> {
    let (mut number, mut label): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for w in line_words(line).into_iter().filter(|w| w.x1 < value_left) {
        let side = if 0.5 * (w.x0 + w.x1) < edge { &mut number } else { &mut label };
        side.push(w.text);
    }
    let mut out = vec![number.join(" "), label.join(" ")];
    out.extend(cells.iter().skip(1).cloned());
    out
}

/// A body row with its line number moved into a column of its own.
fn split_body(row: Option<&LeaderRow>, cells: &[String], edge: f64) -> Vec<String> {
    let (number, label) = match row.and_then(|r| r.number.as_ref()) {
        Some(n) => (n.text.clone(), cells[0].strip_prefix(n.text.as_str()).unwrap_or(&cells[0]).trim().to_string()),
        None if bare_number(row, cells, edge) => (cells[0].trim().to_string(), String::new()),
        None => (String::new(), cells[0].clone()),
    };
    let mut out = vec![number, label];
    out.extend(cells.iter().skip(1).cloned());
    out
}

fn no_values(cells: &[String]) -> bool {
    cells.iter().skip(2).all(|c| c.is_empty())
}

fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

/// The label of a wrapped row from its lines' label parts, top to bottom; a
/// part without letters (a footnote mark raised onto the values' line) goes
/// last, after the words it marks.
fn joined_label<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let (words, marks): (Vec<&str>, Vec<&str>) = parts.filter(|t| !t.is_empty()).partition(|t| has_letters(t));
    words.into_iter().chain(marks).collect::<Vec<_>>().join(" ")
}

/// Index of the last line of the wrapped label starting at body row `k`, or
/// `None` when row `k` does not start one. The wrap runs from a numbered line
/// without values over unnumbered lines to the line carrying the values; when
/// that line holds values only (set vertically centred in the cell, at most a
/// footnote mark beside them), the label's remaining unnumbered lines below it
/// join too.
fn wrap_end(body: &[Row], k: usize) -> Option<usize> {
    let cells = &body[k].1;
    if cells[0].is_empty() || !no_values(cells) {
        return None;
    }
    let limit = body.len().min(k + 1 + MAX_WRAP_CONTINUATIONS);
    let values = (k + 1..limit).take_while(|&j| body[j].1[0].is_empty()).find(|&j| !no_values(&body[j].1))?;
    if has_letters(&body[values].1[1]) {
        return Some(values);
    }
    let tail = (values + 1..body.len().min(values + 1 + MAX_WRAP_CONTINUATIONS))
        .take_while(|&j| body[j].1[0].is_empty() && no_values(&body[j].1) && !body[j].1[1].is_empty())
        .count();
    Some(values + tail)
}

/// Whether body row `cells` (number column first) is an unnumbered label-only
/// line: one line of a wrapped label.
fn label_line(cells: &[String]) -> bool {
    cells[0].is_empty() && !cells[1].is_empty() && no_values(cells)
}

/// A numbered value row without label text takes its label from the
/// unnumbered label-only lines directly above and below it (number and values
/// set vertically centred in a cell whose label wraps around them). Returns
/// the index of the next unread body row.
fn centred_row(out: &mut Vec<Row>, body: &[Row], k: usize) -> usize {
    let mut row = body[k].clone();
    let mut label: Vec<String> = Vec::new();
    if out.last().is_some_and(|(_, c)| label_line(c)) {
        let (i, above) = out.pop().expect("checked above");
        label.push(above[1].clone());
        row.0 = i;
    }
    let below = (k + 1..body.len().min(k + 1 + MAX_WRAP_CONTINUATIONS)).take_while(|&j| label_line(&body[j].1)).count();
    label.extend(body[k + 1..=k + below].iter().map(|(_, c)| c[1].clone()));
    row.1[1] = joined_label(label.iter().map(String::as_str));
    out.push(row);
    k + below + 1
}

/// Body rows (number column first) with every wrapped label joined into the
/// row that carries its values.
fn join_wrapped(body: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::with_capacity(body.len());
    let mut k = 0usize;
    while k < body.len() {
        let cells = &body[k].1;
        if !cells[0].is_empty() && cells[1].is_empty() && !no_values(cells) {
            k = centred_row(&mut out, &body, k);
            continue;
        }
        match wrap_end(&body, k) {
            Some(e) => {
                let values = (k..=e).find(|&j| !no_values(&body[j].1)).unwrap_or(e);
                let mut row = body[values].1.clone();
                row[0] = body[k].1[0].clone();
                row[1] = joined_label(body[k..=e].iter().map(|(_, c)| c[1].as_str()));
                out.push((body[k].0, row));
                k = e + 1;
            }
            None => {
                out.push(body[k].clone());
                k += 1;
            }
        }
    }
    out
}

/// Split the line-number column off `header` and `body` (label column first)
/// when the body carries one, and join wrapped labels. Unchanged otherwise.
pub(super) fn apply_line_numbers(
    lines: &[Vec<Span>],
    rows: &[Option<LeaderRow>],
    header: Vec<Row>,
    body: Vec<Row>,
    value_left: f64,
) -> (Vec<Row>, Vec<Row>) {
    let Some(edge) = number_column_edge(rows, &body) else { return (header, body) };
    let header = header.into_iter().map(|(i, c)| (i, split_header(&lines[i], &c, edge, value_left))).collect();
    let body = body.into_iter().map(|(i, c)| (i, split_body(rows[i].as_ref(), &c, edge))).collect();
    (header, join_wrapped(body))
}

#[cfg(test)]
#[path = "numbered_rows_tests.rs"]
mod tests;
