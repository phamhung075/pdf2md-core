//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

use super::*;

/// True when `c` is the kind of punctuation that separates a running footer's
/// fields ("… - page 2", "| page 2", "· page 2"). Used to tell a page-varying
/// footer apart from body prose that merely contains the word "page".
pub(super) fn is_furniture_separator(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{2013}' | '\u{2014}' | '\u{00b7}' | '|' | '\u{2022}' | '\u{00a9}' | '\u{00ae}' | ',' | ';' | ':'
    )
}

/// Mask a bare/short page-number token (`2`, `2/7`) that directly follows a
/// `page`/`p.` marker in a running header/footer. Anything longer than three
/// digits, or carrying any other character (amounts, dates, postal codes,
/// IBAN/SIRET runs), is rejected so two different values never compare equal.
pub(super) fn mask_page_token(tok: &str) -> Option<String> {
    let trimmed = tok.trim_matches(|c: char| ".,;:*_()[]{}".contains(c));
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    if !parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    Some(parts.iter().map(|_| "#").collect::<Vec<_>>().join("/"))
}

/// Whether a short line carries a real data value that must never be treated
/// as running furniture: a decimal amount (`\d+[.,]\d{2}`) or a long digit run
/// (>= 4 contiguous digits). Identical fee/total rows often repeat in the
/// footer band of every page; suppressing them as a "running footer" deletes
/// real numbers. Short 3-digit identifier groups ("RCS 123 456 789") are not
/// protected, so a page-varying legal footer is still suppressed.
pub(super) fn carries_data_value(t: &str) -> bool {
    scan_data_value(t, false)
}

/// True when the only data values on the line are calendar-year labels
/// (`TEF, édition 2020 – Insee Références`): the line is data under
/// [`carries_data_value`] only because of a year. Callers that can check the
/// line's position may still treat it as a running title.
pub(super) fn carries_only_year_labels(t: &str) -> bool {
    scan_data_value(t, false) && !scan_data_value(t, true)
}

/// [`carries_data_value`], optionally not counting a lone calendar year (four
/// digits in `YEAR_LABEL_MIN..=YEAR_LABEL_MAX`, no decimals, on an unpriced
/// line) as a long digit run.
fn scan_data_value(t: &str, allow_year_labels: bool) -> bool {
    let chars: Vec<char> = t.chars().collect();
    let has_currency = chars.iter().any(|c| CURRENCY_SIGNS.contains(c));
    let mut i = 0usize;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        let run = i - start;
        let decimal_follows = i + 1 < chars.len()
            && (chars[i] == '.' || chars[i] == ',')
            && chars[i + 1].is_ascii_digit();
        let year_label = allow_year_labels
            && run == YEAR_DIGITS
            && !has_currency
            && !decimal_follows
            && chars[start..i]
                .iter()
                .collect::<String>()
                .parse::<u32>()
                .is_ok_and(|y| (YEAR_LABEL_MIN..=YEAR_LABEL_MAX).contains(&y));
        if run >= YEAR_DIGITS && !year_label {
            return true;
        }
        if i < chars.len() && (chars[i] == '.' || chars[i] == ',') {
            let mut j = i + 1;
            let mut decimals = 0usize;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
                decimals += 1;
            }
            if decimals == 2 {
                return true;
            }
        }
    }
    false
}

/// Digits in a calendar year (also the long-digit-run threshold of
/// [`carries_data_value`]), and the years a running title may carry as a
/// label.
const YEAR_DIGITS: usize = 4;
const YEAR_LABEL_MIN: u32 = 1900;
const YEAR_LABEL_MAX: u32 = 2099;
/// Currency signs that make a line a priced (data) line.
const CURRENCY_SIGNS: &[char] = &['€', '$', '£', '¥'];

/// Longest bare folio (page number) fused onto a running line's start or end.
pub(super) const MAX_FOLIO_DIGITS: usize = 3;
/// Lettered tokens a running line must keep once its folio is stripped, so a
/// numbered caption (`Figure 3`, `Table 2 Results`) never collapses to a
/// shared one-word key.
const MIN_RUNNING_WORDS: usize = 3;

