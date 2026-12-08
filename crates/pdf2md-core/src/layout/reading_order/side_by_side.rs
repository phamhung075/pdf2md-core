// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Page regions that sit side by side across a vertical whitespace gutter.
//!
//! A statistical yearbook prints two figures next to each other (a table on
//! the left half, a chart or another table on the right half), or two prose
//! columns. The engine's visual lines run across the whole page, so every
//! later stage (table detection, headings, reading order) saw one line made of
//! both halves: titles of both figures merged, rows of the two tables woven
//! into one grid, notes glued into cells. A vertical whitespace corridor that
//! runs the full height of a band of lines separates two independent regions;
//! this module finds such bands and splits their lines into a left and a right
//! region, which are then processed (tables included) and read one after the
//! other. A single wide table also has corridors (its column gaps) running its
//! full height, but its two sides share every row's baseline: such a band is
//! left whole.

use super::*;
use super::side_by_side_text::{is_prose, is_value_side, is_value_token};

/// Two runs closer than this many ems (of the later run's size) between the
/// first's advance end and the second's origin touch.
const TOUCH_EM: f64 = 0.15;
/// Lines whose baseline lies within this fraction of the page height from the
/// top or bottom edge are running heads/feet (folios): they never join a band,
/// so the page furniture passes still find them at the page's edges.
const MARGIN_FRACTION: f64 = 0.06;
/// A rule this many ems below a baseline is clear of its descenders (an
/// underline sits closer).
const RULE_CLEARANCE_EM: f64 = 0.3;
/// A band closed by a line within this many body ems of its last baseline,
/// with a table row among the next `HEAD_LOOKAHEAD` lines, is that table's
/// header. A table row has `MIN_CELL_GAPS` gaps of `CELL_GAP_EM` body ems.
const BAND_CLEARANCE_EM: f64 = 2.5;
const HEAD_LOOKAHEAD: usize = 2;
const MIN_CELL_GAPS: usize = 2;
const CELL_GAP_EM: f64 = 1.0;
/// Consecutive label-only rows a table body may hold between value rows.
const MAX_BODY_LABEL_ROWS: usize = 2;
/// A table body row is at least this share value tokens.
const VALUE_ROW_SHARE: f64 = 0.5;
/// A band spans at least this many body ems from its first to its last
/// baseline: a table's staggered multi-line header (a few lines whose labels
/// sit on their own baselines) is no region of its own.
const MIN_BAND_HEIGHT_EM: f64 = 8.0;
/// A line within this many ems below the previous line ...
const CONTINUATION_GAP_EM: f64 = 2.0;
/// ... starting within this many ems of its left edge, at the same size
/// (within `CONTINUATION_SIZE_TOL`), is the last line of that paragraph.
const CONTINUATION_X_EM: f64 = 1.0;
const CONTINUATION_SIZE_TOL: f64 = 0.1;
/// A line ending in one of these ends its paragraph.
const SENTENCE_ENDS: [char; 4] = ['.', '!', '?', ':'];
/// Minimum gutter width, in ems of the body size of the lines.
const MIN_GUTTER_EM: f64 = 0.5;
/// The gutter's midpoint must sit inside the central part of the content
/// extent: this fraction of the extent is excluded at each side.
const GUTTER_EDGE_FRACTION: f64 = 0.2;
/// Each side of a band needs at least this many lines.
const MIN_SIDE_LINES: usize = 3;
/// Baselines closer than this (points) are the same row.
const BASELINE_TOL: f64 = 0.5;
/// Share of the two-sided lines whose halves sit on different baselines for
/// the halves to count as independent regions.
const MIN_OFFSET_SHARE: f64 = 0.3;
/// Minimum number of such offset lines (when there are enough two-sided lines
/// to count them).
const MIN_OFFSET_LINES: usize = 3;

/// One reading region of a page, in reading order.
pub(crate) enum PageRegion {
    /// Lines read in their natural top-to-bottom order.
    Full(Vec<Vec<Span>>),
    /// A band split at its gutter: the left region is read before the right.
    Split { left: Vec<Vec<Span>>, right: Vec<Vec<Span>> },
}

