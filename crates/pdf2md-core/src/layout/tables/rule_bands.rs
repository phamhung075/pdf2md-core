// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Row-ruled tables: a grid whose rows are separated by thin horizontal rules
//! that all span the same frame (central-bank and statistical-report style).
//!
//! The rules state the row structure exactly: the band between two consecutive
//! rules is one logical row, however many visual lines it holds. The ruler scan
//! cannot see that. A header band whose labels wrap over two or three lines and
//! are centred vertically interleaves its lines (`Growth,` / `Outstanding` /
//! `Item 2023:Q2` / `(billions)` / `(percent)`), so it is either split off as a
//! table of its own with the label column lost, or fused into the body with
//! value columns merged; a blank spacer band or a label-only section band then
//! splits the body in two, and a mid-table sub-header band is emitted as loose
//! text.
//!
//! This pass rebuilds such a region from its rule bands when the generic passes
//! left it fragmented: one row per non-empty band, the header band folded into
//! one header row (its wrapped lines joined with a space), columns read from
//! the body bands' own cells. A region the generic passes already recovered as
//! one table is left alone.

#[path = "rule_bands_two_column.rs"]
mod two_column;

use super::rulers::{line_words, min_gutter_for, row_cells, TableHit};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

/// A rule narrower than this is an underline or a cell edge, not a row rule.
const MIN_RULE_WIDTH_PT: f64 = 120.0;
/// Rules whose `y` differ by at most this are one rule stroked twice.
const SAME_RULE_Y_PT: f64 = 0.75;
/// Row rules of one table start and end within this distance of each other.
const EXTENT_TOL_PT: f64 = 2.0;
/// A row-ruled table draws at least this many rules.
const MIN_FAMILY_RULES: usize = 4;
/// The header band holds at most this many visual lines (three wrapped label
/// lines per column, interleaved by vertical centring).
const MAX_HEADER_BAND_LINES: usize = 6;
/// A body band (one row) holds at most this many visual lines; more is a note
/// block or prose framed by the same box.
const MAX_BODY_BAND_LINES: usize = 3;
/// The grid has at least this many columns.
const MIN_COLS: usize = 3;
/// At least this many single-line body bands state every column.
const MIN_FULL_ROWS: usize = 3;
/// A first band set this much larger than the body is a heading framed by the
/// same rules, not the table's header band.
const HEADING_SIZE_RATIO: f64 = 1.15;
/// A header band maps its labels to at least this many columns; fewer is a
/// caption or heading band.
const MIN_HEADER_COLS: usize = 2;
/// A header cell overlapping at least this many columns is a group label
/// centred over them: its own header row.
const GROUP_SPAN_COLS: usize = 2;

/// One row rule: `y`, `x0`, `x1`.
type Rule = (f64, f64, f64);
/// A gutter-separated cell: `x0`, `x1`, text.
type Cell = (f64, f64, String);

/// Baseline of a visual line: the `y` of its largest-size span (a raised
/// footnote marker never sets it).
pub(super) fn baseline(line: &[Span]) -> Option<f64> {
    line.iter()
        .filter(|s| !s.text.trim().is_empty())
        .max_by(|a, b| a.size.partial_cmp(&b.size).unwrap_or(std::cmp::Ordering::Equal))
        .map(|s| s.y)
}

/// Long horizontal rules, top to bottom, with double strokes merged.
fn row_rules(segs: &[(f64, f64, f64)]) -> Vec<Rule> {
    let mut rules: Vec<Rule> = segs
        .iter()
        .filter(|&&(_, x0, x1)| x1 - x0 >= MIN_RULE_WIDTH_PT)
        .copied()
        .collect();
    rules.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Rule> = Vec::new();
    for r in rules {
        match out.last_mut() {
            Some(last) if (last.0 - r.0).abs() <= SAME_RULE_Y_PT && same_extent(last, &r) => {}
            _ => out.push(r),
        }
    }
    out
}

fn same_extent(a: &Rule, b: &Rule) -> bool {
    (a.1 - b.1).abs() <= EXTENT_TOL_PT && (a.2 - b.2).abs() <= EXTENT_TOL_PT
}

/// Rules sharing one frame extent, each family top to bottom.
fn rule_families(rules: &[Rule]) -> Vec<Vec<Rule>> {
    let mut families: Vec<Vec<Rule>> = Vec::new();
    for r in rules {
        match families.iter_mut().find(|f| same_extent(&f[0], r)) {
            Some(f) => f.push(*r),
            None => families.push(vec![*r]),
        }
    }
    families.retain(|f| f.len() >= MIN_FAMILY_RULES);
    families
}

