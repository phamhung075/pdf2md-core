// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Band decisions of `split_side_by_side` on hand-built (synthetic) lines.

use super::*;

const SIZE: f64 = 8.0;
const PAGE_HEIGHT: f64 = 792.0;
/// Advance per character of the synthetic runs.
const CHAR_W: f64 = 4.4;

fn run(text: &str, x: f64, y: f64) -> Span {
    let advance = text.chars().count() as f64 * CHAR_W;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Header of a table's continuation page: the left group's label stacks run
/// x=60..280 on their own baselines, the right group's (x=300..) sit 3 points
/// lower, leaving a narrow gutter at x=280..300 that only the header has.
fn staggered_header(top: f64, lines: usize) -> Vec<Vec<Span>> {
    const LEFT: &str = "Federal Reserve Bank net cost of currency expenses";
    (0..lines)
        .map(|k| {
            let y = top - 8.0 * k as f64;
            let left = run(LEFT, 60.0, y);
            vec![left, run("dividends paid transfers surplus", 300.0, y - 3.0)]
        })
        .collect()
}

/// A body row: stub label and six values 10 points apart, one crossing the
/// header's gutter.
fn grid_row(label: &str, y: f64) -> Vec<Span> {
    let mut row = vec![run(label, 60.0, y)];
    for c in 0..6 {
        row.push(run("1,234,567,890", 110.0 + 67.2 * c as f64, y));
    }
    row
}

#[test]
fn continued_table_header_over_label_only_rows_is_not_split() {
    let top = 640.0;
    let header_lines = 12;
    let mut lines = staggered_header(top, header_lines);
    let mut y = top - 8.0 * header_lines as f64 - 6.0;
    lines.push(grid_row("2024", y));
    // The body is broken by label-only rows (a total line, a section label),
    // as on a statistical table's continuation page.
    let body = ["Total", "1914-2024", "Aggregate for each Bank", "Boston", "New York", "Philadelphia", "Cleveland",
        "Richmond", "Atlanta", "Chicago", "St. Louis", "Dallas", "San", "Francisco", "Total"];
    for label in body {
        y -= 10.0;
        let label_only = matches!(label, "Total" | "Aggregate for each Bank" | "San");
        lines.push(if label_only { vec![run(label, 60.0, y)] } else { grid_row(label, y) });
    }
    let regions = split_side_by_side(&lines, PAGE_HEIGHT, &[]);
    assert!(
        regions.is_none_or(|r| !r.iter().any(|g| matches!(g, PageRegion::Split { .. }))),
        "a table's staggered header was split into side-by-side regions"
    );
}
