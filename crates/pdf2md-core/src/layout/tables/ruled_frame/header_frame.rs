// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A frame whose column rules are drawn over the header band only. Statistical
//! annex tables rule the header cells and stop the rules at the column-number
//! row; the body rows continue below, aligned to the same columns but outside
//! the drawn band. The frame then owns the header, and the body is the
//! text-aligned table below it.

use super::super::leader_table::apply_leader_table_model;
use super::super::rulers::{find_tables, line_words, TableHit};
use super::model::build_frame_table;
use super::{t, Frame, EDGE_EPS_PT};
use crate::layout::glyph_stream::Span;

/// The frame `frames[fi]` built `built` (one table per box) and no generic hit
/// fed it. When a hit carries its table on below the drawn rules, the body
/// rows below join the table: the header is laid over the body's own columns
/// when a full body row states them, otherwise the body follows as a table of
/// its own under a blank header row (its first data row must not head it).
pub(super) fn with_body_below(
    lines: &[Vec<Span>],
    frames: &[Frame],
    fi: usize,
    hits: &[TableHit],
    built: Vec<TableHit>,
) -> Vec<TableHit> {
    let frame = &frames[fi];
    let (fx0, fx1) = (frame.boundaries[0], frame.boundaries[frame.ncols()]);
    let start = built.iter().map(|h| h.start).min().unwrap_or(0);
    let end = built.iter().map(|h| h.end).max().unwrap_or(0);
    let limit = next_frame_line(lines, frames, fi, end);
    let mut body: Vec<TableHit> = Vec::new();
    for h in hits.iter().filter(|h| body_continues_below(h, fx0, fx1, start, end)) {
        body.extend(body_below_frame(lines, h, end, limit));
    }
    t(|| format!("header-band frame {start}-{end}: body {:?}", body.iter().map(|b| (b.start, b.end)).collect::<Vec<_>>()));
    if let ([head], [below]) = (built.as_slice(), body.as_slice()) {
        if let Some(merged) = head_over_body(lines, &frame.boundaries, head, below) {
            return vec![merged];
        }
    }
    for b in &mut body {
        let ncols = b.rows.iter().map(Vec::len).max().unwrap_or(0);
        b.rows.insert(0, vec![String::new(); ncols]);
    }
    built.into_iter().chain(body).collect()
}

/// The first line after `after` that lies in another frame's band: a body
/// scanned below one frame stops there, so a frame stacked below keeps its own
/// header lines.
fn next_frame_line(lines: &[Vec<Span>], frames: &[Frame], fi: usize, after: usize) -> usize {
    let in_band = |line: &Vec<Span>, f: &Frame| line.first().is_some_and(|s| (f.lo..=f.hi).contains(&s.y));
    (after + 1..lines.len())
        .find(|&i| frames.iter().enumerate().any(|(j, f)| j != fi && in_band(&lines[i], f)))
        .unwrap_or(lines.len())
}

/// One table of the header frame's lines and the body below them, cut by the
/// body's own columns: across each gap between two body columns the drawn
/// rule there (`rules`), or a virtual one halfway across a gap no rule
/// crosses; the outer edges at the table's outermost words. `None` when no
/// body row states every column or the re-cut finds no table.
fn head_over_body(lines: &[Vec<Span>], rules: &[f64], head: &TableHit, body: &TableHit) -> Option<TableHit> {
    let columns = body_column_extents(lines, body)?;
    let words: Vec<_> = lines[head.start..=body.end].iter().flat_map(|l| line_words(l)).collect();
    let left = words.iter().map(|w| w.x0).fold(f64::INFINITY, f64::min) - EDGE_EPS_PT;
    let right = words.iter().map(|w| w.x1).fold(f64::NEG_INFINITY, f64::max) + EDGE_EPS_PT;
    let mut boundaries = vec![left];
    boundaries.extend(columns.windows(2).map(|w| {
        let (gap0, gap1) = (w[0].1, w[1].0);
        rules.iter().copied().find(|&x| x > gap0 && x < gap1).unwrap_or(0.5 * (gap0 + gap1))
    }));
    boundaries.push(right);
    let baseline = |i: usize| lines[i].first().map(|s| s.y);
    let lo = baseline(body.end)? - EDGE_EPS_PT;
    let hi = lines[head.start].iter().map(|s| s.y).fold(f64::NEG_INFINITY, f64::max) + EDGE_EPS_PT;
    let rule_spans = vec![(lo, hi); boundaries.len()];
    let whole = Frame { boundaries, lo, hi, gutters: Vec::new(), rule_spans, open: false, restored: (Vec::new(), Vec::new()) };
    build_frame_table(lines, &whole, &[])
}

