// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Rule-framed header bands: a table whose column labels sit between two
//! full-width rules directly above its body (statistical-agency appendix
//! style).
//!
//! The band stacks its labels: a year spanner centred over a column group, a
//! sub-spanner (`Median value` / `(units)`) over two of its columns, leaf
//! labels split over two lines and staggered by a few points. No band line
//! states the columns on its own, so the ruler scan seeds the table on a band
//! line or two near the bottom and leaves the rest as loose lines between the
//! caption and the table (the bottom band line, holding a label from every
//! column, is often fused into one cell).
//!
//! The two rules state the band exactly. This pass rebuilds the header of a
//! table that left band lines outside it (or holds a band with group rules,
//! whose levels the scan cannot read): the columns are read from the body
//! lines' own word runs, each line of the band becomes a header row
//! with every label in its column, and the body rows are kept. A band that
//! holds a caption, a title or a heading (a wide run, a larger size, a lone
//! label, a line far above the stacked labels) is left alone.

use super::rule_bands::{baseline, column_of, is_value, spanned};
use super::rulers::{line_words, row_cells, TableHit, WordTok};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

#[path = "header_band_levels.rs"]
mod levels;

#[path = "header_band_flanks.rs"]
mod flanks;
#[path = "header_band_stack.rs"]
mod stack;

/// A table needs at least this many columns.
const MIN_COLS: usize = 3;
/// A rule frames the table when it covers at least this fraction of the
/// body's horizontal extent.
const MIN_RULE_COVER_FRAC: f64 = 0.9;
/// A band holds at most this many visual lines.
const MAX_BAND_LINES: usize = 12;
/// Two rules closer than this are one double stroke, not a band.
const MIN_BAND_HEIGHT_PT: f64 = 3.0;
/// Horizontal slack a band line may overhang the rules' extent.
const FRAME_SLACK_PT: f64 = 2.0;
/// At least this many body lines state every column.
const MIN_FULL_ROWS: usize = 3;
/// A body line opens the body when at least this fraction of the table's
/// columns hold values (a year-spanner line in the band holds two).
const MIN_VALUE_FRAC: f64 = 0.5;
/// The two rules framing a band start and end within this distance of each
/// other.
const EXTENT_TOL_PT: f64 = 2.0;
/// Rule pieces whose `y` differ by at most this lie on one rule.
const SAME_RULE_Y_PT: f64 = 0.75;
/// Collinear rule pieces at most this far apart are one rule (a rule drawn as
/// the bottom edges of the row's cells).
const JOIN_GAP_PT: f64 = 1.0;
/// A framing rule may also break where it crosses a double column rule (the
/// producer's join squares there are too small to be kept as pieces).
const FRAME_JOIN_GAP_PT: f64 = 2.5;
/// A joined rule narrower than this is an underline or a group rule.
const MIN_RULE_WIDTH_PT: f64 = 120.0;
/// Words further apart than this many em belong to different cells (an
/// inter-word space is about a quarter em; a column gutter, however narrow,
/// is wider).
const RUN_GAP_EM: f64 = 0.6;
/// A band label runs at most this fraction of the frame's width: a wider
/// run is a caption, a title or prose framed by the same rules.
const MAX_LABEL_WIDTH_FRAC: f64 = 0.5;
/// Consecutive band lines lie at most this many body em apart.
const MAX_BAND_GAP_EM: f64 = 2.5;
/// Column labels are set no larger than the body; a band line set this much
/// larger is a caption or title sharing the frame.
const MAX_LABEL_SIZE_RATIO: f64 = 1.1;
/// The space between two labels is at least this many em wide: a space span
/// leaving a hair's gap between a spanner's words does not part them.
const MIN_SPLIT_GAP_EM: f64 = 0.15;
/// A gap touching a column edge by at most this much still lies in the
/// gutter (a right-aligned label ends where its column's values end).
const GUTTER_TOUCH_PT: f64 = 0.5;
/// A raised footnote marker is set at most this fraction of the body size.
const MARKER_SIZE_RATIO: f64 = 0.8;
/// A marker joins the label on the band line below that ends within this many
/// body em of the marker's start.
const MARKER_JOIN_EM: f64 = 0.5;
/// A bare year label: four digits in this range.
const YEAR_DIGITS: usize = 4;
const YEARS: std::ops::RangeInclusive<u32> = 1800..=2199;
/// A dot leader holds at least this many dots.
const MIN_LEADER_DOTS: usize = 2;
/// Dot-leader characters trimmed off a stub label.
const LEADER_CHARS: [char; 3] = ['.', ' ', '\u{2026}'];

