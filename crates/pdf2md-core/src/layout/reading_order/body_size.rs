// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Reading order recovery, multi-column stream separation, and structured DocBlock generation.

use super::*;

/// Robustly estimate the body (regular prose) font size for a page.
///
/// The median is a poor anchor for heading detection: when a page carries many
/// mid-size headings (outlines, structured reports), the heading sizes pull the
/// median up to the heading size, so `size >= body * 1.25` no longer fires and
/// the headings hide themselves. Instead take the most frequent size class —
/// the mode — and, when several classes tie for frequency, the *smallest* of
/// them. Body text is the smallest regular size class and headings are larger,
/// so this keeps the heading threshold anchored on the body and never lets the
/// headings inflate it.
///
/// A nominal size never arrives as one exact number: glyph advances and the
/// producer's own text-matrix rounding make a single 10pt body emit as
/// 9.8/9.9/10.0/10.1/10.2. Quantizing to a tenth of a point (the previous
/// approach) left those in separate bins, so on a page whose small
/// table/caption text is perfectly uniform (every 7pt cell line identical) that
/// one bin could out-vote the spread-out prose and drag `body_size` down to the
/// small text's size. Every real body line then measured `>= 1.3x body` and was
/// mistaken for a heading. Cluster near-identical sizes first, then vote, so the
/// body and the genuinely smaller table text stay separate classes but the
/// body's own metric jitter does not split its vote.
pub(crate) fn estimate_body_size(sizes: &[f64]) -> f64 {
    body_cluster(sizes).map_or(10.0, |(size, _)| size.max(1.0))
}

/// Relative width of one size class in the body-size vote. 5% keeps a 7pt
/// table separate from a 10pt body (30% apart) while merging the ~2-4% jitter
/// one nominal size carries.
const CLUSTER_TOL: f64 = 0.05;

/// The winning size class of [`estimate_body_size`]'s vote: its anchor size
/// and how many sizes voted for it. `None` when no size is usable.
fn body_cluster(sizes: &[f64]) -> Option<(f64, usize)> {
    let mut sorted: Vec<f64> = sizes
        .iter()
        .copied()
        .filter(|s| s.is_finite() && *s > 0.0)
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    // Greedy 1-D clustering: a size joins the current cluster while it is within
    // `CLUSTER_TOL` of that cluster's anchor (its smallest member), so jitter
    // chains cannot drift the anchor upward past a genuinely distinct size.
    let mut clusters: Vec<(f64, usize)> = Vec::new();
    for &s in &sorted {
        match clusters.last_mut() {
            Some((anchor, count)) if s <= *anchor * (1.0 + CLUSTER_TOL) => *count += 1,
            _ => clusters.push((s, 1)),
        }
    }

    // Body is the size class with the most lines. Clusters are ascending, so
    // keeping the first on an equal count preserves the old smallest-on-tie rule.
    let (mut best, mut best_count) = clusters[0];
    for &(anchor, count) in &clusters[1..] {
        if count > best_count {
            best = anchor;
            best_count = count;
        }
    }
    Some((best, best_count))
}

/// Most figures a line without letters may carry and still read as chart data
/// labels that happen to share a baseline (`87`, `62 62`, `87 87 87`, `15%`)
/// rather than a row of a numeric table, which carries a figure per column.
const DATA_LABEL_MAX_TOKENS: usize = 3;

/// Fewest lines the worded text must cast for its own size class before that
/// class can stand in for a vote the data labels won: one table title and a
/// two-line note over a page of numbers are not the page's running text.
const MIN_WORDED_BODY_LINES: usize = 3;

/// Whether a line is a short run of figures with no word in it: a chart data
/// label, an axis tick, a map's value label.
fn is_data_label_line(line: &[Span]) -> bool {
    !line.iter().any(|s| s.text.chars().any(char::is_alphabetic)) && token_count(line) <= DATA_LABEL_MAX_TOKENS
}

/// Whitespace-separated tokens on a line. A producer draws one figure as
/// several glyph runs (`7`|`3`), so a token boundary is a space in the text or
/// a gap wider than an inter-word space between runs, as the renderer reads it.
fn token_count(line: &[Span]) -> usize {
    let mut tokens = 0usize;
    let mut prev_end: Option<f64> = None;
    let mut spaced = false;
    for s in line {
        if s.text.trim().is_empty() {
            spaced = true;
            continue;
        }
        let words = s.text.split_whitespace().count();
        let joins_previous = match prev_end {
            Some(end) => {
                !spaced && !s.text.starts_with(char::is_whitespace) && s.x - end <= WORD_GAP_EM * s.size.max(0.1)
            }
            None => false,
        };
        tokens += words - usize::from(joins_previous);
        prev_end = Some(s.x + s.word_advance);
        spaced = s.text.ends_with(char::is_whitespace);
    }
    tokens
}

