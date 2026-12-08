// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Page edges and bare-number page furniture.
//!
//! A page's outermost text line is its edge. A running footer can share that
//! line with a larger bold folio whose box reaches a little lower, so a line
//! counts as at the edge when it sits on the same line as the outermost block,
//! not only when its own box is the lowest.
//!
//! Bare numbers at a page edge are furniture in two shapes: a folio (its value
//! rises with the page, see [`consistent_folios`]) and a chapter tab (one
//! constant number set large at the outer corner of every page of a chapter).
//! A layout pass often makes either a heading; a page number is never one.

use super::*;
use std::collections::{HashMap, HashSet};

/// Distance (pt) from the page's outermost text within which a line counts as
/// sitting at the page edge.
const PAGE_EDGE_TOLERANCE_PT: f64 = 2.0;
/// The outermost block is one text line when it is at most this many times as
/// tall as the line tested against it (a 12 pt folio beside a 9 pt footer).
const EDGE_LINE_MAX_RATIO: f64 = 2.5;
/// Pages a constant chapter-tab number must recur on.
const MIN_TAB_PAGES: usize = 3;

/// Vertical extent `(lo, hi)` of a block.
fn y_range(b: &layout::DocBlock) -> (f64, f64) {
    (b.y0.min(b.y1), b.y0.max(b.y1))
}

/// Per page: the y-range of its lowest block and of its highest block.
pub(super) struct PageEdges {
    by_page: HashMap<usize, ((f64, f64), (f64, f64))>,
}

impl PageEdges {
    pub(super) fn new(blocks: &[layout::DocBlock]) -> Self {
        let mut by_page: HashMap<usize, ((f64, f64), (f64, f64))> = HashMap::new();
        for b in blocks {
            let r = y_range(b);
            let e = by_page.entry(b.page).or_insert((r, r));
            if r.0 < e.0 .0 {
                e.0 = r;
            }
            if r.1 > e.1 .1 {
                e.1 = r;
            }
        }
        PageEdges { by_page }
    }

    /// True when `b` is the page's lowest or highest line, or shares that line.
    pub(super) fn at_edge(&self, b: &layout::DocBlock) -> bool {
        self.at_bottom(b) || self.at_top(b)
    }

    pub(super) fn at_bottom(&self, b: &layout::DocBlock) -> bool {
        let (lo, hi) = y_range(b);
        self.by_page.get(&b.page).is_some_and(|(low, _)| {
            lo <= low.0 + PAGE_EDGE_TOLERANCE_PT || on_line(lo, hi, *low)
        })
    }

    pub(super) fn at_top(&self, b: &layout::DocBlock) -> bool {
        let (lo, hi) = y_range(b);
        self.by_page.get(&b.page).is_some_and(|(_, high)| {
            hi >= high.1 - PAGE_EDGE_TOLERANCE_PT || on_line(lo, hi, *high)
        })
    }
}

/// A line `(lo, hi)` sits on the one-line block `line` when its middle falls
/// inside it.
fn on_line(lo: f64, hi: f64, line: (f64, f64)) -> bool {
    let mid = (lo + hi) / 2.0;
    let one_line = line.1 - line.0 <= EDGE_LINE_MAX_RATIO * (hi - lo).max(f64::EPSILON);
    one_line && mid >= line.0 && mid <= line.1
}

/// True when `b` carries a folio: fused onto its text, or a bare-number block
/// of its page on the same line.
pub(super) fn on_folio_line(b: &layout::DocBlock, blocks: &[layout::DocBlock]) -> bool {
    let (lo, hi) = y_range(b);
    !split_running_line(&b.text).1.is_empty()
        || blocks.iter().any(|c| {
            let (clo, chi) = y_range(c);
            c.page == b.page && bare_folio_value(&c.text).is_some() && (on_line(lo, hi, (clo, chi)) || on_line(clo, chi, (lo, hi)))
        })
}

/// Bare-number furniture found in the blocks.
#[derive(Default)]
pub(super) struct NumberFurniture {
    /// `(page, value, at_top)` of each page's folio.
    folios: Vec<(usize, u32, bool)>,
    /// `(page, value, at_top)` of each chapter tab.
    tabs: Vec<(usize, u32, bool)>,
}