/// The line's cells inside the frame's x-range.
fn frame_cells(line: &[Span], x0: f64, x1: f64) -> Vec<Cell> {
    let inside: Vec<Span> = line
        .iter()
        .filter(|s| s.x >= x0 - EXTENT_TOL_PT && s.x + s.advance <= x1 + EXTENT_TOL_PT)
        .cloned()
        .collect();
    let size = inside.iter().map(|s| s.size).fold(0.0, f64::max).max(1.0);
    row_cells(&line_words(&inside), min_gutter_for(size))
}

/// One band between two rules: its visual lines (indices) and their cells.
struct Band {
    top: f64,
    bottom: f64,
    lines: Vec<usize>,
    cells: Vec<Vec<Cell>>,
    /// Largest font size among the band's spans inside the frame.
    size: f64,
}

fn bands_of(lines: &[Vec<Span>], family: &[Rule]) -> Vec<Band> {
    let (x0, x1) = (family[0].1, family[0].2);
    family
        .windows(2)
        .map(|w| {
            let (top, bottom) = (w[0].0, w[1].0);
            let mut band = Band { top, bottom, lines: Vec::new(), cells: Vec::new(), size: 0.0 };
            for (i, line) in lines.iter().enumerate() {
                let Some(y) = baseline(line) else { continue };
                if y >= top || y <= bottom {
                    continue;
                }
                let cells = frame_cells(line, x0, x1);
                if !cells.is_empty() {
                    let inside = line.iter().filter(|s| s.x >= x0 - EXTENT_TOL_PT && s.x + s.advance <= x1 + EXTENT_TOL_PT);
                    band.size = inside.map(|s| s.size).fold(band.size, f64::max);
                    band.lines.push(i);
                    band.cells.push(cells);
                }
            }
            band
        })
        .collect()
}

/// Maximal runs of consecutive bands that read as table rows: the first holds
/// at most [`MAX_HEADER_BAND_LINES`] lines, every later one at most
/// [`MAX_BODY_BAND_LINES`]. Empty bands (spacers) never open a run.
fn row_runs(bands: &[Band]) -> Vec<std::ops::Range<usize>> {
    let mut runs = Vec::new();
    let mut k = 0;
    while k < bands.len() {
        let first = &bands[k];
        if first.lines.is_empty() || first.lines.len() > MAX_HEADER_BAND_LINES {
            k += 1;
            continue;
        }
        let mut end = k + 1;
        while end < bands.len() && bands[end].lines.len() <= MAX_BODY_BAND_LINES {
            end += 1;
        }
        while end > k + 1 && bands[end - 1].lines.is_empty() {
            end -= 1;
        }
        runs.push(k..end);
        k = end;
    }
    runs
}

/// Columns as the union of the cell intervals of the single-line bands that
/// state the modal (and largest-agreeing) cell count. `None` when too few
/// bands state every column or their cells do not line up into that many
/// disjoint intervals.
fn columns(bands: &[Band], min_cols: usize) -> Option<Vec<(f64, f64)>> {
    let full: Vec<&Vec<Cell>> = bands
        .iter()
        .filter(|b| b.lines.len() == 1 && b.cells[0].len() >= min_cols)
        .map(|b| &b.cells[0])
        .collect();
    let max_cols = full.iter().map(|c| c.len()).max()?;
    let rows: Vec<&Vec<Cell>> = full.into_iter().filter(|c| c.len() == max_cols).collect();
    if rows.len() < MIN_FULL_ROWS {
        return None;
    }
    let mut spans: Vec<(f64, f64)> = rows.iter().flat_map(|c| c.iter().map(|(a, b, _)| (*a, *b))).collect();
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut cols: Vec<(f64, f64)> = Vec::new();
    for (a, b) in spans {
        match cols.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => cols.push((a, b)),
        }
    }
    (cols.len() == max_cols).then_some(cols)
}

fn overlap(cell: &Cell, col: (f64, f64)) -> f64 {
    (cell.1.min(col.1) - cell.0.max(col.0)).max(0.0)
}