/// A gutter-separated cell: `x0`, `x1`, text.
type Cell = (f64, f64, String);

/// Horizontal rules with collinear touching pieces joined, as `(y, x0, x1)`,
/// at least [`MIN_RULE_WIDTH_PT`] wide.
fn joined_rules(segs: &[(f64, f64, f64)]) -> Vec<Rule> {
    let mut out = joined_pieces(segs, FRAME_JOIN_GAP_PT);
    out.retain(|r| r.2 - r.1 >= MIN_RULE_WIDTH_PT);
    out
}

/// Horizontal rules with collinear pieces at most `gap` apart joined, any width.
fn joined_pieces(segs: &[(f64, f64, f64)], gap: f64) -> Vec<Rule> {
    let mut pieces = segs.to_vec();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut rows: Vec<Vec<Rule>> = Vec::new();
    for p in pieces {
        match rows.last_mut() {
            Some(row) if (p.0 - row[0].0).abs() <= SAME_RULE_Y_PT => row.push(p),
            _ => rows.push(vec![p]),
        }
    }
    let mut out = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut cur = row[0];
        for p in row.into_iter().skip(1) {
            if p.1 <= cur.2 + gap {
                cur.2 = cur.2.max(p.2);
            } else {
                out.push(cur);
                cur = p;
            }
        }
        out.push(cur);
    }
    out
}

/// Largest font size on a line.
fn size_of(line: &[Span]) -> f64 {
    line.iter().filter(|s| !s.text.trim().is_empty()).map(|s| s.size).fold(0.0, f64::max)
}

/// A line's word runs: words closer than [`RUN_GAP_EM`] stay together, so a
/// spanner (`Median value`) or a stub label is one run while two labels or
/// values that a narrow gutter separates (`sands)   Estimate`) are two.
fn cells_of(line: &[Span]) -> Vec<Cell> {
    let size = size_of(line).max(1.0);
    row_cells(&line_words(line), RUN_GAP_EM * size)
}

fn ncols(hit: &TableHit) -> usize {
    hit.rows.iter().map(|r| r.len()).max().unwrap_or(0)
}

/// A bare year (`2023`): a column label in a header, not a value.
fn is_year(text: &str) -> bool {
    let t = text.trim();
    t.len() == YEAR_DIGITS && t.chars().all(|c| c.is_ascii_digit()) && t.parse::<u32>().is_ok_and(|y| YEARS.contains(&y))
}

/// The first line of the hit whose cells are mostly values (bare years do
/// not count: a row of them is a header): the body's first data row.
fn first_value_line(lines: &[Vec<Span>], hit: &TableHit, n: usize) -> Option<usize> {
    (hit.start..=hit.end).find(|&i| {
        let values = cells_of(&lines[i]).iter().filter(|c| is_value(&c.2) && !is_year(&c.2)).count();
        values as f64 >= MIN_VALUE_FRAC * n as f64
    })
}

/// Horizontal extent of the hit's lines from `from` down.
fn extent(lines: &[Vec<Span>], from: usize, to: usize) -> Option<(f64, f64)> {
    let spans = lines[from..=to].iter().flatten().filter(|s| !s.text.trim().is_empty());
    let (lo, hi) = spans.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s.x), hi.max(s.x + s.advance)));
    (hi > lo).then_some((lo, hi))
}

