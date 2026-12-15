// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Headerless cross-page continuations.
//!
//! A table that runs over a page break does not always repeat its header: a
//! central bank's projections table ends one page under its period header and
//! the next page opens straight on more body rows, then the table's sources.
//! The second half is read as a table of its own whose header is either empty
//! or its first body row, so the same-header rule of [`super`] cannot join
//! it. This pass joins the two halves when every sign says they are one
//! table:
//!
//! * the open table is the last content of its page and has a real header;
//! * the next page opens on the continuation, with nothing above it (running
//!   heads and page counters are gone by now), so no caption, heading, table
//!   code, exhibit number, figure caption or paragraph separates the halves;
//! * no figure without text is drawn under the first half or above the second,
//!   and the second starts near its page's top (see [`PageInk`]);
//! * the continuation's header row is empty or reads as a body row (a stub
//!   label and value cells), never as a header of its own, be it of text or of
//!   numbers such as years (see [`names_columns`]);
//! * both have the same column count, and the first continuation row has the
//!   same cell shapes (empty, numeric, text) as the open table's last row;
//! * the two tables' recovered regions on their pages (see
//!   [`TableZone`]) have the same column count and line up: left and right
//!   edges within [`ALIGN_TOLERANCE`] of the open table's width. Over a chain
//!   of pages every region is compared with the first one, so small shifts
//!   never add up.
//!
//! The continuation's body rows (its body-like header row included) are
//! appended under the open table; its separator line and an empty header line
//! are dropped. Every other line stays where it was.

use super::numeric_header::names_columns;
use super::page_ink::PageInk;
use super::{find_tables, is_table_row, split_row, strip_br, TableSpan, TABLE_PREFIX_LINES};
use crate::layout::DocBlock;

/// Block kind of a recovered table region.
const ZONE_KIND: &str = "table";
/// Field separator of a table region's summary text (`table · 16 rows × 8
/// cols · Label`), and the unit after the column count in its size field.
const ZONE_FIELD_SEP: &str = " · ";
const ZONE_COLS_SUFFIX: &str = " cols";
/// Largest gap between the two halves' left edges, and between their right
/// edges, as a share of the open table's width. The right edge follows the
/// widest value of the last column, which differs between the halves.
const ALIGN_TOLERANCE: f64 = 0.02;
/// Characters a numeric value cell may carry besides digits: signs, decimal
/// and group marks, vulgar fractions, brackets around a revised value,
/// percent and currency signs, and spaces.
const NUMERIC_EXTRA: &str = "+-\u{2212}\u{2013}.,()% $\u{20ac}\u{a3}\u{bc}\u{bd}\u{be}\u{2153}\u{2154}\u{215b}\u{215c}\u{215d}\u{215e}";
/// Vulgar fraction characters that count as digits (`¾`, `1½`).
const FRACTION_DIGITS: &str = "\u{bc}\u{bd}\u{be}\u{2153}\u{2154}\u{215b}\u{215c}\u{215d}\u{215e}";
/// Placeholders a statistical table prints in a value cell without a value.
const PLACEHOLDERS: [&str; 7] = ["-", "\u{2013}", "\u{2014}", "..", "...", "n.a.", "na"];

/// A recovered table region on a page: its column count, the first non-empty
/// cell of its first row, its horizontal extent and its last and first
/// baselines.
struct TableZone {
    cols: usize,
    label: String,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

/// The shape of a cell, compared between the last row of the open table and
/// the first row of its continuation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shape {
    Empty,
    Numeric,
    Text,
}

/// A table that ends its page and may continue on the next one.
struct Open {
    /// Index, in the page list, of the page holding the table.
    page: usize,
    /// Index, in that page's lines, of the table's last row.
    last_row: usize,
    /// Column count of the table.
    cols: usize,
    /// Shapes of the table's last row.
    shapes: Vec<Shape>,
    /// The table's region on the page its rows were read from.
    zone: TableZone,
    /// Page number and baseline of the table's last row: the first region's,
    /// then that of the last continuation appended.
    end: (u32, f64),
}

