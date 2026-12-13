// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Vector chart regions on a text page.
//!
//! A chart's labels are small, numerous and laid out on a grid of their own:
//! left among the body lines they become false tables (an axis column beside a
//! legend column), they out-vote the body text in the body-size estimate (so
//! every real body line grades as a heading), and they are woven line by line
//! into the prose beside the plot. A chart is recognised from a value axis
//! next to painted plot ink ([`axis`]), grown into its region with the chart's
//! own text ([`region`]), then taken out of the page's lines before table,
//! heading and reading-order analysis. A placeholder line holds its place in
//! the reading order; after rendering, the placeholder is replaced by the
//! chart's text as one compact block ([`compose`]).

mod axis;
mod bar_ends;
mod bar_ends_parts;
mod bar_groups;
mod bar_labels;
mod bars;
mod compose;
mod legend;
mod region;
mod table_header;
mod tokens;
#[cfg(test)]
mod tests;

use crate::layout::glyph_stream::{FillRect, InkBox};
use crate::layout::reading_order::DocBlock;
use crate::layout::Span;

/// Brackets a placeholder; a private-use code point never decoded from a page.
const SENTINEL: char = '\u{E000}';
/// Kind of the structured block a chart becomes.
pub const CHART_BLOCK_KIND: &str = "chart";
/// Below the chart, the placeholder moves past lines that continue the text
/// beside it: a baseline pitch up to this many em is the same paragraph.
const PARAGRAPH_PITCH_EM: f64 = 1.6;

