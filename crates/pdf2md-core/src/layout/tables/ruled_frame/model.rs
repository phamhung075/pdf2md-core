// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Frame-to-table construction and the creation/override predicates that read
//! the drawn geometry. See [`super`] for the frame model and its policy.

use super::rows::{build_row, cell_is_value, is_header_like, populated};
use super::spanner::{fold_header_with_spanners, spanner_row};
use super::strip::{classify_excluded_strip, StripKind};
use super::super::ledger::column_of;
use super::super::rulers::{line_words, TableHit};
use super::{
    line_size, t, Frame, EDGE_EPS_PT, HEADER_GAP_SIZE_MULT, MAX_HEADER_LINES, MIN_BODY_ROWS, MIN_FRAME_ROWS,
    MIN_GRID_COLS, MIN_GRID_ROWS, MIN_GRID_TABULAR_ROWS, MIN_TABULAR_ROWS,
};
use crate::layout::glyph_stream::Span;
use crate::layout::tables::header_rows::natural_line_pitch;
use crate::models::{BoundingBox, CELL_LINE_BREAK, CELL_LINE_BREAK_PENDING};

/// A box draws its rows when at least this fraction of consecutive body-line
/// pairs is separated by a horizontal rule spanning it.
const MIN_RULED_ROW_FRACTION: f64 = 0.5;
/// Slack (pt) when deciding that a horizontal rule spans a box's x-range.
const ROW_RULE_X_TOL_PT: f64 = 2.0;

/// Baselines `(upper, lower)` are separated by one of `row_rules` (y values).
fn rule_between(row_rules: &[f64], upper: f64, lower: f64) -> bool {
    row_rules.iter().any(|&y| y < upper && y > lower)
}

/// Heights of the horizontal rules (`(y, x0, x1)`) that run across the whole
/// of `frame`'s x-range: its drawn row separators.
pub(super) fn row_rules_of(frame: &Frame, horizontal_rules: &[(f64, f64, f64)]) -> Vec<f64> {
    let (left, right) = (frame.boundaries[0], frame.boundaries[frame.ncols()]);
    horizontal_rules
        .iter()
        .filter(|&&(_, x0, x1)| x0.min(x1) <= left + ROW_RULE_X_TOL_PT && x0.max(x1) >= right - ROW_RULE_X_TOL_PT)
        .map(|&(y, _, _)| y)
        .collect()
}