/// Tag edge folios and chapter tabs as `header`/`footer` and return them.
/// A folio is a bare number at the page edge that keeps the document's folio
/// offset. A tab is a bare number set as a heading or title at the page edge,
/// with the same value on at least [`MIN_TAB_PAGES`] pages.
pub(super) fn tag_number_furniture(blocks: &mut [layout::DocBlock], edges: &PageEdges) -> NumberFurniture {
    let edge_numbers: Vec<(usize, usize, u32, bool)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.kind.as_str(), "body" | "heading" | "title"))
        .filter_map(|(i, b)| {
            let v = bare_folio_value(&b.text)?;
            if edges.at_bottom(b) {
                Some((i, b.page, v, false))
            } else if edges.at_top(b) {
                Some((i, b.page, v, true))
            } else {
                None
            }
        })
        .collect();
    let folios = consistent_folios(&edge_numbers.iter().map(|&(_, p, v, _)| (p, v)).collect::<Vec<_>>());
    // A tab belongs to a page's running frame: only pages that also carry a
    // folio or a running line can hold one.
    let framed: HashSet<usize> = folios
        .iter()
        .map(|&(p, _)| p)
        .chain(
            blocks
                .iter()
                .filter(|b| (b.kind == "header" || b.kind == "footer") && bare_folio_value(&b.text).is_none())
                .map(|b| b.page),
        )
        .collect();
    let mut tab_pages: HashMap<(u32, bool), HashSet<usize>> = HashMap::new();
    for &(i, p, v, top) in &edge_numbers {
        if !folios.contains(&(p, v)) && blocks[i].kind != "body" && framed.contains(&p) {
            tab_pages.entry((v, top)).or_default().insert(p);
        }
    }
    let mut found = NumberFurniture::default();
    for (i, p, v, top) in edge_numbers {
        let is_folio = folios.contains(&(p, v));
        let is_tab = !is_folio
            && tab_pages.get(&(v, top)).is_some_and(|s| s.contains(&p) && s.len() >= MIN_TAB_PAGES);
        if !is_folio && !is_tab {
            continue;
        }
        blocks[i].kind = if top { "header" } else { "footer" }.to_string();
        let list = if is_folio { &mut found.folios } else { &mut found.tabs };
        list.push((p, v, top));
    }
    found
}

/// Mark the markdown lines of number furniture for dropping: every chapter
/// tab, and every folio but the first page's (a running line keeps its first
/// occurrence too). On each page the bare line of that value nearest the
/// furniture's edge is the one dropped, and only where furniture can sit in
/// the markdown: the page's first or last kept line, or beside a line already
/// dropped as furniture. The same number elsewhere in the body stays.
pub(super) fn drop_number_furniture(found: &NumberFurniture, page_md: &[(u32, String)], drops: &mut [Vec<bool>]) {
    let first_folio_page = found.folios.iter().map(|f| f.0).min();
    let wanted = found
        .tabs
        .iter()
        .chain(found.folios.iter().filter(|f| Some(f.0) != first_folio_page));
    for &(page, value, top) in wanted {
        let Some(k) = page_md.iter().position(|(p, _)| *p as usize == page) else { continue };
        let lines: Vec<&str> = page_md[k].1.lines().collect();
        let hit = |&j: &usize| {
            !drops[k][j] && bare_folio_value(lines[j]) == Some(value) && in_furniture_place(&lines, &drops[k], j)
        };
        let j = if top { (0..lines.len()).find(hit) } else { (0..lines.len()).rev().find(hit) };
        if let Some(j) = j {
            drops[k][j] = true;
        }
    }
}

/// True when line `j` is the first or last kept non-empty line of its page, or
/// its nearest non-empty neighbour on either side is a dropped line.
fn in_furniture_place(lines: &[&str], drop: &[bool], j: usize) -> bool {
    let filled = |i: &usize| !lines[*i].trim().is_empty();
    let before = (0..j).rev().find(filled);
    let after = (j + 1..lines.len()).find(filled);
    let outermost = |side: &mut dyn Iterator<Item = usize>| side.filter(filled).all(|i| drop[i]);
    outermost(&mut (0..j)) || outermost(&mut (j + 1..lines.len())) || before.is_some_and(|i| drop[i]) || after.is_some_and(|i| drop[i])
}