/// Inked horizontal extent of a span: its advance minus any leading or
/// trailing whitespace (a producer often draws a lone space at the column
/// edge, right against the gutter). `None` for a whitespace-only span.
fn ink_extent(s: &Span) -> Option<(f64, f64)> {
    let n = s.text.chars().count();
    let trimmed = s.text.trim();
    if trimmed.is_empty() || n == 0 {
        return None;
    }
    let per_char = s.advance / n as f64;
    let lead = s.text.chars().take_while(|c| c.is_whitespace()).count() as f64;
    let trail = s.text.chars().rev().take_while(|c| c.is_whitespace()).count() as f64;
    Some((s.x + lead * per_char, s.x + s.advance - trail * per_char))
}

/// Inked extents of a line's runs. A justified run's natural advance can
/// overrun the next run's origin (the producer tightened its word spacing), so
/// each extent is clipped at the origin of the run drawn after it. Runs that
/// touch (the next starts within `TOUCH_EM` of the previous one's advance
/// end: a word split at a kerning point, a run led by its inter-word space)
/// draw one stream of text: their extents merge, so the whitespace estimate
/// at a run's edge never opens a gutter inside a word or between two words.
pub(super) fn line_inks(line: &[Span]) -> Vec<(f64, f64)> {
    let mut order: Vec<&Span> = line.iter().collect();
    order.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(order.len());
    // Advance end of the previous inked run, while it is the last extent.
    let mut chain_end: Option<f64> = None;
    for (k, s) in order.iter().enumerate() {
        let Some((a, b)) = ink_extent(s) else {
            chain_end = None;
            continue;
        };
        let next = order[k + 1..].iter().map(|n| n.x).find(|x| *x > s.x);
        let b = next.map_or(b, |nx| b.min(nx)).max(a);
        let touches = chain_end.is_some_and(|e| s.x - e <= TOUCH_EM * s.size);
        match out.last_mut() {
            Some(last) if touches => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
        chain_end = Some(s.x + s.advance);
    }
    out
}

/// Remove `[a, b]` from every free interval.
fn subtract(free: &[(f64, f64)], a: f64, b: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(free.len() + 1);
    for &(lo, hi) in free {
        if b <= lo || a >= hi {
            out.push((lo, hi));
            continue;
        }
        if a > lo {
            out.push((lo, a));
        }
        if b < hi {
            out.push((b, hi));
        }
    }
    out
}

/// Geometry shared by the band search.
struct Frame<'a> {
    x0: f64,
    x1: f64,
    min_gutter: f64,
    /// Body font size of the lines.
    body: f64,
    page_height: f64,
    /// Drawn horizontal rules `(y, x0, x1)`.
    rules: &'a [(f64, f64, f64)],
}

impl Frame<'_> {
    fn in_margin(&self, line: &[Span]) -> bool {
        let y = line.first().map_or(0.0, |s| s.y);
        y > self.page_height * (1.0 - MARGIN_FRACTION) || y < self.page_height * MARGIN_FRACTION
    }

    /// Free intervals that can still be a gutter: wide enough, midpoint in the
    /// central part of the content extent.
    fn gutters(&self, free: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let edge = GUTTER_EDGE_FRACTION * (self.x1 - self.x0);
        free.iter()
            .copied()
            .filter(|(lo, hi)| {
                let mid = 0.5 * (lo + hi);
                hi - lo >= self.min_gutter && mid > self.x0 + edge && mid < self.x1 - edge
            })
            .collect()
    }

    /// Close the gutter under every drawn rule between the baselines of
    /// `above` and `below` (clear of both lines' glyphs): a rule drawn across
    /// the gutter separates the page into stacked sections, each read whole.
    fn cut_rules(&self, free: &[(f64, f64)], above: &[Span], below: &[Span]) -> Vec<(f64, f64)> {
        let (Some(a), Some(b)) = (above.first(), below.first()) else {
            return free.to_vec();
        };
        let (top, bottom) = (a.y - RULE_CLEARANCE_EM * a.size, b.y + b.size);
        let mut f = free.to_vec();
        for &(_, x0, x1) in self.rules.iter().filter(|r| r.0 < top && r.0 > bottom) {
            f = subtract(&f, x0, x1);
        }
        self.gutters(&f)
    }

    fn cut(&self, free: &[(f64, f64)], line: &[Span]) -> Vec<(f64, f64)> {
        let mut f = free.to_vec();
        for (a, b) in line_inks(line) {
            f = subtract(&f, a, b);
        }
        self.gutters(&f)
    }
}

