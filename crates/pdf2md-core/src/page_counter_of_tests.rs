// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! English `Page N of M` counters (also when emitted as a heading) are page
//! counters like `Page N/M` and `N sur M`; a bare `N of M` or prose stays.

use crate::furniture::{parse_page_counter, suppress_page_counters};

const TOTAL: u32 = 29;

#[test]
fn page_n_of_m_is_a_counter() {
    assert_eq!(parse_page_counter("Page 13 of 29"), Some((13, Some(TOTAL))));
    assert_eq!(parse_page_counter("## Page 14 of 29"), Some((14, Some(TOTAL))));
    assert_eq!(parse_page_counter("3 of 4"), None, "no page marker");
    assert_eq!(parse_page_counter("Page 2 of the report"), None);
}

#[test]
fn page_n_of_m_counters_are_suppressed_across_pages() {
    let mut pages: Vec<(u32, String)> = (1..=4)
        .map(|i| (i, format!("Body text {i}.\n\nMore body {i}.\n\nEven more {i}.\n\nLast body {i}.\n\nPage {i} of {TOTAL}")))
        .collect();
    suppress_page_counters(&mut pages);
    let all: String = pages.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>().join("\n");
    assert!(!all.contains(" of 29"), "{all}");
    assert!(all.contains("Last body 4."), "{all}");
}

/// Pages are concatenated with no separator, so a page whose last line was a
/// dropped counter must still end in a blank-line boundary (a lone break does
/// not survive reflow): otherwise its last body
/// line is welded onto the next page's first line ("Accounts .Statistical
/// conventions").
#[test]
fn dropping_a_pages_last_line_keeps_its_line_break() {
    let mut pages: Vec<(u32, String)> = (1..=4).map(|i| (i, format!("Body text {i}.\nPage {i} of {TOTAL}"))).collect();
    suppress_page_counters(&mut pages);
    for (page, chunk) in &pages {
        assert!(chunk.ends_with("\n\n"), "page {page}: {chunk:?}");
        assert!(chunk.contains(&format!("Body text {page}.")), "page {page}: {chunk:?}");
    }
}

/// The same holds at a page's top: a page whose first line was a dropped
/// running header must start on a blank-line boundary, or the previous page's
/// last line (whose own trailing break earlier passes may have trimmed) is
/// welded onto this page's first kept line.
#[test]
fn dropping_a_pages_first_line_keeps_its_leading_boundary() {
    let mut pages: Vec<(u32, String)> = (1..=4).map(|i| (i, format!("Page {i} of {TOTAL}\nBody text {i}."))).collect();
    suppress_page_counters(&mut pages);
    for (page, chunk) in &pages {
        assert!(chunk.starts_with("\n\n"), "page {page}: {chunk:?}");
        assert!(chunk.contains(&format!("Body text {page}.")), "page {page}: {chunk:?}");
    }
}

/// Once counters are corroborated the pass rebuilds every page; a page with
/// nothing to drop must come back byte-identical, trailing boundary included
/// (eroding it welded the page onto the next one).
#[test]
fn a_page_without_a_counter_is_left_untouched() {
    const PLAIN: &str = "Body without a counter.\n\n";
    let mut pages: Vec<(u32, String)> = (1..=3).map(|i| (i, format!("Body text {i}.\nPage {i} of {TOTAL}"))).collect();
    pages.push((4, PLAIN.to_string()));
    suppress_page_counters(&mut pages);
    assert_eq!(pages[3].1, PLAIN);
}
