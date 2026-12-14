//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;

/// Suppress running headers/footers in the assembled per-page markdown for
/// documents whose pages carry no structured blocks (the string-walker path),
/// where `tag_running_furniture` has nothing to inspect.
///
/// Only a page's first/last few non-empty lines are candidates, and a line is
/// dropped only when its key recurs on at least three pages (keeping its first
/// occurrence). A page whose whole body is short repeats (a ticket printed
/// identically on every page) is skipped entirely so its content survives.
/// Table rows, images, headings and letterless data lines are never candidates.
pub(super) fn strip_running_lines(page_md: &mut [(u32, String)]) {
    use std::collections::{HashMap, HashSet};
    const BAND: usize = 3;
    const MIN_PAGES: u32 = 3;
    if page_md.len() < 2 {
        return;
    }
    let is_candidate = |l: &str| -> bool {
        let t = l.trim();
        !t.is_empty()
            && t.chars().any(|c| c.is_alphabetic())
            && !carries_data_value(t)
            && !t.starts_with('|')
            && !t.starts_with('<')
            && !t.starts_with('#')
            && !t.starts_with("![")
            && t.split_whitespace().count() <= 14
    };
    // A wholly-repeated sparse page (fewer than 2*BAND non-empty lines) is
    // content, not furniture: every line would fall in a band and be dropped.
    let sparse = |chunk: &str| chunk.lines().filter(|l| !l.trim().is_empty()).count() <= 2 * BAND;

    let mut first_seen: HashMap<String, u32> = HashMap::new();
    let mut page_count: HashMap<String, u32> = HashMap::new();
    for (page, chunk) in page_md.iter() {
        if sparse(chunk) {
            continue;
        }
        let lines: Vec<&str> = chunk.lines().filter(|l| !l.trim().is_empty()).collect();
        let n = lines.len();
        let mut seen_here: HashSet<String> = HashSet::new();
        for (i, l) in lines.iter().enumerate() {
            if !is_candidate(l) || (i >= BAND && i + BAND < n) {
                continue;
            }
            let key = running_line_key(l);
            if key.is_empty() {
                continue;
            }
            first_seen.entry(key.clone()).or_insert(*page);
            if seen_here.insert(key.clone()) {
                *page_count.entry(key).or_insert(0) += 1;
            }
        }
    }
    let repeated: HashSet<String> = page_count
        .into_iter()
        .filter(|(_, c)| *c >= MIN_PAGES)
        .map(|(k, _)| k)
        .collect();

    for (page, chunk) in page_md.iter_mut() {
        if sparse(chunk) {
            continue;
        }
        let lines: Vec<&str> = chunk.lines().collect();
        let n = lines.iter().filter(|l| !l.trim().is_empty()).count();
        let mut idx = 0usize;
        let drop: Vec<bool> = lines
            .iter()
            .map(|l| {
                if l.trim().is_empty() {
                    return false;
                }
                let here = idx;
                idx += 1;
                is_candidate(l) && (here < BAND || here + BAND >= n) && {
                    let key = running_line_key(l);
                    repeated.contains(&key) && first_seen.get(&key).copied().unwrap_or(*page) < *page
                }
            })
            .collect();
        *chunk = join_kept_lines(&lines, &drop);
    }
}

