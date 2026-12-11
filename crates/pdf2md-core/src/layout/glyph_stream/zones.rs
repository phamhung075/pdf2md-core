// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! PDF content-stream glyph extraction, font metric resolution, and 2D span aggregation.

use super::*;

/// Append one `table` zone to `blocks` per recovered canvas grid, and drop the
/// reading-order fragments (body/list/caption) that fall entirely inside a
/// recovered table bbox so the zone view shows the table as a single region
/// rather than scattered cells. The table zone carries a compact summary in its
/// `text` field (row × column count and a leading non-empty cell).
pub(super) fn append_table_zones(blocks: &mut Vec<crate::layout::reading_order::DocBlock>, hits: &[crate::layout::tables::TableHit]) {
    use crate::layout::reading_order::DocBlock;
    let original_len = blocks.len();
    let mut contained = vec![false; original_len];

    for hit in hits {
        let rows = hit.rows.len();
        let cols = hit.rows.iter().map(|r| r.len()).max().unwrap_or(0);
        // Only a genuine grid (>= 2 columns and >= 2 rows) rendered as a pipe
        // table. A single-column / single-row Hit is a layout wrapper whose
        // cells are ordinary flowing text; suppressing the blocks it contains
        // would delete real paragraphs and emit a fake `table` zone (F7/R4).
        if cols < 2 || rows < 2 {
            continue;
        }
        let tx0 = hit.bbox.x0.min(hit.bbox.x1);
        let tx1 = hit.bbox.x0.max(hit.bbox.x1);
        let ty0 = hit.bbox.y0.min(hit.bbox.y1);
        let ty1 = hit.bbox.y0.max(hit.bbox.y1);
        let label = hit
            .rows
            .first()
            .and_then(|r| r.iter().find(|c| !c.trim().is_empty()))
            .cloned()
            .unwrap_or_default();
        let text = format!("table · {} rows × {} cols · {}", rows, cols, label);
        blocks.push(DocBlock {
            page: 0,
            kind: "table".to_string(),
            x0: tx0,
            y0: ty0,
            x1: tx1,
            y1: ty1,
            text,
            is_bold: false,
            is_italic: false,
            is_underline: false,
        });
        for (i, b) in blocks.iter().take(original_len).enumerate() {
            if contained[i] {
                continue;
            }
            // `hit.bbox` is built from span *baselines* (`min_y`/`max_y` of
            // `sp.y` in `find_tables`), while `build_doc_blocks` pads every
            // block by half its font size above/below its baseline band. A
            // strict bbox containment test therefore never matches a fragment
            // sitting on the table's first or last row — it always overhangs
            // the bbox by ~0.5em — so those cell fragments (and any
            // cross-column paragraph merge inside the grid) leak into the zone
            // list beside the table zone instead of being collapsed into it.
            // Compare the fragment's centre, which is padding-independent,
            // against the baseline bbox; the small epsilon absorbs the
            // half-em overhang on a single-row fragment whose centre lands
            // exactly on the bbox edge.
            const EDGE_EPS: f64 = 0.5;
            let cx = 0.5 * (b.x0 + b.x1);
            let cy = 0.5 * (b.y0 + b.y1);
            let inside = cx >= tx0 - EDGE_EPS
                && cx <= tx1 + EDGE_EPS
                && cy >= ty0 - EDGE_EPS
                && cy <= ty1 + EDGE_EPS;
            if inside && matches!(b.kind.as_str(), "body" | "list" | "caption") {
                contained[i] = true;
            }
        }
    }

    if contained.iter().any(|c| *c) {
        let mut idx = 0;
        blocks.retain(|_| {
            let keep = if idx < original_len {
                !contained[idx]
            } else {
                true // newly pushed "table" zones are always kept
            };
            idx += 1;
            keep
        });
    }
}

// ---------------------------------------------------------------------------
// Underline (thin horizontal rule) detection
// ---------------------------------------------------------------------------

