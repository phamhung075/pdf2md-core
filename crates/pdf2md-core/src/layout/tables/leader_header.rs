// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header rows of a dot-leader statistical table.
//!
//! Above the value columns such a table carries one or two header lines: a
//! row with one label per column ("Q1 Q2 Q3 Q4 ... 2025 2026 2027"), often
//! under a row of group labels each centred over its group of columns
//! ("2025", "2026", "Year"). Their labels are short codes and years, never the
//! word-like labels the generic header attachment looks for, and they share
//! no edge with the right-aligned values, so they were left above the table
//! as loose lines.
//!
//! The group row follows the engine's colspan representation: each group
//! label sits in the first column of its span and the covered columns stay
//! empty, with the per-column row as the next table row.

use super::footnote_marks::{is_mark_only_line, is_raised_mark, PlacedWord};
use super::header_grid::baseline;
use super::header_rows::line_font_size;
use super::leader_rows::{is_value_text, leader_run, ValueColumn};
use super::rulers::{line_words, min_gutter_for, row_cells};
use crate::layout::glyph_stream::Span;

#[path = "leader_header_stacked.rs"]
mod stacked;

/// A drawn horizontal rule: `(y, x0, x1)`.
type Rule = (f64, f64, f64);

/// At most this many header lines over the value columns sit above the
/// table body.
const MAX_HEADER_LINES: usize = 3;
/// A stub-column label line in the header band marks a taller header: each
/// one allows this many more header lines over the value columns.
const STUB_EXTRA_HEADER_LINES: usize = 1;
/// At most this many stub-label lines (a label over the label column only,
/// set vertically centred in the header band) sit between header lines.
const MAX_STUB_LINES: usize = 1;
/// A header line sits at most this many em above the line below it (a blank
/// row between the header and the body included).
const MAX_HEADER_GAP_EM: f64 = 3.5;
/// A header cell holds at most this many words.
const MAX_HEADER_CELL_WORDS: usize = 4;
/// A per-column header row labels at least this fraction of the columns.
const MIN_COLUMN_ROW_FILL: f64 = 0.5;
/// Over columns set closer together than a column gutter, header labels are
/// separate cells when farther apart than this fraction of the narrowest gap
/// between two value columns.
const DENSE_HEADER_GAP_FRAC: f64 = 0.6;
/// A per-column label overhanging its slot into a gutter runs past its own
/// column's values by at most this many em.
const COLUMN_OVERHANG_MAX_EM: f64 = 0.5;

/// How one header line reads over the value columns.
pub(super) enum HeaderKind {
    /// One label per column (by column index).
    Columns(Vec<(usize, String)>),
    /// Group labels, each placed at the first column of its group.
    Groups(Vec<(usize, String)>),
}

/// Column slot boundaries: halfway across each gutter between two columns.
fn slot_bounds(cols: &[ValueColumn]) -> Vec<f64> {
    cols.windows(2).map(|p| 0.5 * (p[0].x1 + p[1].x0)).collect()
}

/// The column a header cell spanning `x0..x1` labels: the slot its centre
/// falls in, when the cell lies inside that slot, or when it overhangs the
/// slot into a narrow gutter, past its own column's values by at most
/// [`COLUMN_OVERHANG_MAX_EM`] of the line's `size`, and over no other
/// column's ("Philadelphia" a glyph wider than its column). A cell over two
/// columns' values, or running far past its column (into a wide gutter),
/// labels no single column.
fn column_slot(x0: f64, x1: f64, cols: &[ValueColumn], bounds: &[f64], size: f64) -> Option<usize> {
    let slot = bounds.iter().take_while(|&&b| 0.5 * (x0 + x1) >= b).count();
    let lo = if slot == 0 { f64::NEG_INFINITY } else { bounds[slot - 1] };
    let hi = bounds.get(slot).copied().unwrap_or(f64::INFINITY);
    let over = |c: &ValueColumn| x0 < c.x1 && x1 > c.x0;
    let overhang = (cols[slot].x0 - x0).max(x1 - cols[slot].x1);
    let only_own = overhang <= COLUMN_OVERHANG_MAX_EM * size && cols.iter().enumerate().all(|(k, c)| k == slot || !over(c));
    ((x0 >= lo && x1 <= hi) || only_own).then_some(slot)
}