/// Split a page's lines into side-by-side regions. `None` when no band was
/// found (the page keeps its single whole-page reading).
pub(crate) fn split_side_by_side(
    lines: &[Vec<Span>],
    page_height: f64,
    rules: &[(f64, f64, f64)],
) -> Option<Vec<PageRegion>> {
    let inks: Vec<(f64, f64)> = lines.iter().flat_map(|l| line_inks(l)).collect();
    let x0 = inks.iter().map(|e| e.0).fold(f64::INFINITY, f64::min);
    let x1 = inks.iter().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
    if !(x1 > x0) {
        return None;
    }
    let body = body_size_for(lines);
    let min_gutter = MIN_GUTTER_EM * body;
    let frame = Frame { x0, x1, min_gutter, body, page_height, rules };

    let mut regions = Vec::new();
    let mut full: Vec<Vec<Span>> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(band) = band_at(lines, i, &frame) else {
            full.push(lines[i].clone());
            i += 1;
            continue;
        };
        match band.halves {
            Some((left, right)) => {
                full.extend(band.tail);
                if !full.is_empty() {
                    regions.push(PageRegion::Full(std::mem::take(&mut full)));
                }
                regions.push(PageRegion::Split { left, right });
            }
            None => full.extend(lines[i..band.end].iter().cloned()),
        }
        i = band.end;
    }
    if !regions.iter().any(|r| matches!(r, PageRegion::Split { .. })) {
        return None;
    }
    if !full.is_empty() {
        regions.push(PageRegion::Full(full));
    }
    Some(regions)
}

/// First inked run of a line: `(x, baseline, size)`.
fn first_ink(l: &[Span]) -> Option<(f64, f64, f64)> {
    l.iter().find_map(|s| ink_extent(s).map(|e| (e.0, s.y, s.size)))
}

/// When `line` sits within a paragraph's leading below `prev`, at the same
/// size: `(prev's left x, line's left x, em)`.
fn next_line(prev: &[Span], line: &[Span]) -> Option<(f64, f64, f64)> {
    let ((px, py, ps), (x, y, size)) = (first_ink(prev)?, first_ink(line)?);
    let em = size.max(0.1);
    (py > y && py - y <= CONTINUATION_GAP_EM * em && (ps - size).abs() <= CONTINUATION_SIZE_TOL * ps.max(size))
        .then_some((px, x, em))
}

/// Whether `line` is the next line of the paragraph `prev` belongs to (same
/// left edge and size, within a paragraph's leading).
fn continues(prev: &[Span], line: &[Span]) -> bool {
    next_line(prev, line).is_some_and(|(px, x, em)| (px - x).abs() <= CONTINUATION_X_EM * em)
}

/// Left and right regions of an accepted band.
type Halves = (Vec<Vec<Span>>, Vec<Vec<Span>>);

/// A run of lines sharing one gutter.
struct Band {
    /// End (exclusive) of the run.
    end: usize,
    /// Left halves of the run's first lines that end the full-width paragraph
    /// above it: they are read with that paragraph, before the band.
    tail: Vec<Vec<Span>>,
    /// The left and right regions, when the run is accepted as a band.
    halves: Option<Halves>,
}