/// Body rows of a box that draws its rows: consecutive body lines with no row
/// rule between them are one row (a cell wrapped onto a second line), joined
/// per column with an in-cell break. A box that does not rule most of its
/// rows (or `row_rules` empty) keeps one row per line.
fn body_rows(lines: &[Vec<Span>], body: &[(usize, Vec<String>)], row_rules: &[f64]) -> Vec<Vec<String>> {
    let baseline = |i: usize| lines[i][0].y;
    let pairs = body.len().saturating_sub(1);
    let ruled = body.windows(2).filter(|w| rule_between(row_rules, baseline(w[0].0), baseline(w[1].0))).count();
    if pairs == 0 || (ruled as f64) < MIN_RULED_ROW_FRACTION * pairs as f64 {
        return body.iter().map(|(_, r)| r.clone()).collect();
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut prev: Option<usize> = None;
    for (i, row) in body {
        let joined = prev.is_some_and(|p| !rule_between(row_rules, baseline(p), baseline(*i)));
        match rows.last_mut() {
            Some(last) if joined => {
                for (c, cell) in row.iter().enumerate().filter(|(_, c)| !c.trim().is_empty()) {
                    if !last[c].is_empty() {
                        last[c].push(CELL_LINE_BREAK_PENDING);
                    }
                    last[c].push_str(cell);
                }
            }
            _ => rows.push(row.clone()),
        }
        prev = Some(*i);
    }
    rows
}

/// Build one table from a frame, or `None` when the frame carries no table.
/// `row_rules` are the heights of the box's drawn row separators (see
/// [`row_rules_of`]); empty means one row per visual line.
pub(super) fn build_frame_table(lines: &[Vec<Span>], frame: &Frame, row_rules: &[f64]) -> Option<TableHit> {
    let boundaries = &frame.boundaries;

    // Every in-band line carrying an in-frame word.
    let mut data: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let y = line[0].y;
        if !(frame.lo..=frame.hi).contains(&y) {
            continue;
        }
        let row = build_row(&line_words(line), line_size(line), boundaries);
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        data.push((i, row));
    }
    if data.is_empty() {
        t(|| "reject: no data rows".to_string());
        return None;
    }

    // The header band is the leading run of label-like lines. It may sit inside
    // the band (a header row below the top rule) or, when the top rule runs
    // under the header, immediately above it; join either into one row so a
    // multi-line header cell is not emitted as headings or as data.
    let mut header: Vec<(usize, Vec<String>)> = Vec::new();
    let mut body_start = 0;
    let mut spanners: Vec<(usize, Vec<String>)> = Vec::new();
    let pitch_lines: Vec<(f64, f64)> = data.iter().map(|(i, _)| (lines[*i][0].y, line_size(&lines[*i]))).collect();
    let natural_pitch = natural_line_pitch(&pitch_lines).unwrap_or(f64::INFINITY);
    while body_start < data.len() && header.len() < MAX_HEADER_LINES {
        if !is_header_like(&data[body_start].1) {
            break;
        }
        header.push(data[body_start].clone());
        body_start += 1;
    }
    if header.is_empty() {
        if let Some(&(first, _)) = data.first() {
            let mut prev_y = lines[first][0].y;
            let mut j = first;
            while header.len() < MAX_HEADER_LINES && j > 0 {
                j -= 1;
                let line = &lines[j];
                if line.is_empty() {
                    break;
                }
                let y = line[0].y;
                let size = line.iter().map(|s| s.size).fold(0.0, f64::max).max(1.0);
                let gap = y - prev_y;
                if !(gap > 0.0 && gap <= HEADER_GAP_SIZE_MULT * size) {
                    break;
                }
                let row = build_row(&line_words(line), line_size(line), boundaries);
                // A line with nothing inside the box (the neighbouring box's
                // row on an offset baseline) is not part of this box at all.
                if row.iter().all(|c| c.trim().is_empty()) {
                    continue;
                }
                // A spanner caption over the value columns belongs to the
                // header band; the walk continues to the column headers above.
                // It is checked first: a caption beside a stub label also
                // reads as a two-cell header line, but its words must stay one
                // cell rather than be cut at the boundaries they cross.
                // Only an open frame's header band holds spanners: above a
                // closed frame's top rule a caption crossing a boundary is a
                // unit note set flush with the frame edge, not a column group.
                let spanner = if frame.open { spanner_row(&line_words(line), line_size(line), boundaries) } else { None };
                if let Some(spanner) = spanner {
                    spanners.push((j, spanner));
                } else if !is_header_like(&row) {
                    break;
                }
                header.push((j, row));
                prev_y = y;
            }
            header.reverse();
        }
    }

    let body: &[(usize, Vec<String>)] = &data[body_start..];
    if body.len() < MIN_BODY_ROWS {
        t(|| "reject: header consumed every row".to_string());
        return None;
    }
    // A real table is at least a header plus a body, or two data rows.
    if header.len() + body.len() < MIN_FRAME_ROWS {
        t(|| "reject: single-row table".to_string());
        return None;
    }
    let tabular = body.iter().filter(|(_, r)| populated(r) >= 2).count();
    if tabular < MIN_TABULAR_ROWS {
        t(|| format!("reject: tabular={tabular}"));
        return None;
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    if !header.is_empty() {
        rows.extend(fold_header_with_spanners(lines, &header, &spanners, natural_pitch));
    }
    rows.extend(body_rows(lines, body, row_rules));

    let start = header
        .iter()
        .map(|(i, _)| *i)
        .min()
        .unwrap_or_else(|| body[0].0);
    let end = body.last()?.0;
    let consumed: Vec<usize> = data.iter().chain(header.iter()).map(|(i, _)| *i).collect();
    t(|| format!("frame start={start} end={end} rows={} body_start={body_start} hdr={}", rows.len(), header.len()));
    finish_frame_table(lines, frame, rows, start, end, &consumed)
}

/// Close a frame table built from `rows` over the lines `start..=end`, of
/// which `consumed` became rows: drop leading columns that are empty in every
/// row, refuse a re-cut that would swallow an in-frame word on a line that did
/// not become a row, and give the table the frame's x-range and the lines'
/// y-range.
pub(super) fn finish_frame_table(
    lines: &[Vec<Span>],
    frame: &Frame,
    mut rows: Vec<Vec<String>>,
    start: usize,
    end: usize,
    consumed: &[usize],
) -> Option<TableHit> {
    let ncols = frame.ncols();
    let boundaries = &frame.boundaries;
    // Drop leading columns that are empty in every row (no value and no header):
    // they carry nothing and shift nothing. An interior or trailing empty column
    // is kept — a value must stay under its drawn header even when the column is
    // sparse (the Syndicat case).
    let mut drop = 0usize;
    while drop + 1 < ncols && rows.iter().all(|r| r.get(drop).is_none_or(|c| c.trim().is_empty())) {
        drop += 1;
    }
    if drop > 0 {
        for r in rows.iter_mut() {
            r.drain(0..drop);
        }
    }
    let ncols = ncols - drop;
    let boundaries: Vec<f64> = boundaries[drop..].to_vec();

    // The renderer skips every line in `start..=end` and recovers only words
    // outside the table's x-band as side content. A word *inside* the band on a
    // consumed line that did not become a row would be silently dropped, so
    // refuse the re-cut when one exists (an out-of-band line interleaved with
    // the frame, e.g. a heading whose centre happens to sit under the frame).
    for (i, line) in lines.iter().enumerate().take(end + 1).skip(start) {
        if consumed.contains(&i) {
            continue;
        }
        let in_frame = line_words(line).iter().any(|w| {
            let c = 0.5 * (w.x0 + w.x1);
            c > boundaries[0] + EDGE_EPS_PT && c < boundaries[ncols] - EDGE_EPS_PT
        });
        if in_frame {
            t(|| format!("reject: line {i} inside the band range has in-frame words"));
            return None;
        }
    }

    // bbox spans the frame's own x-range and the included lines' y-range.
    let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
    for line in &lines[start..=end] {
        for sp in line {
            y0 = y0.min(sp.y);
            y1 = y1.max(sp.y);
        }
    }
    if !y0.is_finite() {
        return None;
    }
    Some(TableHit {
        start,
        end,
        rows,
        bbox: BoundingBox::new(boundaries[0], y0, boundaries[ncols], y1),
    })
}

/// Does `hit` carry only *value* folds, i.e. every in-cell line break joins
/// numeric/short value parts rather than prose? A description that wraps is a
/// genuine fold the re-cut must not split; a value the generic pass folded out
/// of two different drawn columns is not.
pub(super) fn hit_folds_values_only(hit: &TableHit) -> bool {
    let mut folded = false;
    for cell in hit.rows.iter().flatten() {
        if !cell.contains(CELL_LINE_BREAK) && !cell.contains(CELL_LINE_BREAK_PENDING) {
            continue;
        }
        folded = true;
        let normalized = cell.replace(CELL_LINE_BREAK_PENDING, CELL_LINE_BREAK);
        let parts: Vec<&str> = normalized
            .split(CELL_LINE_BREAK)
            .filter(|p| !p.trim().is_empty())
            .collect();
        if parts.len() < 2 || !parts.iter().all(|p| cell_is_value(p)) {
            return false;
        }
    }
    folded
}

/// Do the frame's boundaries come from drawn cell rectangles? A grid whose
/// producer boxes every cell states its columns through those stacked edges; a
/// table drawn with long column rules does not. Used only to decide whether the
/// drawn columns may override a `<br>` the generic pass folded across them.
pub(super) fn frame_is_cell_grid(frame: &Frame, cell_rects: &[(f64, f64, f64, f64)]) -> bool {
    const TOL: f64 = 2.0;
    frame.boundaries.iter().all(|&b| {
        cell_rects
            .iter()
            .any(|&(x0, _, x1, _)| (b - x0).abs() <= TOL || (b - x1).abs() <= TOL)
    })
}

/// Does `frame` describe a genuine multi-column grid on its own, with enough
/// tabular body rows to be a table? Used only to *create* a table the generic
/// word-gap clustering never saw; a frame that is merely a box (too few
/// columns) or a prose strip is refused here.
pub(super) fn is_grid_frame(lines: &[Vec<Span>], frame: &Frame) -> bool {
    if frame.ncols() < MIN_GRID_COLS {
        return false;
    }
    let mut rows = 0usize;
    let mut tabular = 0usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let y = line[0].y;
        if !(frame.lo..=frame.hi).contains(&y) {
            continue;
        }
        let row = build_row(&line_words(line), line_size(line), &frame.boundaries);
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        rows += 1;
        if populated(&row) >= 2 {
            tabular += 1;
        }
    }
    rows >= MIN_GRID_ROWS && tabular >= MIN_GRID_TABULAR_ROWS
}