/// Page-number aware variant of [`furniture_line_key`] used for cross-page
/// *block* furniture. The line-level key masks only a page token immediately
/// following `page`/`p`; a footer such as `| … | Page : 12/17 |` has a
/// separator (`:`) between the marker and the number, so the number would
/// otherwise survive as data and the two blocks would not compare equal. This
/// variant additionally masks a bare `N` / `N/M` page token adjacent to a page
/// marker (skipping at most one separator token) and any `N/M` fraction on a
/// line that carries a page marker. Everything else defers to
/// [`furniture_line_key`], so amounts, dates and long identifiers still make
/// two blocks distinct.
pub(super) fn furniture_block_line_key(line: &str) -> String {
    let toks: Vec<&str> = line.split_whitespace().collect();
    let strip = |t: &str| -> String {
        t.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let is_marker = |t: &str| {
        let s = strip(t);
        s == "page" || s == "p"
    };
    let has_marker = toks.iter().any(|t| is_marker(t));
    let is_page_run = |t: &str| -> bool {
        let core = t.trim_matches(|c: char| !c.is_alphanumeric());
        if core.is_empty() {
            return false;
        }
        let parts: Vec<&str> = core.split('/').collect();
        parts.len() <= 2
            && parts.iter().all(|p| {
                !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit())
            })
    };
    let is_sep = |t: &str| t.chars().all(|c| !c.is_alphanumeric());
    let masked: Vec<String> = toks
        .iter()
        .enumerate()
        .map(|(i, tok)| {
            if !has_marker || !is_page_run(tok) {
                return (*tok).to_string();
            }
            if tok.contains('/') {
                return "#/#".to_string();
            }
            let prev_marker = i > 0 && is_marker(toks[i - 1]);
            let sep_then_marker = i > 1 && is_sep(toks[i - 1]) && is_marker(toks[i - 2]);
            if prev_marker || sep_then_marker {
                "#".to_string()
            } else {
                (*tok).to_string()
            }
        })
        .collect();
    furniture_line_key(&masked.join(" "))
}