/// Record a thin horizontal rule between device points `p` and `q` as a
/// candidate underline segment `(y, x0, x1)`.
pub(super) fn record_horiz_seg(out: &mut Vec<(f64, f64, f64)>, p: (f64, f64), q: (f64, f64)) {
    let (x0, y0) = p;
    let (x1, y1) = q;
    if (y1 - y0).abs() < 0.6 {
        let w = (x1 - x0).abs();
        if w >= 1.5 {
            out.push((y0, x0.min(x1), x0.max(x1)));
        }
    }
}

/// Record a thin vertical rule between device points `p` and `q` as a column
/// rule `(x, y0, y1)`. Only strokes at least [`MIN_VERT_RULE_PT`] long qualify;
/// shorter vertical hairlines are cell border ticks, not column separators.
pub(super) fn record_vert_seg(out: &mut Vec<(f64, f64, f64)>, p: (f64, f64), q: (f64, f64)) {
    let (x0, y0) = p;
    let (x1, y1) = q;
    if (x1 - x0).abs() < 0.6 {
        let h = (y1 - y0).abs();
        if h >= MIN_VERT_RULE_PT {
            out.push((x0, y0.min(y1), y0.max(y1)));
        }
    }
}

/// Minimum length of a vertical stroke for it to count as a column rule rather
/// than a glyph-size tick or a table cell's short border segment.
pub(super) const MIN_VERT_RULE_PT: f64 = 4.0;
/// Maximum width of a path for it to be a vertical (not horizontal, not box)
/// rule: the same < 2pt thinness the filled-rectangle branch applies.
const MAX_RULE_THICKNESS_PT: f64 = 2.0;

/// Axis-aligned bounds of a drawn cell rectangle `(x0, y0, x1, y1)`.
pub(super) type CellRect = (f64, f64, f64, f64);

/// Is the closed path an axis-aligned rectangle? A rectangle's vertices all sit
/// on the bounding box; a glyph outline (the other closed path shape on a page)
/// has curve/edge points strictly inside it, so it is rejected. `path` and
/// `start` are the same ring `flush_path_segs` walks.
fn axis_aligned_rect(
    path: &[(f64, f64)],
    start: Option<(f64, f64)>,
) -> Option<(f64, f64, f64, f64)> {
    // A rectangle has four corners plus, when the path is explicitly closed,
    // one repeated vertex. More than five points means it is not a plain box.
    let extra = usize::from(start.is_some());
    let n = path.len();
    if n < 4 || n > 5 + extra {
        return None;
    }
    let mut xmin = f64::INFINITY;
    let mut xmax = f64::NEG_INFINITY;
    let mut ymin = f64::INFINITY;
    let mut ymax = f64::NEG_INFINITY;
    let mut all = |x: f64, y: f64| {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    };
    for &(x, y) in path {
        all(x, y);
    }
    if let Some((x, y)) = start {
        all(x, y);
    }
    let eps = 0.5;
    let on_corner = |x: f64, y: f64| {
        let x_edge = (x - xmin).abs() <= eps || (x - xmax).abs() <= eps;
        let y_edge = (y - ymin).abs() <= eps || (y - ymax).abs() <= eps;
        x_edge && y_edge
    };
    if !path.iter().all(|&(x, y)| on_corner(x, y)) {
        return None;
    }
    if let Some((x, y)) = start {
        if !on_corner(x, y) {
            return None;
        }
    }
    Some((xmin, ymin, xmax, ymax))
}