/// The cells as one label per column: every cell labels a single column
/// ([`column_slot`]), no column is labelled twice, and enough columns are
/// labelled.
fn as_column_row(cells: &[(f64, f64, String)], cols: &[ValueColumn], size: f64) -> Option<Vec<(usize, String)>> {
    let bounds = slot_bounds(cols);
    let mut out: Vec<(usize, String)> = Vec::new();
    for (x0, x1, text) in cells {
        let slot = column_slot(*x0, *x1, cols, &bounds, size)?;
        if out.iter().any(|(c, _)| *c == slot) {
            return None;
        }
        out.push((slot, text.clone()));
    }
    let need = (MIN_COLUMN_ROW_FILL * cols.len() as f64).ceil() as usize;
    (out.len() >= need).then_some(out)
}

/// First column of each group when the groups tile the columns left to
/// right and each label is centred on its own group: every group ends at the
/// column that best centres its span under its label, the last one at the last
/// column, and every label lies within half a column pitch of its span's
/// centre. `None` when the labels do not tile the columns that way.
fn tiled_groups(centers: &[f64], cols: &[ValueColumn]) -> Option<Vec<usize>> {
    let n = cols.len();
    let pitch = (cols[n - 1].x1 - cols[0].x0) / n as f64;
    let mut firsts = Vec::with_capacity(centers.len());
    let mut s = 0usize;
    for (g, &c) in centers.iter().enumerate() {
        if s >= n {
            return None;
        }
        let off = |e: usize| (0.5 * (cols[s].x0 + cols[e].x1) - c).abs();
        let e = if g + 1 == centers.len() {
            n - 1
        } else {
            (s..n).min_by(|&a, &b| off(a).partial_cmp(&off(b)).unwrap_or(std::cmp::Ordering::Equal))?
        };
        if off(e) > 0.5 * pitch {
            return None;
        }
        firsts.push(s);
        s = e + 1;
    }
    Some(firsts)
}

/// First column of each group when every column joins the group whose label
/// centre is nearest its own; each label must get a column and lie within its
/// group's extent.
fn nearest_groups(centers: &[f64], cols: &[ValueColumn]) -> Option<Vec<usize>> {
    let group_of: Vec<usize> = cols
        .iter()
        .map(|c| {
            (0..centers.len())
                .min_by(|&a, &b| {
                    let (da, db) = ((centers[a] - c.center()).abs(), (centers[b] - c.center()).abs());
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap_or(0)
        })
        .collect();
    centers
        .iter()
        .enumerate()
        .map(|(g, &c)| {
            let members: Vec<usize> = (0..cols.len()).filter(|&k| group_of[k] == g).collect();
            let (first, last) = (*members.first()?, *members.last()?);
            (c >= cols[first].x0 && c <= cols[last].x1).then_some(first)
        })
        .collect()
}

/// The cells as group labels, each placed at the first column of its group:
/// groups tiling the columns under centred labels when they do
/// ([`tiled_groups`]), else nearest-centre groups ([`nearest_groups`]); a
/// lone off-centre label labels the column under it.
fn as_group_row(cells: &[(f64, f64, String)], cols: &[ValueColumn]) -> Option<Vec<(usize, String)>> {
    if cells.is_empty() || cells.len() >= cols.len() {
        return None;
    }
    let centers: Vec<f64> = cells.iter().map(|(x0, x1, _)| 0.5 * (x0 + x1)).collect();
    // A lone label spans every column only when centred over them; one set
    // off-centre (a "Line" label over the right number column) labels the
    // column under it.
    let lone = || {
        let bounds = slot_bounds(cols);
        Some(vec![bounds.iter().take_while(|&&b| centers[0] >= b).count()])
    };
    let firsts = match centers.len() {
        1 => tiled_groups(&centers, cols).or_else(lone)?,
        _ => tiled_groups(&centers, cols).or_else(|| nearest_groups(&centers, cols))?,
    };
    Some(firsts.into_iter().zip(cells.iter().map(|(_, _, t)| t.clone())).collect())
}

/// A rule under a group label (the line marking the columns it spans) lies
/// at most this many em below the label's baseline, and not above it.
const SPANNER_RULE_MAX_DROP_EM: f64 = 1.0;
/// Rules at one height whose ends lie closer than this are one rule broken
/// at cell edges (a ruled grid row), not a spanner's own rule.
const RULE_JOIN_TOL_PT: f64 = 1.0;

/// Is `rule` continued by another rule at its height, end to end?
fn is_continued(rule: &Rule, rules: &[Rule]) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= RULE_JOIN_TOL_PT;
    rules.iter().any(|o| near(o.0, rule.0) && (near(o.1, rule.2) || near(o.2, rule.1)))
}

/// The drawn rule right under a group label spanning `x0..x1` on a line with
/// baseline `y`: the closest one below within [`SPANNER_RULE_MAX_DROP_EM`]
/// that runs under the whole label and stands on its own (see
/// [`is_continued`]).
fn rule_under(rules: &[Rule], x0: f64, x1: f64, y: f64, size: f64) -> Option<Rule> {
    rules
        .iter()
        .filter(|r| r.0 <= y && r.0 >= y - SPANNER_RULE_MAX_DROP_EM * size && r.1 <= x0 && x1 <= r.2)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|r| !is_continued(r, rules))
        .copied()
}

