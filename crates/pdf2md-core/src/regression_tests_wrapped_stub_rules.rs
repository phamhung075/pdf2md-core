//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Rules of the wrapped-stub table model on statistical-yearbook layouts:
//! staggered multi-line heads with raised note marks, raised ordinal marks in
//! row labels, and regions the model leaves to the other passes. All content
//! is synthetic.

use super::regression_tests_common::*;
use super::regression_tests_wrapped_stubs::{body, Sheet, COLS, ROWS, SIZE};

/// Baseline of the first row; the lower head line sits [`HEAD_GAP`] above.
const TOP: f64 = 700.0;
const HEAD_GAP: f64 = 20.0;

fn tables(md: &str) -> Vec<Vec<Vec<String>>> {
    parse_gfm_tables(md).iter().map(|t| t.iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect()).collect()
}

/// Two head lines, the upper one set close over the lower: the raised note
/// mark of a lower head (`Heat¹`) joins the upper line, which then reads like
/// a labelled row with a figure (`Primary` ... `1`, as in a yearbook's
/// staggered heads). It is a head line: the band is not cut under it, which
/// would make the lower line alone the header and leave `Primary` loose.
#[test]
fn a_raised_mark_on_an_upper_head_line_does_not_cut_the_header() {
    let mut s = Sheet::default();
    let lower = TOP + HEAD_GAP;
    for (c, h) in ["Coal", "Oil", "Gas", "Power", "Heat", "Waste", "Total"].iter().enumerate() {
        s.text(SIZE, COLS[c] + 2.8, lower, h);
    }
    s.text(SIZE, COLS[1] + 2.8, lower + 7.0, "Primary");
    s.text(5.0, COLS[4] + 22.0, lower + 4.5, "1");
    body(&mut s, TOP, &ROWS, 0);
    let md = s.convert();
    let cells: Vec<String> = tables(&md).into_iter().flatten().flatten().collect();
    let in_table = |w: &str| cells.iter().any(|c| c.split_whitespace().any(|x| x == w));
    assert!(!in_table("Coal") || in_table("Primary"), "header cut under its upper line:\n{md}");
}