/// [`furniture_line_key`] with a bare folio fused onto the line's start or end
/// removed (`12 TEF, édition 2020 – Insee Références`, `… – Territoire 13`):
/// the folio changes on every page, the running title does not. Only applied
/// when at least [`MIN_RUNNING_WORDS`] lettered tokens remain.
pub(super) fn running_line_key(t: &str) -> String {
    split_running_line(t).0
}

/// [`running_line_key`] and the folio values it stripped.
pub(super) fn split_running_line(t: &str) -> (String, Vec<u32>) {
    let key = furniture_line_key(t);
    let mut toks: Vec<&str> = key.split(' ').filter(|w| !w.is_empty()).collect();
    let is_folio = |w: &str| w.len() <= MAX_FOLIO_DIGITS && w.chars().all(|c| c.is_ascii_digit());
    let words = toks.iter().filter(|w| w.chars().any(|c| c.is_alphabetic())).count();
    if words < MIN_RUNNING_WORDS {
        return (key, Vec::new());
    }
    let mut folios = Vec::new();
    if toks.first().is_some_and(|w| is_folio(w)) {
        folios.extend(toks.remove(0).parse::<u32>().ok());
    }
    if toks.last().is_some_and(|w| is_folio(w)) {
        folios.extend(toks.pop().and_then(|w| w.parse::<u32>().ok()));
    }
    (toks.join(" "), folios)
}

/// Normalize a short line for running-furniture comparison: lowercase, drop
/// punctuation, and collapse whitespace. A page number that directly follows a
/// `page`/`p.` marker *set off by a separator* ("… - page 2") is masked to `#`,
/// so a page-varying legal footer compares equal across pages; a bare number in
/// body prose ("corps page 2") is kept verbatim, as are amounts, dates and
/// postal/account runs, so unique per-page content is never treated as furniture.
pub(super) fn furniture_line_key(t: &str) -> String {
    let toks: Vec<&str> = t.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(toks.len());
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        let stripped: String = tok
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        let marker = stripped == "page" || stripped == "p";
        let leading_sep = tok
            .chars()
            .take_while(|c| !c.is_alphanumeric())
            .any(is_furniture_separator);
        let prev_sep = i > 0 && toks[i - 1].chars().any(is_furniture_separator);
        if marker && (prev_sep || leading_sep || tok.ends_with('.')) {
            if let Some(masked) = toks.get(i + 1).and_then(|n| mask_page_token(n)) {
                if !stripped.is_empty() {
                    out.push(stripped);
                }
                out.push(masked);
                i += 2;
                continue;
            }
        }
        if !stripped.is_empty() {
            out.push(stripped);
        }
        i += 1;
    }
    out.join(" ")
}

/// Parse a *pure* page-counter line — `Page N`, `Page N/M`, `Page N of M`,
/// `N/M`, `N / M`, `N sur M` — alone on its line. A bare `N` counts only with the `Page`
/// marker. Returns `(N, M)`.
pub(super) fn parse_page_counter(t: &str) -> Option<(u32, Option<u32>)> {
    // A counter emitted as a heading (`## Page 14 of 29`) is still a counter.
    let lower = t.trim().trim_start_matches('#').trim().to_lowercase();
    let (body, marked) = match lower.strip_prefix("page") {
        Some(rest) => (rest, true),
        None => (lower.as_str(), false),
    };
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return None;
    }
    if let Some((a, b)) = compact.split_once('/') {
        if a.is_empty() || b.is_empty() || b.contains('/') {
            return None;
        }
        return Some((a.parse().ok()?, Some(b.parse().ok()?)));
    }
    if let Some((a, b)) = compact.split_once("sur") {
        if a.is_empty() || b.is_empty() {
            return None;
        }
        return Some((a.parse().ok()?, Some(b.parse().ok()?)));
    }
    // English `Page N of M`: only with the page marker, so a bare `3 of 4`
    // (a step or a ratio) is not taken for a counter.
    if let Some((a, b)) = compact.split_once("of").filter(|_| marked) {
        return Some((a.parse().ok()?, Some(b.parse().ok()?)));
    }
    if marked {
        return compact.parse::<u32>().ok().map(|n| (n, None));
    }
    None
}