/// The x-extent of each column of `body`, read off the body lines whose words
/// are exactly the cells of one of its rows (every column filled). `None` when
/// no such line exists or the extents are not left to right.
pub(super) fn body_column_extents(lines: &[Vec<Span>], body: &TableHit) -> Option<Vec<(f64, f64)>> {
    let ncols = body.rows.iter().map(Vec::len).max()?;
    let mut extents = vec![(f64::INFINITY, f64::NEG_INFINITY); ncols];
    let mut full = 0usize;
    for line in &lines[body.start..=body.end.min(lines.len().saturating_sub(1))] {
        let words = line_words(line);
        let states_row = |r: &Vec<String>| r.len() == words.len() && r.iter().zip(&words).all(|(c, w)| c.trim() == w.text);
        if words.len() != ncols || !body.rows.iter().any(states_row) {
            continue;
        }
        full += 1;
        for (e, w) in extents.iter_mut().zip(&words) {
            *e = (e.0.min(w.x0), e.1.max(w.x1));
        }
    }
    (full > 0 && extents.windows(2).all(|w| w[0].1 < w[1].0)).then_some(extents)
}

/// Does `hit` carry on the table of a frame built over lines `start..=end`
/// whose drawn x-band is `fx0..fx1`? The hit begins inside the frame's lines,
/// ends below them, and spans the whole drawn x-band (the stub and any open
/// trailing column lie outside the rules).
pub(super) fn body_continues_below(hit: &TableHit, fx0: f64, fx1: f64, start: usize, end: usize) -> bool {
    let encloses_x = hit.bbox.x0 <= fx0 + EDGE_EPS_PT && hit.bbox.x1 >= fx1 - EDGE_EPS_PT;
    encloses_x && (start..=end).contains(&hit.start) && hit.end > end
}

/// The body of `hit` below the header frame ending at line `end` (and above
/// line `limit`, where another frame starts), scanned on
/// its own: the generic hit's columns were clustered together with the header
/// labels, which can fuse two tight value columns, so the rows below the frame
/// are re-scanned without them. Empty when the scan finds no table there.
pub(super) fn body_below_frame(lines: &[Vec<Span>], hit: &TableHit, end: usize, limit: usize) -> Vec<TableHit> {
    let first = end + 1;
    let last = hit.end.min(lines.len().saturating_sub(1)).min(limit.saturating_sub(1));
    if first > last {
        return Vec::new();
    }
    let slice = &lines[first..=last];
    let generic = find_tables(slice);
    let leader = apply_leader_table_model(slice, Vec::new());
    let mut body = if leader_reads_body_better(&leader, &generic) { leader } else { generic };
    for h in &mut body {
        h.start += first;
        h.end += first;
    }
    body
}

/// Does the statistical-table (leader) model read a body at least as well as
/// the generic grid? It must reach as far down as the generic tables and hold
/// the row stubs in its label column: its value-column model keeps a
/// right-aligned placeholder ("-") in its own column where word-gap rulers can
/// fuse it with the next value, but a label column left empty in every row
/// means it read the stubs (years) as one more value column.
pub(super) fn leader_reads_body_better(leader: &[TableHit], generic: &[TableHit]) -> bool {
    let reach = |hs: &[TableHit]| hs.iter().map(|h| h.end).max();
    let labelled = leader.iter().all(|h| h.rows.iter().any(|r| r.first().is_some_and(|c| !c.trim().is_empty())));
    !leader.is_empty() && reach(leader) >= reach(generic) && labelled
}