/// Join headerless continuations to the table they continue. `blocks` are
/// the document's layout blocks, whose table regions give the geometry, and
/// `ink_of` reads what a page draws: it is asked only for the two pages of a
/// pair that passes every other rule.
pub(crate) fn merge_headerless_continuations(
    page_md: &mut [(u32, String)],
    blocks: &[DocBlock],
    ink_of: impl Fn(u32) -> Option<PageInk>,
) {
    if page_md.len() < 2 {
        return;
    }
    let mut pages: Vec<Vec<String>> = page_md.iter().map(|(_, c)| c.split('\n').map(str::to_string).collect()).collect();
    let mut open: Option<Open> = None;
    for p in 0..pages.len() {
        let page_no = page_md[p].0;
        let tables = find_tables(&pages[p]);
        let mut merged = false;
        if let (Some(op), Some(first)) = (open.as_ref(), tables.first()) {
            let cut = continuation(op, &pages[p], first, zones_on(blocks, page_no)).filter(|cut| {
                ink_of(op.end.0).is_some_and(|i| i.ends_at(op.end.1)) && ink_of(page_no).is_some_and(|i| i.opens_at(cut.first_y))
            });
            if let Some(cut) = cut {
                let body: Vec<String> = cut.rows.iter().map(|&i| pages[p][i].clone()).collect();
                let moved = body.len();
                pages[p].drain(first.start..=first.end);
                let (carrier, at) = (op.page, op.last_row + 1);
                pages[carrier].splice(at..at, body);
                let ends_page = pages[p].iter().all(|l| l.trim().is_empty());
                let op = open.as_mut().expect("open table");
                op.last_row += moved;
                op.shapes = cut.last_shapes;
                op.end = (page_no, cut.last_y);
                merged = true;
                if !ends_page {
                    open = None;
                }
            }
        }
        if !merged {
            open = open_table((p, page_no), &pages[p], &tables, zones_on(blocks, page_no));
        } else if open.is_none() {
            let remaining = find_tables(&pages[p]);
            open = open_table((p, page_no), &pages[p], &remaining, zones_on(blocks, page_no));
        }
    }
    for ((_, chunk), lines) in page_md.iter_mut().zip(pages) {
        *chunk = lines.join("\n");
    }
}

/// What a continuation contributes: the indices of its rows to append, the
/// shapes of its last row and the baselines of its first and last row.
struct Cut {
    rows: Vec<usize>,
    last_shapes: Vec<Shape>,
    first_y: f64,
    last_y: f64,
}

/// The continuation of `op` opening `lines` as table `first`, if every rule
/// of the module holds.
fn continuation(op: &Open, lines: &[String], first: &TableSpan, zones: Vec<TableZone>) -> Option<Cut> {
    if lines[..first.start].iter().any(|l| !l.trim().is_empty()) {
        return None;
    }
    // An empty header line is dropped; any other header is the continuation's
    // first body row, read as a header, and must look like one below.
    let mut rows: Vec<usize> = (first.start + TABLE_PREFIX_LINES..=first.end).collect();
    if row_cells(&lines[first.start]).iter().any(|c| !c.is_empty()) {
        rows.insert(0, first.start);
    }
    // Equal shapes imply the same column count.
    let lead = row_cells(&lines[*rows.first()?]);
    if shapes(&lead) != op.shapes || !body_like(&lead) || names_columns(numbers(&lead)) {
        return None;
    }
    let zone = matching_zone(zones, op.cols, &lead)?;
    if !aligned(&op.zone, &zone) {
        return None;
    }
    let last_shapes = shapes(&row_cells(&lines[*rows.last()?]));
    Some(Cut { rows, last_shapes, first_y: zone.y1, last_y: zone.y0 })
}

/// The last of `tables` on page `p` (its index and number) as an open table: it must end the page
/// (only blank lines under it), carry a real header and match one table region
/// of the page. A table without a body row ends on its separator row, whose
/// shapes no continuation row has.
fn open_table((page, number): (usize, u32), lines: &[String], tables: &[TableSpan], zones: Vec<TableZone>) -> Option<Open> {
    let last = tables.last()?;
    if lines[last.end + 1..].iter().any(|l| !l.trim().is_empty()) {
        return None;
    }
    let header = row_cells(&lines[last.start]);
    // An empty header has no label to find its region by (see
    // [`matching_zone`]), so only a real header passes.
    if body_like(&header) {
        return None;
    }
    let zone = matching_zone(zones, header.len(), &header)?;
    let end = (number, zone.y0);
    Some(Open { page, last_row: last.end, cols: header.len(), shapes: shapes(&row_cells(&lines[last.end])), zone, end })
}