/// The run of lines starting at line `i` that share one gutter. `None` when
/// line `i` leaves no gutter open (or is page furniture).
fn band_at(lines: &[Vec<Span>], i: usize, frame: &Frame) -> Option<Band> {
    if frame.in_margin(&lines[i]) {
        return None;
    }
    let mut free = frame.cut(&[(frame.x0, frame.x1)], &lines[i]);
    if free.is_empty() {
        return None;
    }
    let mut end = i + 1;
    while end < lines.len() && !frame.in_margin(&lines[end]) {
        let next = frame.cut(&frame.cut_rules(&free, &lines[end - 1], &lines[end]), &lines[end]);
        if next.is_empty() {
            break;
        }
        free = next;
        end += 1;
    }
    let (lo, hi) = free
        .iter()
        .copied()
        .max_by(|a, b| (a.1 - a.0).partial_cmp(&(b.1 - b.0)).unwrap_or(std::cmp::Ordering::Equal))?;
    let gx = 0.5 * (lo + hi);
    let end = tail::heading_tail_start(lines, i, end, gx, frame);
    let (left, right) = split_lines(&lines[i..end], gx);
    let two_sided: Vec<(f64, f64)> = lines[i..end]
        .iter()
        .filter_map(|l| side_baselines(l, gx))
        .collect();
    let height = lines[i].first().zip(lines[end - 1].first()).map_or(0.0, |(a, b)| a.y - b.y);
    let accepted = height >= MIN_BAND_HEIGHT_EM * frame.body
        && !heads_table(lines, i, end, &frame)
        && left.len() >= MIN_SIDE_LINES
        && right.len() >= MIN_SIDE_LINES
        && ((is_prose(&left) && is_prose(&right))
            || (baselines_independent(&two_sided)
                && !is_value_side(&left)
                && !is_value_side(&right)));
    if !accepted {
        return Some(Band { end, tail: Vec::new(), halves: None });
    }
    // A full-width paragraph just above the band runs on into its left side:
    // those left halves belong to the paragraph, not to the left region.
    let tail_len = if i > 0 && crosses(&lines[i - 1], gx) {
        let mut k = 0;
        let mut prev: &[Span] = &lines[i - 1];
        while i + k < end && continues(prev, &lines[i + k]) {
            prev = &lines[i + k];
            k += 1;
        }
        k
    } else {
        0
    };
    let (tail, _) = split_lines(&lines[i..i + tail_len], gx);
    let (_, tail_right) = split_lines(&lines[i..i + tail_len], gx);
    let (mut left, rest_right) = split_lines(&lines[i + tail_len..end], gx);
    let mut right: Vec<Vec<Span>> = tail_right.into_iter().chain(rest_right).collect();
    // A paragraph of a prose side beside a figure runs on into full-width
    // lines under the band: they are read with that side, before the figure
    // when the prose is on the left.
    let Some((prose_left, n)) = run_on(lines, end, &left, &right, frame) else {
        return Some(Band { end, tail, halves: Some((left, right)) });
    };
    let side = if prose_left { &mut left } else { &mut right };
    side.extend(lines[end..end + n].iter().cloned());
    Some(Band { end: end + n, tail, halves: Some((left, right)) })
}

/// Lines from `end` on that carry on the unfinished last paragraph of the one
/// prose side of a band (the other side being a figure): `(prose side is
/// left, line count)`. The first starts at or left of the prose side's left
/// edge, at its size, within a paragraph's leading below its last line; the
/// rest each continue the line above.
fn run_on(lines: &[Vec<Span>], end: usize, left: &[Vec<Span>], right: &[Vec<Span>], frame: &Frame) -> Option<(bool, usize)> {
    let prose_left = is_prose(left);
    if prose_left == is_prose(right) {
        return None;
    }
    let side = if prose_left { left } else { right };
    let last = side.last()?;
    let text: String = last.iter().map(|s| s.text.as_str()).collect();
    if text.trim_end().ends_with(SENTENCE_ENDS) {
        return None;
    }
    let side_x = side.iter().filter_map(|l| first_ink(l)).map(|f| f.0).fold(f64::INFINITY, f64::min);
    let first = lines.get(end).filter(|l| !frame.in_margin(l))?;
    let (_, x, em) = next_line(last, first)?;
    if x > side_x + CONTINUATION_X_EM * em {
        return None;
    }
    let mut n = 1;
    while lines.get(end + n).is_some_and(|l| !frame.in_margin(l) && continues(&lines[end + n - 1], l)) {
        n += 1;
    }
    Some((prose_left, n))
}