/// Flush the current path as consecutive line segments, keeping only thin
/// horizontal rules (`hout`, `(y, x0, x1)`) and thin tall vertical rules
/// (`vout`, `(x, y0, y1)`). `close` wraps the last point back to the path start.
///
/// A genuine underline is a *thin* horizontal rule. A taller path is a
/// rectangle border — e.g. the hyperlink annotation box a producer draws with
/// `m`/`l` around a link — whose top and bottom edges would otherwise each be
/// recorded as an "underline". On the FR "Statut EI" ACRE slide the URL link
/// box's top edge sat a couple of points below the *previous* text line's
/// baseline, so it underlined " au plus tard dans les 45 jours suiv" even
/// though only `l'URSSAF` and the URL are underlined on the page. Reject a
/// path whose overall vertical extent is not that of a rule, using the same
/// < 2pt threshold the thin-filled-`re` branch already applies.
///
/// A column rule is the same shape turned 90°: a single `m`/`l` stroke of
/// negligible x-extent. A box border (large extent in both axes) is neither —
/// but its *edges* are recorded, separately, in `cells`: a producer that draws
/// every table cell as its own bordered rectangle (rather than a long column
/// rule) still states its columns through those stacked edges. `cells` is a
/// distinct channel so a lone hyperlink box's two short edges never enter the
/// ledger's column rules.
pub(super) fn flush_path_segs(
    path: &mut Vec<(f64, f64)>,
    start: Option<(f64, f64)>,
    hout: &mut Vec<(f64, f64, f64)>,
    vout: &mut Vec<(f64, f64, f64)>,
    cells: &mut Vec<CellRect>,
    close: bool,
) {
    let mut ymin = f64::INFINITY;
    let mut ymax = f64::NEG_INFINITY;
    let mut xmin = f64::INFINITY;
    let mut xmax = f64::NEG_INFINITY;
    for &(x, y) in path.iter() {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    if close {
        if let Some((x, y)) = start {
            xmin = xmin.min(x);
            xmax = xmax.max(x);
            ymin = ymin.min(y);
            ymax = ymax.max(y);
        }
    }
    if !path.is_empty() && ymax - ymin < MAX_RULE_THICKNESS_PT {
        for w in path.windows(2) {
            record_horiz_seg(hout, w[0], w[1]);
        }
        if close {
            if let Some(s) = start {
                if let Some(&last) = path.last() {
                    record_horiz_seg(hout, last, s);
                }
            }
        }
    }
    if !path.is_empty() && xmax - xmin < MAX_RULE_THICKNESS_PT {
        for w in path.windows(2) {
            record_vert_seg(vout, w[0], w[1]);
        }
        if close {
            if let Some(s) = start {
                if let Some(&last) = path.last() {
                    record_vert_seg(vout, last, s);
                }
            }
        }
    }
    // A closed, non-thin axis-aligned rectangle is a drawn cell. Its two
    // vertical edges are candidate column boundaries, kept in the separate
    // `cells` channel so the ledger's thin-rule input is untouched.
    if close && (xmax - xmin) >= MAX_RULE_THICKNESS_PT && (ymax - ymin) >= MIN_VERT_RULE_PT {
        if let Some(rect) = axis_aligned_rect(path, start) {
            cells.push(rect);
        }
    }
    path.clear();
}

/// Collinear horizontal rule pieces closer than this in `y` ...
const RULE_RUN_Y_TOL_PT: f64 = 0.5;
/// ... and in `x` are one rule drawn in pieces (a header rule broken at every
/// column-rule join).
const RULE_RUN_JOIN_GAP_PT: f64 = 1.5;
/// Spans closer than this many em are one text run of the line.
const TEXT_RUN_GAP_EM: f64 = 0.5;
/// A rule drawn in pieces (a header rule broken at every column-rule join)
/// that reaches past either end of the text run above it by more than this
/// many em is a table rule (a header rule under a centred caption or under a
/// row of column labels), not an underline: an underline hugs the text it
/// marks. A single-stroke rule is left to the plain overlap test.
const MAX_UNDERLINE_OVERHANG_EM: f64 = 2.0;

/// Pieces a rule must be drawn in to count as a table rule.
const MIN_TABLE_RULE_PIECES: usize = 2;

/// The x-extent of the continuous rule `seg` belongs to (collinear pieces
/// chained without a gap wider than [`RULE_RUN_JOIN_GAP_PT`]) and its number
/// of pieces.
fn rule_run(segs: &[(f64, f64, f64)], seg: (f64, f64, f64)) -> (f64, f64, usize) {
    let (mut x0, mut x1) = (seg.1, seg.2);
    loop {
        let mut grew = false;
        for &(y, a, b) in segs {
            if (y - seg.0).abs() <= RULE_RUN_Y_TOL_PT && a <= x1 + RULE_RUN_JOIN_GAP_PT && b >= x0 - RULE_RUN_JOIN_GAP_PT && (a < x0 || b > x1) {
                x0 = x0.min(a);
                x1 = x1.max(b);
                grew = true;
            }
        }
        if !grew {
            // Distinct pieces: a producer (or the walker) may record one
            // stroke twice, which is still one piece.
            let mut starts: Vec<i64> = segs
                .iter()
                .filter(|&&(y, a, b)| (y - seg.0).abs() <= RULE_RUN_Y_TOL_PT && a >= x0 && b <= x1)
                .map(|&(_, a, _)| (a * 10.0).round() as i64)
                .collect();
            starts.sort_unstable();
            starts.dedup();
            let pieces = starts.len();
            return (x0, x1, pieces);
        }
    }
}

/// The x-extent of the text run holding the span `(x0, x1)`: neighbours in
/// `sorted` (`(x0, x1, size)` by `x0`) joined while the gap stays a word space.
fn text_run(sorted: &[(f64, f64, f64)], span: (f64, f64)) -> (f64, f64) {
    let (mut x0, mut x1) = span;
    let Some(at) = sorted.iter().position(|s| s.0 == span.0 && s.1 == span.1) else {
        return span;
    };
    for &(a, b, size) in &sorted[at + 1..] {
        if a > x1 + TEXT_RUN_GAP_EM * size {
            break;
        }
        x1 = x1.max(b);
    }
    for &(a, b, size) in sorted[..at].iter().rev() {
        if b < x0 - TEXT_RUN_GAP_EM * size {
            break;
        }
        x0 = x0.min(a);
    }
    (x0, x1)
}

/// Mark the spans of each (non-table) visual line that sit directly above a
/// thin horizontal rule as underlined. A rule qualifies when its device `y` sits
/// a small distance below the span's baseline (PDF y-axis up) and it horizontally
/// overlaps the span.
pub(super) fn mark_underlines(
    lines: &mut [Vec<Span>],
    segs: &[(f64, f64, f64)],
    covered_lines: &std::collections::HashSet<usize>,
) {
    for (li, line) in lines.iter_mut().enumerate() {
        if covered_lines.contains(&li) {
            continue;
        }
        let mut sorted: Vec<(f64, f64, f64)> = line.iter().map(|s| (s.x, s.x + s.advance, s.size.max(0.1))).collect();
        sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for span in line.iter_mut() {
            if span.is_underline || span.is_vertical {
                continue;
            }
            let size = span.size.max(0.1);
            let baseline = span.y;
            let sx0 = span.x;
            let sx1 = span.x + span.advance;
            let span_w = (sx1 - sx0).max(0.1);
            for &(sy, rx0, rx1) in segs {
                let d = baseline - sy; // positive when the rule is below the baseline
                if !(0.05 * size..=0.5 * size).contains(&d) {
                    continue;
                }
                let overlap = (sx1.min(rx1) - sx0.max(rx0)).max(0.0);
                // A rule that hugs the span horizontally, or a rule of about the
                // same width as the span that overlaps it.
                let wide_enough = overlap / span_w >= 0.5;
                let similar_width = (rx1 - rx0).abs() - span_w <= 0.4 * size;
                let overhang = MAX_UNDERLINE_OVERHANG_EM * size;
                let (tx0, tx1) = text_run(&sorted, (sx0, sx1));
                let (ux0, ux1, pieces) = rule_run(segs, (sy, rx0, rx1));
                if pieces >= MIN_TABLE_RULE_PIECES && (ux0 < tx0 - overhang || ux1 > tx1 + overhang) {
                    continue;
                }
                if wide_enough || (similar_width && overlap > 0.0) {
                    span.is_underline = true;
                    break;
                }
            }
        }
    }
}

/// Append extracted vertical margin text to the page body text.
///
/// Vertical runs are side furniture (arXiv side stamps, running headers): when
/// layout analysis / human reading order is enabled they must stay out of the
/// body prose, or the stamp is injected mid-paragraph. The caller still emits
/// the margin blocks for zone inspectors either way. Without layout analysis
/// the legacy append behavior is kept.
pub(super) fn append_vertical_text(text: &mut String, vertical_text: &str, detect_layout: bool) {
    if vertical_text.is_empty() || detect_layout {
        return;
    }
    if !text.is_empty() {
        if text.ends_with('\n') {
            text.push('\n');
        } else {
            text.push_str("\n\n");
        }
    }
    text.push_str(vertical_text);
}