/// Columns as the union of the cell intervals of the body lines that state
/// the body's modal cell count (the larger on a tie). `None` when fewer than
/// [`MIN_FULL_ROWS`] lines state it or their cells do not line up.
fn columns(lines: &[Vec<Span>], body: std::ops::RangeInclusive<usize>) -> Option<Vec<(f64, f64)>> {
    let cells: Vec<Vec<Cell>> = body.map(|i| cells_of(&lines[i])).filter(|c| c.len() >= MIN_COLS).collect();
    let count = |m: usize| cells.iter().filter(|c| c.len() == m).count();
    let m = cells.iter().map(|c| c.len()).max_by_key(|&m| (count(m), m))?;
    if count(m) < MIN_FULL_ROWS {
        return None;
    }
    let mut spans: Vec<(f64, f64)> = cells.iter().filter(|c| c.len() == m).flat_map(|c| c.iter().map(|(a, b, _)| (*a, *b))).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cols: Vec<(f64, f64)> = Vec::new();
    for (a, b) in spans {
        match cols.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => cols.push((a, b)),
        }
    }
    (cols.len() == m).then_some(cols)
}

fn push(cell: &mut String, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if !cell.is_empty() {
        cell.push(' ');
    }
    cell.push_str(text);
}

/// `words` as one cell.
fn cell_of(words: &[WordTok]) -> Cell {
    row_cells(words, f64::INFINITY).remove(0)
}

/// A band line's labels: its word runs, a run split where a space of at
/// least [`MIN_SPLIT_GAP_EM`] between two words lies in a gutter (over no body
/// column) and every piece then lies over exactly one column. Leaf labels set
/// a word space apart across a narrow gutter are separate labels; a spanner
/// keeps a word that crosses a column edge or lies over no column, so it
/// stays whole.
fn band_line_cells(line: &[Span], cols: &[(f64, f64)]) -> Vec<Cell> {
    let size = size_of(line).max(1.0);
    let words = line_words(line);
    let mut runs: Vec<&[WordTok]> = Vec::new();
    let mut from = 0;
    for i in 1..=words.len() {
        if i == words.len() || words[i].x0 - words[i - 1].x1 >= RUN_GAP_EM * size {
            runs.push(&words[from..i]);
            from = i;
        }
    }
    let in_gutter = |a: f64, b: f64| b - a >= MIN_SPLIT_GAP_EM * size && !cols.iter().any(|c| c.0 < b - GUTTER_TOUCH_PT && c.1 > a + GUTTER_TOUCH_PT);
    let mut out = Vec::new();
    for run in runs.into_iter().filter(|r| !r.is_empty()) {
        let mut pieces: Vec<Cell> = Vec::new();
        let mut start = 0;
        for i in 1..=run.len() {
            if i == run.len() || in_gutter(run[i - 1].x1, run[i].x0) {
                pieces.push(cell_of(&run[start..i]));
                start = i;
            }
        }
        if pieces.len() > 1 && pieces.iter().all(|p| spanned(p, cols).len() == 1) {
            out.extend(pieces);
        } else {
            out.push(cell_of(run));
        }
    }
    out
}

/// A raised footnote marker on its own (`, 2`): every span under the cell is
/// set small and the text holds only marker characters.
fn is_marker(line: &[Span], cell: &Cell, body_size: f64) -> bool {
    let text_ok = cell.2.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '*' | ' '));
    let small = line.iter().filter(|s| !s.text.trim().is_empty() && s.x < cell.1 && s.x + s.advance > cell.0).all(|s| s.size <= MARKER_SIZE_RATIO * body_size);
    text_ok && small
}