/// The cells as group labels placed by the rules drawn under them: each label
/// spans the columns whose centres lie on its own rule and sits in the first
/// of them. A statistical release draws such a rule under a year spanning
/// only some columns (`2025` over `Q3 Q4`, none over the annual columns),
/// which no tiling of all the columns by the labels reads. `None` unless
/// every label has a rule of its own (one rule under two labels places
/// neither) over at least one column but not all of them (a rule across the
/// whole table is the header's own rule, not a spanner's).
fn ruled_group_row(cells: &[(f64, f64, String)], cols: &[ValueColumn], rules: &[Rule], y: f64, size: f64) -> Option<Vec<(usize, String)>> {
    let centers: Vec<f64> = cells.iter().map(|(x0, x1, _)| 0.5 * (x0 + x1)).collect();
    let mut out: Vec<(usize, String)> = Vec::with_capacity(cells.len());
    for (k, (x0, x1, text)) in cells.iter().enumerate() {
        let rule = rule_under(rules, *x0, *x1, y, size)?;
        let on_rule = |c: f64| rule.1 <= c && c <= rule.2;
        if centers.iter().enumerate().any(|(o, &c)| o != k && on_rule(c)) || cols.iter().all(|col| on_rule(col.center())) {
            return None;
        }
        out.push((cols.iter().position(|col| on_rule(col.center()))?, text.clone()));
    }
    Some(out)
}

/// Narrowest gap between two neighbouring value columns.
fn narrowest_column_gap(cols: &[ValueColumn]) -> Option<f64> {
    cols.windows(2).map(|p| p[1].x0 - p[0].x1).filter(|g| *g > 0.0).min_by(|a, b| a.total_cmp(b))
}

/// Whether header cell `text` is a label: words or a year, not a figure.
fn label_like(text: &str) -> bool {
    !is_value_text(text) || crate::models::year_header::is_year(text)
}

/// Read `line` as a header line over `cols` with cells split at `split`; the
/// value area starts a column `gutter` left of the first column. Group
/// labels over drawn `rules` are placed by them (see [`ruled_group_row`]).
fn header_line_at(line: &[Span], cols: &[ValueColumn], split: f64, gutter: f64, rules: &[Rule]) -> Option<(String, HeaderKind)> {
    let value_left = cols.first()?.x0 - gutter;
    let mut label: Vec<String> = Vec::new();
    let mut cells: Vec<(f64, f64, String)> = Vec::new();
    for (x0, x1, text) in row_cells(&line_words(line), split) {
        if leader_run(&text).is_some() || text.split_whitespace().count() > MAX_HEADER_CELL_WORDS {
            return None;
        }
        if x1 < value_left {
            label.push(text);
        } else if x0 >= value_left {
            cells.push((x0, x1, text));
        } else {
            return None;
        }
    }
    if cells.is_empty() {
        return None;
    }
    let ruled = || {
        let y = baseline(line)?;
        ruled_group_row(&cells, cols, rules, y, line_font_size(line))
    };
    let kind = match as_column_row(&cells, cols, line_font_size(line)) {
        Some(row) => HeaderKind::Columns(row),
        None => HeaderKind::Groups(ruled().or_else(|| as_group_row(&cells, cols))?),
    };
    Some((label.join(" "), kind))
}