/// Cells of a table row, with `<br>` breaks and Markdown emphasis removed and
/// whitespace trimmed.
fn row_cells(line: &str) -> Vec<String> {
    if !is_table_row(line) {
        return Vec::new();
    }
    split_row(line).iter().map(|c| strip_br(c).replace("**", "").trim().to_string()).collect()
}

/// A row that reads as a body row: a text stub in the first cell and at least
/// one numeric value cell, every non-empty value cell numeric.
fn body_like(cells: &[String]) -> bool {
    let Some((stub, values)) = cells.split_first() else {
        return false;
    };
    shape(stub) == Shape::Text
        && values.iter().any(|c| shape(c) == Shape::Numeric)
        && values.iter().all(|c| shape(c) != Shape::Text)
}

/// The cells of a row that hold a number (no text stub, no placeholder).
fn numbers(cells: &[String]) -> impl Iterator<Item = &str> + Clone {
    cells.iter().map(String::as_str).filter(|c| shape(c) == Shape::Numeric && c.chars().any(is_digit))
}

/// A digit or a vulgar fraction.
fn is_digit(ch: char) -> bool {
    ch.is_ascii_digit() || FRACTION_DIGITS.contains(ch)
}

fn shapes(cells: &[String]) -> Vec<Shape> {
    cells.iter().map(|c| shape(c)).collect()
}

fn shape(cell: &str) -> Shape {
    let c = cell.trim();
    if c.is_empty() {
        return Shape::Empty;
    }
    let lower = c.to_lowercase();
    if PLACEHOLDERS.contains(&lower.as_str()) {
        return Shape::Numeric;
    }
    if c.chars().any(is_digit) && c.chars().all(|ch| is_digit(ch) || NUMERIC_EXTRA.contains(ch)) {
        Shape::Numeric
    } else {
        Shape::Text
    }
}

/// Table regions recovered on page `page_no`.
fn zones_on(blocks: &[DocBlock], page_no: u32) -> Vec<TableZone> {
    blocks.iter().filter(|b| b.kind == ZONE_KIND && b.page == page_no as usize).filter_map(zone_of).collect()
}

/// Parse a table region's summary text (`table · R rows × C cols · label`).
fn zone_of(b: &DocBlock) -> Option<TableZone> {
    let mut fields = b.text.splitn(3, ZONE_FIELD_SEP).skip(1);
    let size = fields.next()?;
    let label = fields.next().unwrap_or_default();
    let cols = size.strip_suffix(ZONE_COLS_SUFFIX)?.rsplit(' ').next()?.parse().ok()?;
    Some(TableZone { cols, label: key(&strip_br(label)), x0: b.x0.min(b.x1), x1: b.x0.max(b.x1), y0: b.y0.min(b.y1), y1: b.y0.max(b.y1) })
}

/// The one region of `zones` with `cols` columns whose label is the first
/// non-empty cell of `row`; none when no region or several regions match.
fn matching_zone(zones: Vec<TableZone>, cols: usize, row: &[String]) -> Option<TableZone> {
    let label = key(row.iter().find(|c| !c.is_empty())?);
    let mut hits = zones.into_iter().filter(|z| z.cols == cols && !label.is_empty() && z.label == label);
    let zone = hits.next()?;
    hits.next().is_none().then_some(zone)
}

/// A cell's comparison key: its letters and digits, lower-cased.
fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether region `next` lines up with the region of the `open` table: left
/// edges and right edges each within [`ALIGN_TOLERANCE`] of the open table's
/// width.
fn aligned(open: &TableZone, next: &TableZone) -> bool {
    let tol = ALIGN_TOLERANCE * (open.x1 - open.x0);
    (open.x0 - next.x0).abs() <= tol && (open.x1 - next.x1).abs() <= tol
}

#[cfg(test)]
#[path = "headerless_tests.rs"]
mod tests;
