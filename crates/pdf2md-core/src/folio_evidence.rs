// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Page-numbering evidence for running furniture. A printed folio rises with
//! the page: its value minus the page index is one offset shared by several
//! pages. A number that does not keep that offset (a chart value, a table
//! cell, a constant figure printed on every page) is content, not a folio.

use super::*;
use std::collections::{HashMap, HashSet};

/// Distinct pages that must share one folio offset before it counts as the
/// document's page numbering.
const MIN_FOLIO_PAGES: usize = 3;

/// The `(page, value)` candidates whose `value - page` offset is shared by at
/// least [`MIN_FOLIO_PAGES`] distinct pages.
pub(super) fn consistent_folios(cands: &[(usize, u32)]) -> HashSet<(usize, u32)> {
    let offset = |p: usize, v: u32| i64::from(v) - p as i64;
    let mut pages_by_offset: HashMap<i64, HashSet<usize>> = HashMap::new();
    for &(p, v) in cands {
        pages_by_offset.entry(offset(p, v)).or_default().insert(p);
    }
    cands
        .iter()
        .copied()
        .filter(|&(p, v)| pages_by_offset.get(&offset(p, v)).is_some_and(|s| s.len() >= MIN_FOLIO_PAGES))
        .collect()
}

/// The value of a bare folio line (`9`, `## 13`, `*12*`): one to
/// [`MAX_FOLIO_DIGITS`] digits, optionally wrapped in heading/emphasis markup.
pub(super) fn bare_folio_value(line: &str) -> Option<u32> {
    let core = line.trim().trim_start_matches('#').trim().trim_matches(['*', '_']);
    let digits = !core.is_empty() && core.len() <= MAX_FOLIO_DIGITS && core.chars().all(|c| c.is_ascii_digit());
    digits.then(|| core.parse().ok()).flatten()
}

/// Folio values a header/footer-band line may carry: a bare folio, a page
/// counter's `N`, or a folio fused onto a running title.
fn folio_values(t: &str) -> Vec<u32> {
    if let Some(v) = bare_folio_value(t) {
        return vec![v];
    }
    if let Some((n, _)) = parse_page_counter(t) {
        return vec![n];
    }
    split_running_line(t).1
}

/// Pages numbered by a consistent folio on a line that `in_band` accepts (the
/// page's header or footer band). A running title carrying a year label is
/// only trusted on such pages: on an unnumbered page the lowest body line (a
/// `Source: …, 2020 Census.` note) also sits at the page edge.
pub(super) fn numbered_pages(blocks: &[layout::DocBlock], in_band: impl Fn(&layout::DocBlock) -> bool) -> HashSet<usize> {
    let cands: Vec<(usize, u32)> = blocks
        .iter()
        .filter(|b| in_band(b))
        .flat_map(|b| folio_values(&b.text).into_iter().map(move |v| (b.page, v)))
        .collect();
    consistent_folios(&cands).into_iter().map(|(p, _)| p).collect()
}

/// The folio printed beside a running line is part of it: when a running line
/// is dropped, drop a bare folio that is its nearest non-empty neighbour, so
/// the page number does not survive as an orphan line or heading. Only a
/// number that keeps the document's folio offset goes: a chart value or table
/// cell that ends the body just above the footer stays.
pub(super) fn drop_adjacent_folios(page_md: &[(u32, String)], drops: &mut [Vec<bool>]) {
    let mut cands: Vec<(usize, usize, usize, u32)> = Vec::new();
    for (k, ((page, chunk), drop)) in page_md.iter().zip(drops.iter()).enumerate() {
        let lines: Vec<&str> = chunk.lines().collect();
        for i in (0..lines.len()).filter(|&i| drop[i]) {
            let before = (0..i).rev().find(|&j| !lines[j].trim().is_empty());
            let after = (i + 1..lines.len()).find(|&j| !lines[j].trim().is_empty());
            for j in [before, after].into_iter().flatten() {
                if let Some(v) = bare_folio_value(lines[j]) {
                    cands.push((k, j, *page as usize, v));
                }
            }
        }
    }
    let folios = consistent_folios(&cands.iter().map(|&(_, _, p, v)| (p, v)).collect::<Vec<_>>());
    for (k, j, p, v) in cands {
        if folios.contains(&(p, v)) {
            drops[k][j] = true;
        }
    }
}