/// Drop pure page-counter lines that are *corroborated* as counters: they sit
/// in a page's top/bottom band, their `N` differs across pages, and their `M`
/// is consistent (all equal, or equal to the page count). A standalone ratio
/// cell (`3/4` repeated unchanged on every page) and a `1/2` mid-page are
/// therefore kept.
pub(super) fn suppress_page_counters(page_md: &mut [(u32, String)]) {
    use std::collections::HashSet;
    const BAND: usize = 3;
    if page_md.len() < 2 {
        return;
    }
    let mut ns: HashSet<u32> = HashSet::new();
    let mut ms: Vec<u32> = Vec::new();
    let mut pages_with: HashSet<u32> = HashSet::new();
    for (page, chunk) in page_md.iter() {
        let lines: Vec<&str> = chunk.lines().filter(|l| !l.trim().is_empty()).collect();
        let n = lines.len();
        for (i, l) in lines.iter().enumerate() {
            if i >= BAND && i + BAND < n {
                continue;
            }
            if let Some((cn, cm)) = parse_page_counter(l) {
                ns.insert(cn);
                if let Some(m) = cm {
                    ms.push(m);
                }
                pages_with.insert(*page);
            }
        }
    }
    if pages_with.len() < 2 || ns.len() < 2 {
        return;
    }
    let m_ok = ms.is_empty() || ms.iter().all(|m| *m == ms[0]);
    if !m_ok {
        return;
    }
    for (_page, chunk) in page_md.iter_mut() {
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
                (here < BAND || here + BAND >= n) && parse_page_counter(l).is_some()
            })
            .collect();
        // A page with no counter is left byte-identical: rebuilding it would
        // trim its trailing page boundary and weld it onto the next page.
        if drop.contains(&true) {
            *chunk = join_kept_lines(&lines, &drop);
        }
    }
}