/// Collapse cross-page running furniture expressed as *multi-line blocks* — the
/// case the line-based passes cannot see because a letterhead or footer is a
/// running title plus a status table (`| Enedis-NOI-CF_110E | Page : 1/17 |`,
/// `| 4.0 | 08/08/2024 |`, then the document title).
///
/// Operates on the assembled per-page markdown before reflow. It is
/// deliberately conservative:
///  * only a page's first/last `BLOCK_BAND` blocks are candidates, so repeated
///    body prose in the middle of a page is never touched;
///  * a page with too few blocks to have a real body (`<= 2 * BLOCK_BAND`) is
///    skipped entirely, so a wholly-repeated sparse page keeps its content —
///    unless one of its blocks is itself too large to be furniture (a page
///    holding only a caption, one long table and its notes has a body), and
///    then only the blocks above that large block and above any table
///    caption are candidates;
///  * a candidate block must recur on at least `BLOCK_MIN_PAGES` distinct pages
///    under a key that normalizes whitespace/punctuation and masks only
///    page-number tokens, so a per-page amount, date, identifier or body value
///    keeps two blocks distinct;
///  * the block is bounded in size and must carry running-title text, so large
///    data tables and image lines are never candidates;
///  * a block that also recurs `BLOCK_MIN_PAGES` times away from the page
///    edges (a figure attribution repeated under every chart) is content;
///  * only the first occurrence survives, and a page is never emptied.
pub(super) fn collapse_repeated_furniture_blocks(page_md: &mut [(u32, String)]) {
    use std::collections::{HashMap, HashSet};
    const BLOCK_BAND: usize = 2;
    const BLOCK_MIN_PAGES: u32 = 3;
    const BLOCK_MAX_LINES: usize = 12;
    const BLOCK_MAX_CHARS: usize = 600;

    if page_md.len() < BLOCK_MIN_PAGES as usize {
        return;
    }

    // Split a chunk into blank-line-separated blocks; whitespace-only lines
    // separate, they do not form a block.
    let split_blocks = |chunk: &str| -> Vec<String> {
        let mut blocks: Vec<String> = Vec::new();
        let mut cur: Vec<&str> = Vec::new();
        for line in chunk.lines() {
            if line.trim().is_empty() {
                if !cur.is_empty() {
                    blocks.push(cur.join("\n"));
                    cur.clear();
                }
            } else {
                cur.push(line);
            }
        }
        if !cur.is_empty() {
            blocks.push(cur.join("\n"));
        }
        blocks
    };

    let is_candidate = |b: &str| -> bool {
        if b.lines().count() > BLOCK_MAX_LINES || b.len() > BLOCK_MAX_CHARS {
            return false;
        }
        if b.trim_start().starts_with("![") || b.trim_start().starts_with("<img") {
            return false;
        }
        // Require at least one line with two or more alphabetic words, so a
        // pure numeric table cannot be collapsed as running furniture.
        b.lines().any(|l| {
            l.split_whitespace()
                .filter(|w| w.chars().any(|c| c.is_alphabetic()))
                .count()
                >= 2
        })
    };

    // The page's furniture bands as `(head, tail, full)`: blocks before `head`
    // and from `tail` on are band blocks; on a `full` page the blocks between
    // are body. A page with too few blocks to carry a body is content, not
    // furniture (`None`) — unless one of its blocks is too large to be
    // furniture (a caption, one long table and its notes): the blocks above
    // that block may then still be a running header, nothing below it. A
    // running header sits above the table's caption, so the caption (repeated
    // word for word on a table's continuation pages) and anything under it
    // stay content.
    let bands = |blocks: &[String]| -> Option<(usize, usize, bool)> {
        let n = blocks.len();
        if n > 2 * BLOCK_BAND {
            return Some((BLOCK_BAND, n - BLOCK_BAND, true));
        }
        let first_large = blocks.iter().position(|b| b.lines().count() > BLOCK_MAX_LINES || b.len() > BLOCK_MAX_CHARS)?;
        let first_caption = blocks.iter().position(|b| b.lines().any(|l| crate::xpage::table_caption_id(l).is_some())).unwrap_or(n);
        Some((first_large.min(first_caption).min(BLOCK_BAND), n, false))
    };

    let key_of = |b: &str| -> String {
        b.lines()
            .map(furniture_block_line_key)
            .collect::<Vec<_>>()
            .join("\n")
    };

    let pages: Vec<Vec<String>> = page_md.iter().map(|(_, c)| split_blocks(c)).collect();

    let mut first_page: HashMap<String, u32> = HashMap::new();
    let mut page_count: HashMap<String, u32> = HashMap::new();
    // Occurrences away from the page edges: a block that also recurs in the
    // body (a figure attribution under every chart) is content, not furniture.
    let mut body_count: HashMap<String, u32> = HashMap::new();
    for (i, blocks) in pages.iter().enumerate() {
        let Some((head, tail, full)) = bands(blocks) else { continue };
        let page = page_md[i].0;
        let mut seen_here: HashSet<String> = HashSet::new();
        for (bi, b) in blocks.iter().enumerate() {
            if !is_candidate(b) {
                continue;
            }
            if bi >= head && bi < tail {
                if full {
                    *body_count.entry(key_of(b)).or_insert(0) += 1;
                }
                continue;
            }
            let key = key_of(b);
            if key.chars().filter(|c| c.is_alphanumeric()).count() < 8 {
                continue;
            }
            first_page.entry(key.clone()).or_insert(page);
            if seen_here.insert(key.clone()) {
                *page_count.entry(key).or_insert(0) += 1;
            }
        }
    }
    let repeated: HashSet<String> = page_count
        .into_iter()
        .filter(|(k, c)| *c >= BLOCK_MIN_PAGES && body_count.get(k).copied().unwrap_or(0) < BLOCK_MIN_PAGES)
        .map(|(k, _)| k)
        .collect();
    if repeated.is_empty() {
        return;
    }

    for (i, (page, chunk)) in page_md.iter_mut().enumerate() {
        let blocks = &pages[i];
        let Some((head, tail, _)) = bands(blocks) else { continue };
        let n = blocks.len();
        let page_no = *page;
        let mut kept: Vec<&str> = Vec::with_capacity(n);
        let (mut dropped_any, mut dropped_first, mut dropped_last) = (false, false, false);
        for (bi, b) in blocks.iter().enumerate() {
            let in_band = bi < head || bi >= tail;
            // A heading over a list of this page's own (a reading list under
            // "Pour en savoir plus", however long, even when a split fragment
            // opens it) that is not itself repeated
            // furniture introduces it: content. A heading over body text keeps
            // no such protection (a running header above the page's body).
            let introduces_content = is_heading_block(b)
                && blocks.get(bi + 1).is_some_and(|next| {
                    next.lines().any(crate::reflow::is_list_start)
                        && next.chars().any(|c| c.is_alphabetic())
                        && !(is_candidate(next) && repeated.contains(&key_of(next)))
                });
            // A table's caption (an exhibit's included), repeated on its
            // continuation pages, names the table under it: content, as on a
            // page without a body.
            let caption = b.lines().any(|l| crate::xpage::table_caption_id(l).is_some());
            let drop = in_band && !introduces_content && !caption && is_candidate(b) && {
                let key = key_of(b);
                repeated.contains(&key)
                    && first_page.get(&key).copied().unwrap_or(page_no) < page_no
            };
            if drop {
                dropped_any = true;
                dropped_first |= bi == 0;
                dropped_last |= bi + 1 == n;
            } else {
                kept.push(b.as_str());
            }
        }
        // Never empty a page: if every block was furniture, keep the page as-is.
        if dropped_any && !kept.is_empty() {
            // `split_blocks` discards blank lines, so rebuilding from `kept`
            // alone loses the trailing separator page assembly always appends
            // (pages are concatenated with no separator). Capture it so a
            // retained last block keeps its page boundary.
            let trail = {
                let t = chunk.trim_end_matches(|c: char| c == '\n' || c == '\r');
                chunk[t.len()..].to_string()
            };
            let mut rebuilt = kept.join("\n\n");
            // Keep a leading boundary when the header was dropped, so this
            // page's first block is not welded onto the previous page.
            if dropped_first {
                rebuilt.insert_str(0, "\n\n");
            }
            if dropped_last {
                // The trailing footer itself was furniture: restore the
                // blank-line boundary it used to provide.
                rebuilt.push_str("\n\n");
            } else {
                // Otherwise preserve exactly the separator the chunk had, so a
                // retained last block (e.g. a lone `# 8`) is not welded onto
                // the next page's first block (e.g. a table row) with zero
                // characters between them.
                rebuilt.push_str(&trail);
            }
            *chunk = rebuilt;
        }
    }
}

