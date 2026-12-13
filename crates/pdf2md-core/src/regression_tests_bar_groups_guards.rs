//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Group headings that do not make a grouped chart: a heading with nothing
//! under it, two headings in a row, a heading whose row carries a mark on the
//! plot, a heading set more than one slot away from its group, an empty slot
//! with no heading between two runs of clusters, and a value glued to a
//! number hidden in its bar. All content is synthetic.

use super::regression_tests_bar_groups::*;
use super::regression_tests_charts::*;
use super::regression_tests_common::*;

use Row::{Gap, Head};

/// Whether some table row reads a category of the chart with its values.
fn reads(md: &str, rows: &[Row]) -> bool {
    let want = expected(rows);
    parse_gfm_tables(md).iter().flatten().any(|r| want[1..].contains(r) && !r[1].is_empty())
}

/// The chart stays text: no category row, every label still in the text.
fn refused(rows: &[Row], look: Look, why: &str) {
    let md = convert(&page(rows, look));
    assert!(!reads(&md, rows), "{why}:\n{md}");
    assert!(flat(&md).contains("18 to 29"), "the chart's text stays:\n{md}");
}

#[test]
fn a_heading_with_no_category_under_it_keeps_the_chart_as_text() {
    let mut rows = GROUPS.to_vec();
    rows.push(Head("Other"));
    refused(&rows, Look::default(), "the last heading heads no category");
}

#[test]
fn two_headings_in_a_row_keep_the_chart_as_text() {
    let mut rows = GROUPS.to_vec();
    rows.insert(2, Head("Younger adults"));
    refused(&rows, Look::default(), "a heading followed by a heading");
    // The same two headings at the top of the chart.
    refused(&rows[1..], Look::default(), "a heading followed by a heading at the top");
}

#[test]
fn a_mark_on_a_heading_row_keeps_the_chart_as_text() {
    refused(GROUPS, Look { mark: Some("n/a"), ..Look::default() }, "a word on the heading's row");
    refused(GROUPS, Look { tick: true, ..Look::default() }, "a filled mark on the heading's row");
}

#[test]
fn a_heading_more_than_one_slot_from_its_group_keeps_the_chart_as_text() {
    refused(GROUPS, Look { extra_slots: 1, ..Look::default() }, "a heading two slots over its group");
}

/// Two charts on one baseline, one slot apart with nothing between them:
/// each reads as a table of its own (in either order: both share the legend).
#[test]
fn an_empty_slot_between_clusters_is_no_group_heading() {
    let rows = [GROUPS[2], GROUPS[3], Gap, GROUPS[6], GROUPS[7]];
    let md = convert(&page(&rows, Look::default()));
    let mut tables = parse_gfm_tables(&md);
    tables.sort();
    let mut want = vec![expected(&rows[..2]), expected(&rows[3..])];
    want.sort();
    assert_eq!(tables, want, "two tables:\n{md}");
    // Two charts of one category each: no pitch to place a slot by.
    let rows = [GROUPS[3], Gap, GROUPS[7]];
    let md = convert(&page(&rows, Look::default()));
    assert!(parse_gfm_tables(&md).iter().all(|t| t.len() <= 2), "one table per chart:\n{md}");
}

/// A run `5.2  6.9` past a bar: the bar's value follows a number set inside
/// the bar, so the run is no value and its bar would read as empty.
#[test]
fn a_value_glued_to_a_number_inside_the_bar_keeps_the_chart_as_text() {
    refused(GROUPS, Look { glued: true, ..Look::default() }, "a value glued to a hidden number");
    refused(&GROUPS[2..5], Look { glued: true, ..Look::default() }, "a value glued to a hidden number, no headings");
}