/// Document-level running-furniture pass.
///
/// A short line repeated at the top band of many pages is a running header; one
/// repeated at the bottom band is a running footer. Tag them in the block list,
/// and suppress their repeated occurrences in the emitted markdown (keep the
/// first / page-1 line). Pure page counters are corroborated at the document
/// level (they vary across pages and share a page count) before any are
/// dropped, and cross-page furniture expressed as multi-line blocks is
/// collapsed as whole blocks before reflow.
pub(super) fn apply_furniture(
    options: &ConversionOptions,
    page_md: &mut [(u32, String)],
    block_items: &mut Vec<layout::DocBlock>,
) {
    if !options.detect_layout {
        return;
    }
    if !block_items.is_empty() {
        let numbers = tag_running_furniture(block_items.as_mut_slice());
        // Keep a running header/footer only on its first page; strip the
        // repeated occurrences from every later page of the markdown that
        // carries it as furniture. Matching is on the normalized key (which
        // masks only a page-number tail set off by a separator), so a
        // page-varying footer is suppressed while body prose and data values
        // are kept. A page whose blocks hold no furniture with that key keeps
        // the same text: there it is content (a figure's unit line in the
        // middle of the page, tagged furniture where it opens other pages).
        let mut furniture: Vec<(String, u32, Vec<u32>)> = Vec::new();
        for b in block_items
            .iter()
            .filter(|b| b.kind == "header" || b.kind == "footer")
        {
            let t = b.text.trim();
            // Bare numbers (folios, chapter tabs) are matched by value, below.
            if t.len() <= 1 || bare_folio_value(t).is_some() {
                continue;
            }
            let key = running_line_key(t);
            let page = b.page as u32;
            match furniture.iter_mut().find(|(fk, _, _)| *fk == key) {
                Some((_, first, pages)) => {
                    *first = (*first).min(page);
                    pages.push(page);
                }
                None => furniture.push((key, page, vec![page])),
            }
        }
        // The first running copy is kept so a running title is not lost; when
        // the page just before it already carries the same text as content (a
        // chapter title on its opener page), no running copy is needed. The
        // content copy must match whole: a contents entry carries a page number.
        let mut content_at: std::collections::HashSet<(String, u32)> = std::collections::HashSet::new();
        if !furniture.is_empty() {
            for b in block_items.iter().filter(|b| b.kind != "header" && b.kind != "footer") {
                content_at.insert((furniture_line_key(b.text.trim()), b.page as u32));
            }
        }
        for (key, first, _) in furniture.iter_mut() {
            if *first > 1 && content_at.contains(&(key.clone(), *first - 1)) {
                *first = 0;
            }
        }
        let mut drops: Vec<Vec<bool>> = page_md
            .iter()
            .map(|(page, chunk)| {
                chunk
                    .lines()
                    .map(|ln| {
                        !ln.trim().is_empty()
                            && !ln.trim().starts_with('|')
                            && furniture.iter().any(|(key, first_page, pages)| {
                                *page > *first_page && pages.contains(page) && running_line_key(ln.trim()) == *key
                            })
                    })
                    .collect()
            })
            .collect();
        drop_number_furniture(&numbers, page_md, &mut drops);
        drop_adjacent_folios(page_md, &mut drops);
        for ((_, chunk), drop) in page_md.iter_mut().zip(&drops) {
            let lines: Vec<&str> = chunk.lines().collect();
            *chunk = join_kept_lines(&lines, drop);
        }
    } else {
        strip_running_lines(page_md);
    }
    suppress_page_counters(page_md);
    collapse_repeated_furniture_blocks(page_md);
}

/// A one-line block that is a heading: Markdown `#` heading or a line wholly
/// set in emphasis (`**Pour en savoir plus**`).
pub(super) fn is_heading_block(block: &str) -> bool {
    let t = block.trim();
    if t.is_empty() || t.lines().count() != 1 {
        return false;
    }
    if t.starts_with('#') {
        return true;
    }
    let emphasised = |m: &str| t.len() > 2 * m.len() && t.starts_with(m) && t.ends_with(m);
    emphasised("**") || emphasised("__")
}

/// Rebuild a page chunk from its `lines` without the `drop`ped ones. Kept
/// lines are joined by line breaks as before; when the page's first or last
/// non-empty line was dropped, a blank-line boundary is kept on that side,
/// because pages are concatenated with no separator and the page's new edge
/// line would otherwise be welded onto its neighbour page's edge line.
pub(super) fn join_kept_lines(lines: &[&str], drop: &[bool]) -> String {
    let mut out = String::new();
    for (l, dropped) in lines.iter().zip(drop) {
        if !dropped {
            out.push_str(l);
            out.push('\n');
        }
    }
    let mut non_empty = lines.iter().zip(drop).filter(|(l, _)| !l.trim().is_empty());
    let first_dropped = non_empty.next().is_some_and(|(_, d)| *d);
    let last_dropped = lines
        .iter()
        .zip(drop)
        .rev()
        .find(|(l, _)| !l.trim().is_empty())
        .is_some_and(|(_, d)| *d);
    if first_dropped && !out.starts_with(PAGE_BOUNDARY) {
        out.insert_str(0, PAGE_BOUNDARY);
    }
    if last_dropped {
        // Restore the blank-line page boundary the dropped line provided
        // (a lone trailing break does not survive reflow).
        while !out.ends_with(PAGE_BOUNDARY) {
            out.push('\n');
        }
    } else if out.ends_with('\n') {
        out.pop();
    }
    out
}

/// The separator page assembly appends after every page chunk.
const PAGE_BOUNDARY: &str = "\n\n";