/// Read `line` as a header line over `cols`: label-column text (wholly left
/// of the value area) and value-area cells. `None` when a cell straddles the
/// value area's edge, carries a leader or is too long, or the value-area cells
/// read neither as a per-column row nor as a group row. Over columns set
/// tighter than a column gutter, neighbouring labels sit closer than one too
/// ("2022 2023" over two adjacent columns, which a gutter-wide split reads as
/// one group label), so the line is read first with cells split at a fraction
/// of the narrowest column gap, and at the gutter when that does not read.
pub(super) fn header_line(line: &[Span], cols: &[ValueColumn]) -> Option<(String, HeaderKind)> {
    ruled_header_line(line, cols, &[])
}

/// [`header_line`], with group labels placed by the `rules` drawn under them.
fn ruled_header_line(line: &[Span], cols: &[ValueColumn], rules: &[Rule]) -> Option<(String, HeaderKind)> {
    let gutter = min_gutter_for(line_font_size(line));
    let dense = narrowest_column_gap(cols).map(|g| DENSE_HEADER_GAP_FRAC * g).filter(|&d| d < gutter);
    dense
        .and_then(|d| header_line_at(line, cols, d, gutter, rules))
        .or_else(|| header_line_at(line, cols, gutter, gutter, rules))
}

/// A span placed on its visual line, for the raised-mark test.
fn placed(s: &Span) -> PlacedWord<'_> {
    PlacedWord { text: s.text.trim(), x0: s.x, x1: s.x + s.advance, y: s.y, size: s.size }
}

/// `row` (the header row read from `labels`) with the marks of the mark-only
/// line `marks` right above it glued to the labels they are raised on, as
/// the cell builders glue a mark on its label's own line (the footnote pass
/// renders it). `None` unless every mark sits on a label of `row`.
fn with_marks_glued(marks: &[Span], labels: &[Span], row: &[String], cols: &[ValueColumn]) -> Option<Vec<String>> {
    if !is_mark_only_line(marks) {
        return None;
    }
    let bounds = slot_bounds(cols);
    let value_left = cols.first()?.x0;
    let mut out = row.to_vec();
    for mark in marks.iter().filter(|s| !s.text.trim().is_empty()) {
        let base = labels.iter().find(|b| !b.text.trim().is_empty() && is_raised_mark(&placed(mark), &placed(b)))?;
        let center = base.x + 0.5 * base.advance;
        let cell = if base.x + base.advance < value_left { 0 } else { 1 + bounds.iter().take_while(|&&b| center >= b).count() };
        let word = base.text.split_whitespace().last()?;
        let target = out.get_mut(cell).filter(|c| c.split_whitespace().last() == Some(word))?;
        target.push_str(mark.text.trim());
    }
    Some(out)
}

/// The text of `line` when it is a stub-column label: short words wholly
/// left of the value area, no leader.
fn stub_label(line: &[Span], cols: &[ValueColumn]) -> Option<String> {
    let value_left = cols.first()?.x0 - min_gutter_for(line_font_size(line));
    let words = line_words(line);
    let text = words.iter().map(|w| w.text.trim()).collect::<Vec<_>>().join(" ");
    let fits = !words.is_empty() && words.iter().all(|w| w.x1 < value_left);
    (fits && leader_run(&text).is_none() && text.split_whitespace().count() <= MAX_HEADER_CELL_WORDS).then_some(text)
}