/// The column a cell belongs to: the one it overlaps most, else the nearest.
/// `None` for a cell that overlaps two columns when `strict` (a body cell
/// crossing a column is prose, not a table row).
pub(super) fn column_of(cell: &Cell, cols: &[(f64, f64)], strict: bool) -> Option<usize> {
    let overlaps: Vec<f64> = cols.iter().map(|&c| overlap(cell, c)).collect();
    if strict && overlaps.iter().filter(|&&o| o > 0.0).count() > 1 {
        return None;
    }
    let best = (0..cols.len()).max_by(|&a, &b| overlaps[a].partial_cmp(&overlaps[b]).unwrap_or(std::cmp::Ordering::Equal))?;
    if overlaps[best] > 0.0 {
        return Some(best);
    }
    let dist = |c: (f64, f64)| (c.0 - cell.1).max(cell.0 - c.1).max(0.0);
    (0..cols.len()).min_by(|&a, &b| dist(cols[a]).partial_cmp(&dist(cols[b])).unwrap_or(std::cmp::Ordering::Equal))
}

/// One band as one row: every cell in its column, a column's lines joined top
/// to bottom with a space. `None` when a body cell crosses two columns.
fn band_row(band: &Band, cols: &[(f64, f64)], strict: bool) -> Option<Vec<String>> {
    let mut row = vec![String::new(); cols.len()];
    for cells in &band.cells {
        for cell in cells {
            let c = column_of(cell, cols, strict)?;
            if !row[c].is_empty() {
                row[c].push(' ');
            }
            row[c].push_str(cell.2.trim());
        }
    }
    Some(row)
}

/// Columns a cell overlaps.
pub(super) fn spanned(cell: &Cell, cols: &[(f64, f64)]) -> Vec<usize> {
    (0..cols.len()).filter(|&c| overlap(cell, cols[c]) > 0.0).collect()
}

/// The header band as header rows, top to bottom. A line holding a group label
/// (a cell overlapping [`GROUP_SPAN_COLS`] or more columns) is its own row,
/// each label in the first column it spans and the covered columns empty (the
/// engine's colspan form); the other lines wrap inside their columns and are
/// joined into one row.
fn header_rows(band: &Band, cols: &[(f64, f64)]) -> Option<Vec<Vec<String>>> {
    let is_group = |cells: &Vec<Cell>| cells.iter().any(|c| spanned(c, cols).len() >= GROUP_SPAN_COLS);
    let mut rows = Vec::new();
    for cells in band.cells.iter().filter(|c| is_group(c)) {
        let mut row = vec![String::new(); cols.len()];
        for cell in cells {
            let c = spanned(cell, cols).first().copied().or_else(|| column_of(cell, cols, false))?;
            if !row[c].is_empty() {
                row[c].push(' ');
            }
            row[c].push_str(cell.2.trim());
        }
        rows.push(row);
    }
    let rest = Band {
        top: band.top,
        bottom: band.bottom,
        lines: Vec::new(),
        cells: band.cells.iter().filter(|c| !is_group(c)).cloned().collect(),
        size: band.size,
    };
    if !rest.cells.is_empty() {
        rows.push(band_row(&rest, cols, false)?);
    }
    Some(rows)
}

/// Does a value-free first band read as the table's header: set no larger
/// than the body, its labels spread over at least [`MIN_HEADER_COLS`] columns?
/// A heading or caption framed by the table's rules does not.
fn fits_as_header(band: &Band, body: &[Band], cols: &[(f64, f64)]) -> bool {
    let body_size = body.iter().map(|b| b.size).fold(0.0, f64::max);
    if body_size > 0.0 && band.size > body_size * HEADING_SIZE_RATIO {
        return false;
    }
    let mut used: Vec<usize> = band.cells.iter().flatten().filter_map(|c| column_of(c, cols, false)).collect();
    used.sort_unstable();
    used.dedup();
    used.len() >= MIN_HEADER_COLS
}

/// A value cell: digits with number punctuation, a leading sign allowed.
pub(super) fn is_value(text: &str) -> bool {
    let t = text.trim().trim_start_matches(['-', '−', '+', '(']).trim_end_matches([')', '%']);
    t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
}