/// The band lines' labels, a raised marker that the line grouping put on the
/// line above its label (it sits higher) glued onto the label it follows.
fn band_cells(lines: &[Vec<Span>], cols: &[(f64, f64)], body_size: f64) -> Vec<Vec<Cell>> {
    let mut band: Vec<Vec<Cell>> = lines.iter().map(|l| band_line_cells(l, cols)).collect();
    let reach = MARKER_JOIN_EM * body_size;
    for i in 0..band.len().saturating_sub(1) {
        let mut k = 0;
        while k < band[i].len() {
            let marker = band[i][k].clone();
            let host = if is_marker(&lines[i], &marker, body_size) {
                let dist = |c: &Cell| (c.1 - marker.0).abs();
                band[i + 1].iter().enumerate().filter(|(_, c)| dist(c) <= reach).min_by(|a, b| dist(a.1).total_cmp(&dist(b.1))).map(|(c, _)| c)
            } else {
                None
            };
            match host {
                Some(c) => {
                    band[i + 1][c].2.push_str(marker.2.trim());
                    band[i].remove(k);
                }
                None => k += 1,
            }
        }
    }
    band
}

/// The band's lines (top to bottom) as header rows, one per line, each label
/// in the first column it overlaps, else the nearest. Labels are never joined
/// across lines: a group label on its own line is not glued onto the column
/// label under it.
fn header_rows(band: &[Vec<Cell>], cols: &[(f64, f64)]) -> Vec<Vec<String>> {
    band.iter()
        .map(|cells| {
            let mut row = vec![String::new(); cols.len()];
            for cell in cells {
                if let Some(c) = spanned(cell, cols).first().copied().or_else(|| column_of(cell, cols, false)) {
                    push(&mut row[c], &cell.2);
                }
            }
            row
        })
        .collect()
}

/// `text` without a trailing dot leader (two or more leader dots); a single
/// closing period (`Expend.`) is the label's own.
fn without_leader(text: &str) -> &str {
    let stem = text.trim_end_matches(LEADER_CHARS);
    let dots = text[stem.len()..].chars().filter(|&c| c != ' ').count();
    if dots >= MIN_LEADER_DOTS { stem } else { text.trim_end() }
}

/// One body line as a row, its stub label's dot leader trimmed.
fn body_row(line: &[Span], cols: &[(f64, f64)]) -> Vec<String> {
    let mut row = vec![String::new(); cols.len()];
    for cell in cells_of(line) {
        if let Some(c) = column_of(&cell, cols, false) {
            push(&mut row[c], without_leader(&cell.2));
        }
    }
    row
}

/// `rows` without the columns that are empty in every row.
fn without_empty_columns(rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let live: Vec<usize> = (0..width).filter(|&c| rows.iter().any(|r| r.get(c).is_some_and(|v| !v.trim().is_empty()))).collect();
    rows.into_iter().map(|r| live.iter().map(|&c| r.get(c).cloned().unwrap_or_default()).collect()).collect()
}