/// Computes the body (regular prose) font size for a full page's lines — the
/// same anchor `build_doc_blocks` already uses to classify a line as a
/// title/heading, now also the anchor the render functions below use to
/// decide when to emit `#`/`##`/`###` instead of flat text.
///
/// A line chart's data labels sit on dozens of baselines of their own, one or
/// a few small figures each, so a vote of one per line lets them outnumber the
/// page's fifteen prose lines and drag the body down to the label size: every
/// prose line then measured 1.4x "body" and became a heading, and the section
/// title an H1. The worded lines are therefore also voted alone, without the
/// data labels, and the larger of the two winners is the body. Labels can
/// never lower the body below the running text this way, yet still raise it:
/// a map whose large value labels are the page's only text besides a caption
/// keeps them as its body instead of grading every label a heading.
pub(crate) fn body_size_for(lines: &[Vec<Span>]) -> f64 {
    let line_size = |l: &Vec<Span>| l.iter().map(|s| s.size).fold(0.0f64, f64::max);
    let sizes: Vec<f64> = lines.iter().map(line_size).filter(|s| *s > 0.0).collect();
    let all = estimate_body_size(&sizes).max(1.0);
    let worded: Vec<f64> =
        lines.iter().filter(|l| !is_data_label_line(l)).map(line_size).filter(|s| *s > 0.0).collect();
    match body_cluster(&worded) {
        // Only a distinct, larger class replaces the vote: within one class the
        // anchor stays the vote's own (its smallest member, a page number
        // included), so a page without chart labels keeps its body exactly.
        Some((size, count)) if count >= MIN_WORDED_BODY_LINES && size > all * (1.0 + CLUSTER_TOL) => size,
        _ => all,
    }
}

// ---------------------------------------------------------------------------
// Structural Markdown emission (R7): headings (#, ##, ###) and lists (-, 1.)
// ---------------------------------------------------------------------------
//
// `build_doc_blocks` above already classifies each line into "title" /
// "heading" / "list" / "body" for the JSON `blocks` output, but nothing
// consulted that classification when building the actual Markdown string —
// every renderer in this module emitted flat text with only inline
// `**bold**`/`*italic*` emphasis, regardless of a line's role. A heading
// looked exactly like a paragraph that happened to be bold.
//
// This section is the shared classifier + formatter every render entry point
// (`render_cluster`, `render_human_order`, `render_math_stream` in
// latex_math.rs, `render_with_tables` in tables/mod.rs) now calls per line,
// so the emitted Markdown and the `blocks` JSON list are never a "heading"
// according to one and flat text according to the other.
//
// The heading-level thresholds mirror `layout::semantic::detect_heading`
// (a statistical 3-level H1/H2/H3 classifier that already existed, already
// tested, but lived only in the separate `ModernLayoutEngine`/`xy_cut`
// pipeline `convert_pdf_bytes_to_markdown` never calls) adapted onto the
// `Span`-based lines this live pipeline actually uses, anchored on
// `body_size_for`'s mode-based estimate rather than semantic.rs's median
// (see `estimate_body_size`'s own doc comment for why the mode is the safer
// anchor). List-item detection similarly mirrors
// `layout::semantic::detect_list_item`'s marker checks (bullets, checkboxes,
// ordered markers), adapted to slice the marker off a `Span` line instead of
// a `TextLine`'s first `TextWord`.

thread_local! {
    /// Body size of the whole page while its side-by-side regions render.
    static PAGE_BODY_SIZE: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Restores the previous page body size when dropped.
pub(crate) struct PageBodySizeScope(Option<f64>);

impl Drop for PageBodySizeScope {
    fn drop(&mut self) {
        PAGE_BODY_SIZE.with(|c| c.set(self.0));
    }
}

/// Make the renderers measure headings against the whole page's body size
/// while one region of it (a side of a side-by-side band) renders: a region
/// holding a few bold names or a short table must not promote them to headings
/// only because the page's running text sits in another region.
pub(crate) fn scope_page_body_size(size: f64) -> PageBodySizeScope {
    PageBodySizeScope(PAGE_BODY_SIZE.with(|c| c.replace(Some(size))))
}

/// The body size a renderer classifies headings and paragraphs against: the
/// page's, while a region of it renders, else the lines' own.
pub(crate) fn render_body_size_for(lines: &[Vec<Span>]) -> f64 {
    PAGE_BODY_SIZE.with(|c| c.get()).unwrap_or_else(|| body_size_for(lines))
}