/// One chart taken out of a page: its placeholder and its text.
#[derive(Clone, Debug)]
pub(crate) struct ChartBlock {
    pub placeholder: String,
    pub lines: Vec<String>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Does `text` hold a chart's placeholder (see [`split_charts`])?
pub(crate) fn holds_placeholder(text: &str) -> bool {
    text.contains(SENTINEL)
}

fn placeholder(i: usize) -> String {
    let mut tag = String::new();
    let mut n = i;
    loop {
        tag.insert(0, (b'a' + (n % 26) as u8) as char);
        n /= 26;
        if n == 0 {
            break;
        }
    }
    format!("{SENTINEL}chart{tag}{SENTINEL}")
}

/// Take every recognised chart's text out of `lines` (top-down visual lines),
/// leaving one placeholder line per chart where the chart reads. Returns the
/// remaining lines and the charts; with no chart the lines are untouched.
pub(crate) fn split_charts(lines: Vec<Vec<Span>>, ink: &[InkBox], fills: &[FillRect]) -> (Vec<Vec<Span>>, Vec<ChartBlock>) {
    let toks = tokens::tokenize(&lines);
    let mut tables = bars::find_bar_tables(&lines, &toks, fills);
    let axes = axis::find_axes(&toks, ink);
    if axes.is_empty() && tables.is_empty() {
        return (lines, Vec::new());
    }
    let mut charts = region::charts_from_axes(&axes, ink);
    region::claim_text(&mut charts, &toks);
    // A bar chart drawn on a value axis keeps the chart's own text.
    tables.retain(|t| !charts.iter().any(|c| t.x0 < c.rect.x1 && c.rect.x0 < t.x1 && t.y0 < c.rect.y1 && c.rect.y0 < t.y1));
    // What a chart claimed lies inside its region, so the charts left claim
    // nothing a table uses.
    let mut claimed: Vec<Vec<bool>> = lines.iter().map(|l| vec![false; l.len()]).collect();
    for &(line, lo, hi) in tables.iter().flat_map(|t| &t.spans) {
        claimed[line][lo..hi].iter_mut().for_each(|b| *b = true);
    }
    let mut blocks = Vec::new();
    let mut bottoms = Vec::new();
    for (i, c) in charts.iter().enumerate() {
        for &t in c.title.iter().chain(&c.body) {
            let tok = &toks[t];
            claimed[tok.line][tok.span_lo..tok.span_hi].iter_mut().for_each(|b| *b = true);
        }
        let all = || c.title.iter().chain(&c.body).map(|&t| &toks[t]);
        let bottom = all().map(|t| t.y).fold(f64::INFINITY, f64::min);
        bottoms.push((bottom, c.tick_size));
        blocks.push(ChartBlock {
            placeholder: placeholder(i),
            lines: compose::chart_text(c, &toks),
            x0: c.rect.x0,
            y0: c.rect.y0,
            x1: c.rect.x1,
            y1: c.rect.y1,
        });
    }
    let mut kept: Vec<Vec<Span>> = lines
        .into_iter()
        .zip(claimed)
        .map(|(l, c)| l.into_iter().zip(c).filter(|(_, c)| !c).map(|(s, _)| s).collect::<Vec<Span>>())
        .filter(|l| l.iter().any(|s| !s.text.trim().is_empty()))
        .collect();
    for (b, (bottom, size)) in blocks.iter().zip(bottoms) {
        insert_placeholder(&mut kept, b, &blocks, bottom, size);
    }
    for (k, t) in tables.into_iter().enumerate() {
        let b = ChartBlock { placeholder: placeholder(blocks.len() + k), lines: t.lines, x0: t.x0, y0: t.y0, x1: t.x1, y1: t.y1 };
        insert_above(&mut kept, &b, t.size);
        blocks.push(b);
    }
    (kept, blocks)
}

/// Insert `b`'s placeholder line below the chart's lowest label, past any
/// paragraph that runs beside the chart, between two existing lines.
fn insert_placeholder(lines: &mut Vec<Vec<Span>>, b: &ChartBlock, all: &[ChartBlock], bottom: f64, size: f64) {
    let mut at = lines.iter().position(|l| l[0].y < bottom).unwrap_or(lines.len());
    while at > 0 && at < lines.len() {
        let (prev, next) = (&lines[at - 1][0], &lines[at][0]);
        let beside = lines[at - 1].iter().all(|s| s.x + s.advance <= b.x0 || s.x >= b.x1);
        if !beside || prev.y - next.y > PARAGRAPH_PITCH_EM * prev.size.max(next.size) {
            break;
        }
        at += 1;
    }
    // Charts that land on one spot keep their reading order among themselves.
    let chart_of = |l: &Vec<Span>| all.iter().find(|c| l[0].text == c.placeholder);
    while at < lines.len() && chart_of(&lines[at]).is_some_and(|c| reads_before(c, b)) {
        at += 1;
    }
    while at > 0 && chart_of(&lines[at - 1]).is_some_and(|c| reads_before(b, c)) {
        at -= 1;
    }
    let y = match (at.checked_sub(1).map(|i| lines[i][0].y), lines.get(at).map(|l| l[0].y)) {
        (Some(p), Some(n)) => 0.5 * (p + n),
        (Some(p), None) => p.min(bottom) - size,
        (None, Some(n)) => n.max(bottom) + size,
        (None, None) => bottom,
    };
    lines.insert(at, vec![placeholder_span(b, y, size)]);
}

/// Insert `b`'s placeholder line where the chart starts: before the first
/// line under its top.
fn insert_above(lines: &mut Vec<Vec<Span>>, b: &ChartBlock, size: f64) {
    let at = lines.iter().position(|l| l[0].y < b.y1).unwrap_or(lines.len());
    let y = match (at.checked_sub(1).map(|i| lines[i][0].y), lines.get(at).map(|l| l[0].y)) {
        (Some(p), Some(n)) => 0.5 * (p + n),
        (Some(p), None) => p.min(b.y1) - size,
        (None, Some(n)) => n.max(b.y1) + size,
        (None, None) => b.y1,
    };
    lines.insert(at, vec![placeholder_span(b, y, size)]);
}

fn placeholder_span(b: &ChartBlock, y: f64, size: f64) -> Span {
    Span {
        text: b.placeholder.clone(),
        x: b.x0,
        y,
        size,
        advance: size,
        word_advance: size,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Reading order of two charts: side by side (their heights overlap) left to
/// right, otherwise top down.
fn reads_before(a: &ChartBlock, b: &ChartBlock) -> bool {
    if a.y0 < b.y1 && b.y0 < a.y1 {
        a.x0 < b.x0
    } else {
        a.y1 > b.y1
    }
}

/// Replace each chart's placeholder in rendered page text with the chart's
/// text, set off by blank lines so paragraph reflow keeps it apart. A chart
/// whose placeholder did not survive rendering is appended at the end.
pub(crate) fn splice_text(text: &str, charts: &[ChartBlock]) -> String {
    let mut out = text.to_string();
    for c in charts {
        let block = format!("\n\n{}\n\n", c.lines.join("\n"));
        match out.find(&c.placeholder) {
            Some(at) => {
                let start = out[..at].rfind('\n').map_or(0, |i| i + 1);
                let end = out[at..].find('\n').map_or(out.len(), |i| at + i);
                let line = &out[start..end];
                let (before, after) = line.split_once(&c.placeholder).unwrap_or((line, ""));
                // Emphasis or heading marks wrapped around the placeholder alone.
                let blank = |s: &str| s.replace(['*', '#'], "").trim().is_empty();
                let mut rep = String::new();
                if !blank(before) {
                    rep.push_str(before.trim_end());
                }
                rep.push_str(&block);
                if !blank(after) {
                    rep.push_str(after.trim_start());
                }
                out.replace_range(start..end, &rep);
            }
            None => out.push_str(&block),
        }
    }
    let mut collapsed = String::with_capacity(out.len());
    for line in out.split('\n') {
        if line.trim().is_empty() && collapsed.ends_with("\n\n") {
            continue;
        }
        collapsed.push_str(if line.trim().is_empty() { "" } else { line });
        collapsed.push('\n');
    }
    collapsed.trim_matches('\n').to_string()
}

/// Turn each chart's placeholder block into one `chart` block carrying the
/// chart's region and text.
pub(crate) fn splice_blocks(blocks: &mut Vec<DocBlock>, charts: &[ChartBlock]) {
    for c in charts {
        let chart = DocBlock {
            page: 0,
            kind: CHART_BLOCK_KIND.to_string(),
            x0: c.x0,
            y0: c.y0,
            x1: c.x1,
            y1: c.y1,
            text: c.lines.join("\n"),
            is_bold: false,
            is_italic: false,
            is_underline: false,
        };
        match blocks.iter().position(|b| b.text.contains(&c.placeholder)) {
            Some(i) => blocks[i] = chart,
            None => blocks.push(chart),
        }
    }
}