/// `text`'s letters and digits: what a row keeps of its line's text
/// whatever spacing, leaders or cell joins it applies.
fn alnum(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// `row` holds exactly the letters and digits of `line`, in order.
fn reads_line(row: &[String], line: &[Span]) -> bool {
    alnum(&row.concat()) == alnum(&line.iter().map(|s| s.text.as_str()).collect::<String>())
}

/// A horizontal rule: `y`, `x0`, `x1`.
type Rule = (f64, f64, f64);

/// The rules framing a table's band: the lowest rule above its first value
/// line that spans the body, and the next rule above it with the same extent
/// (a group rule under a spanner starts or stops at a column group), as
/// `(bottom, top)`.
fn band_rules(rules: &[Rule], span: (f64, f64), first_y: f64) -> Option<(Rule, Rule)> {
    let width = span.1 - span.0;
    let frames = |r: &&Rule| r.0 > first_y && (r.2.min(span.1) - r.1.max(span.0)) >= MIN_RULE_COVER_FRAC * width;
    let bottom = *rules.iter().filter(frames).min_by(|a, b| a.0.total_cmp(&b.0))?;
    let same_extent = |r: &&Rule| (r.1 - bottom.1).abs() <= EXTENT_TOL_PT && (r.2 - bottom.2).abs() <= EXTENT_TOL_PT;
    let top = *rules.iter().filter(|r| r.0 > bottom.0 + MIN_BAND_HEIGHT_PT).filter(same_extent).min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((bottom, top))
}

/// The table at `k` with its band attached, and the indices of the other hits
/// it absorbs (header fragments lying wholly above its body); `None` when it
/// has no rule-framed band left (partly) outside it, unless the band has
/// group rules (its levels are rebuilt even when the table holds it whole).
/// `pieces` are the page's rules of any width (group rules inside the band
/// included); with `math`, a raised mark in a leveled band renders as inline
/// math.
fn with_band(lines: &[Vec<Span>], hits: &[TableHit], k: usize, rules: &[Rule], pieces: &[Rule], math: bool) -> Option<(TableHit, Vec<usize>)> {
    let hit = &hits[k];
    let n = ncols(hit);
    if n < MIN_COLS {
        return None;
    }
    let first = first_value_line(lines, hit, n)?;
    let span = extent(lines, first, hit.end)?;
    let (bottom, top) = band_rules(rules, span, baseline(&lines[first])?)?;
    let y = |i: usize| baseline(&lines[i]);
    let in_band = |i: usize| y(i).is_some_and(|v| v < top.0 && v > bottom.0);
    // The band's lines run contiguously up from the body's first line.
    let body_start = (0..=first).rev().find(|&i| y(i).is_some_and(|v| v > bottom.0)).map_or(0, |i| i + 1);
    // Stacked labels sit close; a line further up than
    // [`MAX_BAND_GAP_EM`] is a caption or title sharing the frame.
    let max_gap = MAX_BAND_GAP_EM * size_of(&lines[first]);
    let close = |i: usize| i + 1 >= body_start || matches!((y(i), y(i + 1)), (Some(a), Some(b)) if a - b <= max_gap);
    let band_start = (0..body_start).rev().take_while(|&i| in_band(i) && close(i)).last()?;
    if band_start > hit.start || body_start - band_start > MAX_BAND_LINES || stack::is_panel_title(hits, k, top, max_gap, body_start - band_start) {
        return None;
    }
    let inside = |i: usize| lines[i].iter().all(|s| s.x >= bottom.1 - FRAME_SLACK_PT && s.x + s.advance <= bottom.2 + FRAME_SLACK_PT);
    if !(band_start..body_start.max(hit.start)).all(inside) {
        return None;
    }
    let body_size = size_of(&lines[first]);
    let max_label = MAX_LABEL_WIDTH_FRAC * (bottom.2 - bottom.1);
    let label_line = |i: usize| size_of(&lines[i]) <= MAX_LABEL_SIZE_RATIO * body_size && cells_of(&lines[i]).iter().all(|c| c.1 - c.0 <= max_label);
    // A band states labels for several columns on at least one line; a lone
    // label is a caption or a note line.
    if !(band_start..body_start).all(label_line) || !(band_start..body_start).any(|i| cells_of(&lines[i]).len() >= 2) {
        return None;
    }
    // Other hits above the hit must be fragments wholly inside the band: a
    // hit reaching below the band's bottom rule is a table of its own.
    let others = (0..hits.len()).filter(|&j| j != k && hits[j].start < hit.start && hits[j].end >= band_start);
    let mut fragments = Vec::new();
    for j in others {
        if hits[j].start < band_start || hits[j].end >= body_start {
            return None;
        }
        fragments.push(j);
    }
    let cols = columns(lines, body_start..=hit.end)?;
    // Group rules inside the band state its levels; without them every band
    // line is a header row. A label set inside its group rule gets that rule.
    let pieces = flanks::with_flanking_rules(&lines[band_start..body_start], &cols, pieces);
    let group_rules = levels::group_rules(&pieces, bottom, top, &cols);
    let leveled = (!group_rules.is_empty()).then(|| levels::leveled_rows(&lines[band_start..body_start], &lines[body_start..=hit.end], &cols, &group_rules, math)).flatten();
    // A band the table already holds whole, or merged into fewer rows, is
    // rebuilt only for the levels its group rules state: the scan read it.
    let merged = hit.start < body_start && hit.rows.len() != hit.end - hit.start + 1;
    if (band_start == hit.start || merged) && leveled.is_none() {
        return None;
    }
    let mut rows = leveled.unwrap_or_else(|| header_rows(&band_cells(&lines[band_start..body_start], &cols, body_size), &cols));
    let kept: Vec<Vec<String>> = if hit.start >= body_start {
        hit.rows.clone()
    } else if hit.rows.len() == hit.end - hit.start + 1 {
        // One row per line: drop the rows the hit made of band lines.
        hit.rows[body_start - hit.start..].to_vec()
    } else {
        // Band lines merged into fewer rows: the rows after them must read
        // the body lines one for one.
        let body = &hit.rows[hit.rows.len().checked_sub(hit.end + 1 - body_start)?..];
        if !body.iter().zip(&lines[body_start..=hit.end]).all(|(row, line)| reads_line(row, line)) {
            return None;
        }
        body.to_vec()
    };
    // A column no kept row fills is the ruler scan's artefact (a gutter read
    // as a column); the body lines' columns must match the rest exactly.
    let kept = without_empty_columns(kept);
    if kept.iter().map(|r| r.len()).max() != Some(cols.len()) {
        return None;
    }
    rows.extend((body_start..hit.start.max(body_start)).map(|i| body_row(&lines[i], &cols)));
    rows.extend(kept);
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    for row in &mut rows {
        row.resize(width, String::new());
    }
    let b = &hit.bbox;
    let bbox = BoundingBox::new(b.x0.min(bottom.1), b.y0, b.x1.max(bottom.2), b.y1.max(top.0));
    Some((TableHit { start: band_start, end: hit.end, rows, bbox }, fragments))
}

/// Attach every table's rule-framed header band left outside it (see the
/// module docs), raised marks in a leveled band glued onto their labels.
pub fn attach_rule_framed_header_bands(lines: &[Vec<Span>], hits: Vec<TableHit>, segs: &[(f64, f64, f64)]) -> Vec<TableHit> {
    attach_rule_framed_header_bands_with_math(lines, hits, segs, false)
}

/// [`attach_rule_framed_header_bands`], a raised mark in a leveled band
/// rendered as inline math (`label$^{+}$`) when `math` is on.
pub fn attach_rule_framed_header_bands_with_math(lines: &[Vec<Span>], mut hits: Vec<TableHit>, segs: &[(f64, f64, f64)], math: bool) -> Vec<TableHit> {
    let pieces = joined_pieces(segs, JOIN_GAP_PT);
    let rules = joined_rules(segs);
    if rules.len() < 2 {
        return hits;
    }
    hits.sort_by_key(|h| h.start);
    let mut k = 0;
    while k < hits.len() {
        if let Some((rebuilt, mut fragments)) = with_band(lines, &hits, k, &rules, &pieces, math) {
            hits[k] = rebuilt;
            fragments.sort_unstable_by(|a, b| b.cmp(a));
            for j in &fragments {
                hits.remove(*j);
            }
            k -= fragments.len();
        }
        k += 1;
    }
    hits
}

#[cfg(test)]
#[path = "header_band_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "header_band_guard_tests.rs"]
mod guard_tests;

#[cfg(test)]
#[path = "header_band_levels_tests.rs"]
mod levels_tests;

#[cfg(test)]
#[path = "header_band_inside_tests.rs"]
mod inside_tests;

#[cfg(test)]
#[path = "header_band_tile_tests.rs"]
mod tile_tests;