/// The header lines directly above line `first`, top to bottom, as
/// `(line index, row)` where a row holds the label column then one cell per
/// value column. At most one per-column row of data-like labels, the lowest;
/// above it group rows, and per-column rows of years or words only ("2024
/// 2025" over "(1) (2)"), never a row of figures (the last row of a table
/// above). A stub-column label line between two header lines is a header
/// row of its own (label column only); one with no header line above it is
/// a caption or note and ends the header.
#[cfg(test)]
pub(super) fn leader_header_rows(lines: &[Vec<Span>], first: usize, cols: &[ValueColumn]) -> Vec<(usize, Vec<String>)> {
    ruled_leader_header_rows(lines, first, cols, &[])
}

/// [`leader_header_rows`], with group labels placed by the `rules` drawn
/// under them. A mark-only line right above a header row (raised marks the
/// line builder set apart) joins that row, which then starts at the marks'
/// line.
#[cfg(test)]
pub(super) fn ruled_leader_header_rows(lines: &[Vec<Span>], first: usize, cols: &[ValueColumn], rules: &[Rule]) -> Vec<(usize, Vec<String>)> {
    ruled_leader_header_band(lines, first, cols, rules).0
}

/// [`ruled_leader_header_rows`], and the first line of the header band: the
/// first row's line, or the upper line of a stacked label joined into it
/// (see [`stacked::join_stacked_labels`]).
pub(super) fn ruled_leader_header_band(lines: &[Vec<Span>], first: usize, cols: &[ValueColumn], rules: &[Rule]) -> (Vec<(usize, Vec<String>)>, Option<usize>) {
    let mut found: Vec<(usize, Vec<String>)> = Vec::new();
    let mut stubs: Vec<(usize, Vec<String>)> = Vec::new();
    let mut seen_columns = false;
    let mut below = first;
    while found.len() - stubs.len() < MAX_HEADER_LINES + STUB_EXTRA_HEADER_LINES * stubs.len() && below > 0 {
        let j = below - 1;
        let (Some(top), Some(next)) = (lines[j].first(), lines[below].first()) else { break };
        let gap = top.y - next.y;
        let size = line_font_size(&lines[j]).max(line_font_size(&lines[below]));
        if !(gap > 0.0 && gap <= MAX_HEADER_GAP_EM * size) {
            break;
        }
        let marked = found
            .last()
            .filter(|(i, _)| *i == below && !stubs.iter().any(|(s, _)| s == i))
            .and_then(|(_, row)| with_marks_glued(&lines[j], &lines[below], row, cols));
        if let Some(row) = marked {
            *found.last_mut().expect("checked above") = (j, row);
            below = j;
            continue;
        }
        let Some((label, kind)) = ruled_header_line(&lines[j], cols, rules) else {
            match stub_label(&lines[j], cols) {
                Some(text) if !found.is_empty() && stubs.len() < MAX_STUB_LINES => {
                    let mut row = vec![String::new(); cols.len() + 1];
                    row[0] = text;
                    stubs.push((j, row.clone()));
                    found.push((j, row));
                    below = j;
                    continue;
                }
                _ => break,
            }
        };
        let placed = match kind {
            HeaderKind::Columns(ref p) if seen_columns && !p.iter().all(|(_, t)| label_like(t)) => break,
            HeaderKind::Columns(p) => {
                seen_columns = true;
                p
            }
            HeaderKind::Groups(p) => p,
        };
        let mut row = vec![String::new(); cols.len() + 1];
        row[0] = label;
        for (c, text) in placed {
            row[c + 1] = text;
        }
        found.push((j, row));
        below = j;
    }
    // A stub line with no header line above it is not part of the header.
    while found.last().is_some_and(|(j, _)| stubs.iter().any(|(s, _)| s == j)) {
        found.pop();
    }
    found.reverse();
    let top = found.first().map(|(i, _)| *i);
    (stacked::join_stacked_labels(lines, found, cols), top)
}

#[cfg(test)]
#[path = "leader_header_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "leader_header_stacked_tests.rs"]
mod stacked_tests;