/// Two words in one frame column further apart than this many em are two
/// cells, i.e. the frame lacks a rule between real columns.
const CELL_GUTTER_EM: f64 = 1.0;

/// Does `frame` enclose all of `hit` — nothing excluded past its outer rules —
/// with every frame column holding at most one cell on every in-band line?
///
/// Then the drawn rules may re-columnize the hit even when they state fewer
/// columns than the hit, or cross a values-only fold: no two cells share a
/// frame column, so the surplus columns are the generic pass splitting one
/// drawn column (right-aligned values of varying width drift between word-gap
/// rulers), never a rule the producer left out between real columns.
pub(super) fn frame_encloses_single_cells(lines: &[Vec<Span>], frame: &Frame, hit: &TableHit) -> bool {
    let (left, right) = (frame.boundaries[0], frame.boundaries[frame.ncols()]);
    if left > hit.bbox.x0 + EDGE_EPS_PT || right < hit.bbox.x1 - EDGE_EPS_PT {
        return false;
    }
    if classify_excluded_strip(lines, frame) != StripKind::Empty {
        return false;
    }
    let interior = &frame.boundaries[1..frame.ncols()];
    lines
        .iter()
        .filter(|line| line.first().is_some_and(|s| (frame.lo..=frame.hi).contains(&s.y)))
        .all(|line| {
            let max_gap = CELL_GUTTER_EM * line_size(line);
            let mut last_end: Vec<Option<f64>> = vec![None; frame.ncols()];
            let mut words = line_words(line);
            words.sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal));
            words.iter().all(|w| {
                let col = column_of(0.5 * (w.x0 + w.x1), interior).min(frame.ncols() - 1);
                let single = last_end[col].is_none_or(|end| w.x0 - end <= max_gap);
                last_end[col] = Some(w.x1);
                single
            })
        })
}