/// Whether the band `start..end` is a table's staggered header: the line
/// closing it starts within `BAND_CLEARANCE_EM` body ems of the band's last
/// baseline, a table row is among the `HEAD_LOOKAHEAD` lines from there, and
/// the table rows below (across up to `MAX_BODY_LABEL_ROWS` label-only rows
/// at a time) run deeper than the band (a header is shorter than the body it
/// heads; a long grid of dates and names is no header).
fn heads_table(lines: &[Vec<Span>], start: usize, end: usize, frame: &Frame) -> bool {
    let first_y = |l: &Vec<Span>| l.first().map(|s| s.y);
    let (Some(top), Some(last), Some(next)) =
        (first_y(&lines[start]), first_y(&lines[end - 1]), lines.get(end).and_then(first_y))
    else {
        return false;
    };
    if last - next > BAND_CLEARANCE_EM * frame.body {
        return false;
    }
    let Some(first_row) = lines[end..].iter().take(HEAD_LOOKAHEAD).position(|l| is_grid_row(l, frame.body)) else {
        return false;
    };
    // The body runs on across label-only rows (a `Total` line over its
    // values, a section label): a few of them in a row do not end it.
    let mut body_bottom = next;
    let mut labels = 0;
    for l in &lines[end + first_row..] {
        if is_grid_row(l, frame.body) {
            body_bottom = first_y(l).map_or(body_bottom, |y| body_bottom.min(y));
            labels = 0;
        } else {
            labels += 1;
            if labels > MAX_BODY_LABEL_ROWS {
                break;
            }
        }
    }
    next - body_bottom > top - last
}

/// Whether a line is a table body row: several runs apart by cell-wide gaps,
/// mostly values (a directory line of names is no table row).
fn is_grid_row(line: &[Span], body: f64) -> bool {
    let tokens: Vec<&str> = line.iter().flat_map(|s| s.text.split_whitespace()).collect();
    let values = tokens.iter().filter(|t| is_value_token(t)).count();
    if (values as f64) < VALUE_ROW_SHARE * tokens.len() as f64 {
        return false;
    }
    let mut inks = line_inks(line);
    inks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    inks.windows(2).filter(|p| p[1].0 - p[0].1 >= CELL_GAP_EM * body).count() >= MIN_CELL_GAPS
}

/// Whether a line has ink on both sides of `gx` or across it.
fn crosses(line: &[Span], gx: f64) -> bool {
    let inks = line_inks(line);
    inks.iter().any(|e| e.0 < gx && e.1 > gx)
        || (inks.iter().any(|e| e.1 <= gx) && inks.iter().any(|e| e.0 >= gx))
}

/// Split each line's spans at `gx` (by run origin: no ink crosses the
/// gutter); empty halves dropped.
fn split_lines(lines: &[Vec<Span>], gx: f64) -> (Vec<Vec<Span>>, Vec<Vec<Span>>) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for l in lines {
        let (a, b): (Vec<Span>, Vec<Span>) = l.iter().cloned().partition(|s| s.x < gx);
        if a.iter().any(|s| !s.text.trim().is_empty()) {
            left.push(a);
        }
        if b.iter().any(|s| !s.text.trim().is_empty()) {
            right.push(b);
        }
    }
    (left, right)
}

/// Baseline of each half of a line that has ink on both sides of `gx`: the
/// baseline of the half's longest run (a raised footnote marker is ignored).
fn side_baselines(line: &[Span], gx: f64) -> Option<(f64, f64)> {
    let base = |left: bool| {
        line.iter()
            .filter(|s| !s.text.trim().is_empty() && ((s.x < gx) == left))
            .max_by_key(|s| s.text.trim().chars().count())
            .map(|s| s.y)
    };
    Some((base(true)?, base(false)?))
}

/// Whether the halves run on their own baselines: enough two-sided lines sit
/// on different baselines, and not only in the upper rows (a wide table's
/// header labels may be offset from its year headers, its body rows never).
fn baselines_independent(two_sided: &[(f64, f64)]) -> bool {
    let offset: Vec<bool> = two_sided.iter().map(|(a, b)| (a - b).abs() >= BASELINE_TOL).collect();
    let count = offset.iter().filter(|o| **o).count();
    if (count as f64) < MIN_OFFSET_SHARE * two_sided.len() as f64 {
        return false;
    }
    if two_sided.len() < MIN_OFFSET_LINES {
        return true;
    }
    // Offsets in the lower half too: a wide table's staggered header sits
    // above body rows that all share their baselines.
    let lower = &offset[offset.len() / 2..];
    count >= MIN_OFFSET_LINES && lower.iter().any(|o| *o)
}

#[path = "side_by_side_tail.rs"]
mod tail;

#[cfg(test)]
#[path = "side_by_side_tests.rs"]
mod tests;