/// Tag blocks whose text repeats near the top/bottom of >= 3 pages as running
/// headers/footers, unless it also repeats >= 3 times in the page bodies.
/// Operates purely on the structured block list.
pub(super) fn tag_running_furniture(blocks: &mut [layout::DocBlock]) -> NumberFurniture {
    use std::collections::{HashMap, HashSet};
    // Repeats in a page's top/bottom band before a line counts as furniture;
    // repeats in the body (between the bands) that make it content instead.
    const MIN_REPEATS: usize = 3;
    const HEADER_BAND_FRAC: f64 = 0.9;
    const FOOTER_BAND_FRAC: f64 = 0.1;
    let mut page_span: HashMap<usize, (f64, f64)> = HashMap::new();
    for b in blocks.iter() {
        let e = page_span
            .entry(b.page)
            .or_insert((f64::INFINITY, f64::NEG_INFINITY));
        e.0 = e.0.min(b.y0.min(b.y1));
        e.1 = e.1.max(b.y0.max(b.y1));
    }
    let norm = |t: &str| -> String { running_line_key(t) };
    // A data line is never furniture, except one whose only data is a year
    // label and that sits at the page's outermost edge, where a running title
    // carrying an edition year lives; a dated reference higher in the band
    // (the last entry of a bibliography) is content.
    let edges = PageEdges::new(blocks);
    // Only on a page numbered by a folio in its bands: on an unnumbered page
    // the last body line (a repeated `Source: …, 2020 Census.`) is the edge.
    let numbered = numbered_pages(blocks, |b| {
        page_span.get(&b.page).is_some_and(|(lo, hi)| {
            let span = (hi - lo).abs().max(1.0);
            (b.y0.max(b.y1) - lo) / span > HEADER_BAND_FRAC || (b.y0.min(b.y1) - lo) / span < FOOTER_BAND_FRAC
        })
    });
    // A year-bearing line that carries the folio on numbered pages (on its
    // line) is that document's running title on its other pages too, where
    // the layout pass returned no folio block.
    let year_edge = |b: &layout::DocBlock| carries_only_year_labels(&b.text) && edges.at_edge(b);
    let mut year_pages: HashMap<String, HashSet<usize>> = HashMap::new();
    for b in blocks.iter().filter(|b| year_edge(b) && numbered.contains(&b.page) && on_folio_line(b, blocks)) {
        year_pages.entry(norm(&b.text)).or_default().insert(b.page);
    }
    // A table caption repeated on its continuation pages is content.
    let admissible = |b: &layout::DocBlock| -> bool {
        b.text.chars().any(|c| c.is_alphabetic())
            && crate::xpage::caption_id(&b.text).is_none()
            && (!carries_data_value(&b.text)
                || (year_edge(b)
                    && (numbered.contains(&b.page)
                        || year_pages.get(&norm(&b.text)).is_some_and(|s| s.len() >= MIN_REPEATS))))
    };
    let mut header_counts: HashMap<String, usize> = HashMap::new();
    let mut footer_counts: HashMap<String, usize> = HashMap::new();
    let mut body_counts: HashMap<String, usize> = HashMap::new();
    for b in blocks.iter() {
        if b.kind != "body" && b.kind != "list" && b.kind != "heading" {
            continue;
        }
        if b.text.split_whitespace().count() > 14 {
            continue; // paragraphs aren't furniture
        }
        // A line with no letters is a data value, not furniture; digit
        // normalization would otherwise collapse distinct numbers ("0.19" /
        // "0.29" → "#.##") into one bogus repeated header. A line that *does*
        // carry an amount or a long number is equally data: identical fee/total
        // rows repeat in the footer band of every page and must survive.
        if !admissible(b) {
            continue;
        }
        let n = norm(&b.text);
        if n.is_empty() {
            continue;
        }
        if let Some((lo, hi)) = page_span.get(&b.page) {
            let span = (hi - lo).abs().max(1.0);
            let top_frac = ((b.y0.max(b.y1)) - lo) / span;
            let bottom_frac = ((b.y0.min(b.y1)) - lo) / span;
            if top_frac > HEADER_BAND_FRAC {
                *header_counts.entry(n).or_insert(0) += 1;
            } else if bottom_frac < FOOTER_BAND_FRAC {
                *footer_counts.entry(n).or_insert(0) += 1;
            } else {
                *body_counts.entry(n).or_insert(0) += 1;
            }
        }
    }
    for b in blocks.iter_mut() {
        if b.kind != "body" && b.kind != "list" && b.kind != "heading" {
            continue;
        }
        if b.text.split_whitespace().count() > 14 {
            continue;
        }
        if !admissible(b) {
            continue;
        }
        let n = norm(&b.text);
        if let Some((lo, hi)) = page_span.get(&b.page) {
            let span = (hi - lo).abs().max(1.0);
            let top_frac = ((b.y0.max(b.y1)) - lo) / span;
            let bottom_frac = ((b.y0.min(b.y1)) - lo) / span;
            // A line repeated in the body as well (a figure attribution under
            // every chart) is content, wherever its last occurrence sits.
            if body_counts.get(&n).copied().unwrap_or(0) >= MIN_REPEATS {
                continue;
            }
            // A running line keeps to its band: when it repeats as often
            // outside that band (a directory's "Associate Director", which
            // falls in the top, bottom and middle of its pages), it is content.
            let count = |m: &HashMap<String, usize>| m.get(&n).copied().unwrap_or(0);
            let (head, foot, body) = (count(&header_counts), count(&footer_counts), count(&body_counts));
            if top_frac > HEADER_BAND_FRAC && head >= MIN_REPEATS && head > foot + body {
                b.kind = "header".to_string();
            } else if bottom_frac < FOOTER_BAND_FRAC && foot >= MIN_REPEATS && foot > head + body {
                b.kind = "footer".to_string();
            }
        }
    }
    tag_number_furniture(blocks, &edges)
}
