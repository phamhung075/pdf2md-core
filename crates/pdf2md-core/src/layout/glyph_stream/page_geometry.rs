// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! PDF content-stream glyph extraction, font metric resolution, and 2D span aggregation.

use super::*;

/// Height of the page media box in device points (best effort), accounting for page rotation.
pub fn page_height_of(doc: &Document, page_id: ObjectId) -> Option<f64> {
    let (_, h, _) = page_display_size(doc, page_id);
    Some(h)
}

/// Resolve an inheritable page attribute (`/Rotate`, `/MediaBox`, `/CropBox`)
/// by climbing the `/Pages` parent chain, cycle- and depth-bounded. PDF viewers
/// inherit these from ancestors, but the glyph engine previously read only the
/// page dictionary; a page that inherits its `/Rotate` or box from `/Pages`
/// therefore got the wrong orientation/geometry.
pub(super) fn inherited_page_object<'a>(
    doc: &'a Document,
    page_id: ObjectId,
    key: &[u8],
) -> Option<&'a Object> {
    let mut seen: Vec<ObjectId> = Vec::new();
    let mut cur = Some(page_id);
    while let Some(id) = cur {
        if seen.len() >= 32 || seen.contains(&id) {
            break;
        }
        seen.push(id);
        let Ok(dict) = doc.get_dictionary(id) else { break };
        if let Ok(o) = dict.get(key) {
            return deref(doc, o);
        }
        cur = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
    }
    None
}

/// Initial coordinate transformation matrix and display height for a page,
/// taking into account the page /Rotate attribute (0, 90, 180, 270 degrees clockwise)
/// and /MediaBox / /CropBox boundaries. All three are inherited from the
/// `/Pages` ancestors when absent on the page itself.
pub(crate) fn page_initial_transform(doc: &Document, page_id: ObjectId) -> (Mtx, f64) {
    let (m, h, _) = page_display_size(doc, page_id);
    (m, h)
}

/// Initial coordinate transformation matrix plus the page's *display* height
/// and width in device points, taking into account the page /Rotate attribute
/// (0, 90, 180, 270 degrees clockwise) and /MediaBox / /CropBox boundaries. All
/// three are inherited from the `/Pages` ancestors when absent on the page
/// itself.
pub(crate) fn page_display_size(doc: &Document, page_id: ObjectId) -> (Mtx, f64, f64) {
    let rotate = inherited_page_object(doc, page_id, b"Rotate")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let rotate = ((rotate % 360) + 360) % 360;

    let box_obj = inherited_page_object(doc, page_id, b"CropBox")
        .or_else(|| inherited_page_object(doc, page_id, b"MediaBox"))
        .and_then(|o| o.as_array().ok());

    let (x0, y0, x1, y1) = if let Some(b) = box_obj {
        let g = |i: usize| -> f64 {
            b.get(i)
                .and_then(|o| deref(doc, o))
                .and_then(|o| o.as_float().ok().map(|f| f as f64).or_else(|| o.as_i64().ok().map(|v| v as f64)))
                .unwrap_or(0.0)
        };
        (g(0), g(1), g(2), g(3))
    } else {
        (0.0, 0.0, 595.0, 842.0)
    };

    let w = (x1 - x0).abs();
    let h = (y1 - y0).abs();

    match rotate {
        90 => (Mtx::from_parts(0.0, -1.0, 1.0, 0.0, -y0, x1), w, h),
        180 => (Mtx::from_parts(-1.0, 0.0, 0.0, -1.0, x1, y1), h, w),
        270 => (Mtx::from_parts(0.0, 1.0, -1.0, 0.0, y1, -x0), w, h),
        _ => (Mtx::ID, h, w),
    }
}

/// Largest offset between the two copies of an overstruck (faux-bold) run, as
/// a fraction of the font size, with an absolute floor in points for small text.
pub(super) const OVERSTRIKE_MAX_SHIFT_EM: f64 = 0.2;
pub(super) const OVERSTRIKE_MIN_SHIFT_PT: f64 = 0.75;
/// Fraction of the first copy's advance a second same-text span may be shifted
/// along the baseline and still be its overstrike. A faux-bold copy overlaps its
/// twin almost entirely; one shifted by most of an advance is the next glyph of
/// a doubled letter (`ll` drawn per glyph), which small narrow text can bring
/// inside the em-based tolerance above.
const OVERSTRIKE_MAX_SHIFT_ADVANCE: f64 = 0.5;

/// Share of a run's last glyph, from that glyph's origin, inside which a
/// following whitespace-only span lies on top of the run's ink. A word space
/// follows a glyph at its advance; a space that starts before the middle of
/// the glyph is another object's padding drawn over it (a table cell whose
/// text object opens with spaces left of its right-aligned value).
const PADDING_ON_INK_GLYPH: f64 = 0.5;
/// How far, in ems, the next glyph may start inside the preceding run's
/// advance and still continue it. A run whose stated advance overruns the
/// next run by more is wider than its ink (its advance is not a reliable
/// glyph position), so a space on it is not judged as padding.
const NEXT_GLYPH_OVERLAP_EM: f64 = 0.1;
/// Longest run, in glyphs, whose last glyph a padding space is judged
/// against: a value drawn glyph by glyph or in short kerned pieces. A longer
/// run's stated advance drifts from its ink (tracking, metrics), so where its
/// last glyph sits is not known closely enough.
const MAX_PADDED_RUN_GLYPHS: usize = 3;