/// The table one run of bands describes.
fn run_table(bands: &[Band], family: &[Rule]) -> Option<TableHit> {
    let header = !bands[0].cells.iter().flatten().any(|c| is_value(&c.2));
    let (cols, two_col) = match columns(bands, MIN_COLS) {
        Some(cols) => (cols, false),
        // A two-column list must open with its header band (checked below).
        None if header => (columns(bands, two_column::COLS).filter(|c| c.len() == two_column::COLS)?, true),
        None => return None,
    };
    if header && !fits_as_header(&bands[0], &bands[1..], &cols) {
        if two_col {
            return None;
        }
        // A heading between the rules above the table: start at the next band.
        let next = bands.iter().skip(1).position(|b| !b.lines.is_empty())? + 1;
        return run_table(&bands[next..], &family[next..]);
    }
    let mut rows: Vec<Vec<String>> = if header { header_rows(&bands[0], &cols)? } else { Vec::new() };
    let mut used = usize::from(header);
    for (k, band) in bands.iter().enumerate().skip(used) {
        if band.lines.is_empty() {
            used = k + 1;
            continue;
        }
        let Some(row) = band_row(band, &cols, true) else { break };
        rows.push(row);
        used = k + 1;
    }
    let used = &bands[..used];
    if rows.len() < MIN_FULL_ROWS + usize::from(header) {
        return None;
    }
    if two_col && !two_column::reads_as_list_table(&rows) {
        return None;
    }
    let start = used.iter().flat_map(|b| b.lines.iter()).min().copied()?;
    let end = used.iter().flat_map(|b| b.lines.iter()).max().copied()?;
    let bottom = used.iter().rev().find(|b| !b.lines.is_empty())?.bottom;
    Some(TableHit {
        start,
        end,
        rows,
        bbox: BoundingBox::new(family[0].1, bottom, family[0].2, used[0].top),
    })
}

/// Does a hit share the region's lines and frame? A hit wholly beside the
/// frame (a table set side by side with it on the same lines) does not; a
/// hit without a horizontal extent is assumed to.
fn shares_region(h: &TableHit, table: &TableHit) -> bool {
    let (b, f) = (&h.bbox, &table.bbox);
    let beside = b.x1 > b.x0 && (b.x1 < f.x0 - EXTENT_TOL_PT || b.x0 > f.x1 + EXTENT_TOL_PT);
    h.start <= table.end && table.start <= h.end && !beside
}

/// Did the generic passes leave the region fragmented? Only real evidence
/// counts: two or more hits inside it, a value-bearing band line no hit
/// claims, or no hit with the bands' column count. A label line the generic
/// result left outside an otherwise whole table (a group label, a heading) is
/// not evidence: rebuilding would only move it.
fn is_fragmented(hits: &[TableHit], table: &TableHit, value_lines: &[usize]) -> bool {
    let ncols = table.rows.first().map_or(0, |r| r.len());
    let inside: Vec<&TableHit> = hits.iter().filter(|h| shares_region(h, table)).collect();
    let covered = |i: usize| inside.iter().any(|h| h.start <= i && i <= h.end);
    let width_ok = |h: &&TableHit| h.rows.iter().map(|r| r.len()).max().unwrap_or(0) == ncols;
    inside.len() != 1 || !inside.iter().all(width_ok) || !value_lines.iter().all(|&i| covered(i))
}

/// Rebuild every fragmented row-ruled region (see the module docs) from its
/// rule bands. Hits wholly inside a rebuilt region are replaced; a region that
/// a hit straddles is left to the generic result.
pub fn apply_rule_band_model(lines: &[Vec<Span>], mut hits: Vec<TableHit>, segs: &[(f64, f64, f64)]) -> Vec<TableHit> {
    for family in rule_families(&row_rules(segs)) {
        let bands = bands_of(lines, &family);
        for run in row_runs(&bands) {
            let Some(table) = run_table(&bands[run.clone()], &family[run.start..=run.end]) else { continue };
            let value_lines: Vec<usize> = bands[run]
                .iter()
                .flat_map(|b| b.lines.iter().zip(&b.cells))
                .filter(|(&i, cells)| table.start <= i && i <= table.end && cells.iter().any(|c| is_value(&c.2)))
                .map(|(&i, _)| i)
                .collect();
            if !is_fragmented(&hits, &table, &value_lines) {
                continue;
            }
            let overlaps = |h: &TableHit| shares_region(h, &table);
            let inside = |h: &TableHit| table.start <= h.start && h.end <= table.end;
            if hits.iter().any(|h| overlaps(h) && !inside(h)) {
                continue;
            }
            hits.retain(|h| !overlaps(h));
            hits.push(table);
        }
    }
    hits.sort_by_key(|h| h.start);
    hits
}

#[cfg(test)]
#[path = "rule_bands_tests.rs"]
mod tests;