/// Drop a whitespace-only span of an x-sorted line that starts on top of the
/// last glyph of the preceding ink run (see [`PADDING_ON_INK_GLYPH`]) when the
/// run after it continues that word (starts within a word gap of the run's
/// end, not inside it). Sorted between two glyphs of one value it split it (`380.9` read
/// `3 80.9`); it separates nothing. Padding before a real gap, or before
/// more whitespace, keeps its place.
fn drop_padding_on_ink(line: &mut Vec<Span>) {
    let mut kept: Vec<Span> = Vec::with_capacity(line.len());
    for i in 0..line.len() {
        let span = &line[i];
        let next = line[i + 1..].iter().find(|s| !s.text.trim().is_empty());
        let on_ink = span.text.trim().is_empty()
            && kept.last().zip(next).is_some_and(|(p, n): (&Span, &Span)| {
                let count = p.text.chars().count();
                let glyphs = count.max(1) as f64;
                let end = p.x + p.advance;
                let last_glyph_mid = end - PADDING_ON_INK_GLYPH * p.advance / glyphs;
                let ends_in_ink = p.text.chars().last().is_some_and(|c| !c.is_whitespace());
                let gap = n.x - end;
                let continues = !n.text.starts_with(char::is_whitespace)
                    && gap < crate::layout::reading_order::WORD_GAP_EM * n.size
                    && gap > -NEXT_GLYPH_OVERLAP_EM * n.size;
                count <= MAX_PADDED_RUN_GLYPHS && ends_in_ink && continues && span.x < last_glyph_mid
            });
        if !on_ink {
            kept.push(span.clone());
        }
    }
    *line = kept;
}

/// A mark raised over its line is smaller than this share of the line's size.
const RAISED_MARK_SIZE: f64 = 0.8;

/// Longest raised mark, in characters (`16, 17, 18`).
const RAISED_MARK_CHARS: usize = 10;
/// How far a mark is raised, in em of its line.
const RAISED_BY_EM: std::ops::RangeInclusive<f64> = 0.15..=0.5;

/// Baseline and size of a run: those of its first span, or of the text after it
/// when the run opens with a raised mark (`⋆ of the flow`, `24 This`).
pub(super) fn baseline_of(run: &[Span]) -> (f64, f64) {
    let first = &run[0];
    let own = (first.y, first.size.max(0.1));
    let Some(at) = run.iter().position(|s| first.size < RAISED_MARK_SIZE * s.size && !s.text.trim().is_empty()) else {
        return own;
    };
    let text = &run[at];
    let chars: usize = run[..at].iter().map(|s| s.text.trim().chars().count()).sum();
    let raised = RAISED_BY_EM.contains(&((first.y - text.y) / text.size));
    if raised && chars <= RAISED_MARK_CHARS { (text.y, text.size) } else { own }
}

/// Group consecutive spans into runs by device baseline y, preserving
/// stream order, then merge adjacent same-visual-line runs and sort lines
/// top-to-bottom. This is the line model used both for the plain text renderer
/// and for table detection.
pub fn build_lines(spans: &[Span]) -> Vec<Vec<Span>> {
    if spans.is_empty() {
        return Vec::new();
    }

    // Group consecutive spans into runs by device baseline y, preserving
    // stream order.
    let mut runs: Vec<Vec<Span>> = Vec::new();
    for span in spans {
        let eps = 0.5 * span.size.max(0.1);
        match runs.last_mut() {
            Some(last) if (span.y - last.last().unwrap().y).abs() <= eps => last.push(span.clone()),
            _ => runs.push(vec![span.clone()]),
        }
    }

    // Sort all runs top-to-bottom by device baseline y.
    let mut runs: Vec<((f64, f64), Vec<Span>)> = runs.into_iter().map(|run| (baseline_of(&run), run)).collect();
    runs.sort_by(|a, b| b.0 .0.partial_cmp(&a.0 .0).unwrap_or(std::cmp::Ordering::Equal));

    // Merge runs that sit on the same visual baseline y (after sorting by y,
    // runs from different columns on the same row are now adjacent).
    let mut lines: Vec<Vec<Span>> = Vec::new();
    let mut line_y = f64::INFINITY;
    for ((y, size), run) in runs {
        match lines.last_mut() {
            Some(last) if (y - line_y).abs() <= 0.5 * size => last.extend(run),
            _ => {
                lines.push(run);
                line_y = y;
            }
        }
    }

    // Within each visual line, sort spans left-to-right by x, using stable sort
    // to preserve stream order for glyphs sharing the same x position.
    for line in &mut lines {
        line.sort_by(|a, b| {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        });
        drop_padding_on_ink(line);

        // Deduplicate overstrike / shadow spans (faux-bolding):
        // In many PDFs (invoices, pay slips, forms), bold text is created by drawing identical
        // glyphs twice at the same or micro-shifted coordinates. The shift is the same
        // small fraction of the em in either direction (a shadow is offset diagonally),
        // far below the pitch separating identical text on adjacent lines or cells.
        let mut deduped: Vec<Span> = Vec::with_capacity(line.len());
        for span in line.drain(..) {
            let is_duplicate = if let Some(prev) = deduped.last_mut() {
                if prev.text == span.text {
                    let dx = (span.x - prev.x).abs();
                    let dy = (span.y - prev.y).abs();
                    let max_shift = (OVERSTRIKE_MAX_SHIFT_EM * span.size).max(OVERSTRIKE_MIN_SHIFT_PT);
                    let within_advance = prev.advance <= 0.0 || dx < OVERSTRIKE_MAX_SHIFT_ADVANCE * prev.advance;
                    if dx <= max_shift && dy <= max_shift && within_advance {
                        prev.is_bold = true;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };
            if !is_duplicate {
                deduped.push(span);
            }
        }
        *line = deduped;
    }

    lines
}

#[cfg(test)]
#[path = "padding_on_ink_tests.rs"]
mod padding_on_ink_tests;
