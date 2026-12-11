//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A historical table whose year stub carries footnote markers (a series
//! break noted on the year it happened), drawn with interior column rules.
//! Four consecutive years carry consecutive two-digit markers (`10`..`13`):
//! stacked at the row pitch they step evenly, like a chart's value axis
//! beside the column rules, yet they are markers raised on their years.
//! All content is synthetic.

use super::regression_tests_charts::{convert, Page};
use super::regression_tests_common::*;

const SIZE: f64 = 7.0;
const MARK_SIZE: f64 = 4.5;
const MARK_RISE: f64 = 2.6;
const PITCH: f64 = 9.5;
const STUB_X: f64 = 54.0;
const COL_RULES: [f64; 6] = [87.0, 130.0, 173.0, 216.0, 259.0, 302.0];
const RIGHT: f64 = 345.0;

/// `(year, marker, values)` rows, top-down.
const ROWS: [(&str, &str, [&str; 6]); 9] = [
    ("1999", "9", ["15,140", "26,920", "37,850", "50,120", "3.93", "2.57"]),
    ("1998", "", ["14,630", "26,290", "37,060", "49,020", "4.01", "2.61"]),
    ("1997", "", ["14,050", "25,500", "36,000", "47,770", "4.02", "2.60"]),
    ("1996", "", ["13,980", "25,130", "35,580", "47,180", "3.98", "2.58"]),
    ("1995", "10", ["16,240", "26,950", "37,690", "50,360", "3.93", "2.57"]),
    ("1994", "11", ["15,380", "25,720", "36,640", "48,270", "4.02", "2.63"]),
    ("1993", "12", ["15,040", "25,380", "36,400", "48,310", "4.06", "2.62"]),
    ("1992", "13", ["15,040", "25,270", "36,210", "48,420", "4.08", "2.53"]),
    ("1991", "", ["15,270", "25,900", "37,190", "49,360", "4.06", "2.52"]),
];

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

pub(super) fn footnoted_years_page() -> Page {
    let mut p = Page::default();
    p.text(false, 10.0, STUB_X, 700.0, "Table A-9. Placeholder Measures of Sample Dispersion: 1991 to 1999");
    let top = 660.0;
    let mut edges = vec![STUB_X - 1.0];
    edges.extend(COL_RULES);
    edges.push(RIGHT);
    let labels = ["10th", "20th", "30th", "40th", "90th/10th", "50th/10th"];
    for (c, l) in labels.iter().enumerate() {
        p.centred(SIZE, 0.5 * (edges[c + 1] + edges[c + 2]), top + 3.0, l);
    }
    p.line(edges[0], top, RIGHT, top);
    let bottom = top - PITCH * ROWS.len() as f64 - 3.0;
    for &x in &COL_RULES {
        p.line(x, top, x, bottom);
    }
    let mut y = top - 9.0;
    for (year, mark, values) in ROWS {
        p.text(false, SIZE, STUB_X, y, year);
        let mut x = STUB_X + width(year, SIZE);
        if !mark.is_empty() {
            p.text(false, MARK_SIZE, x + 0.3, y + MARK_RISE, mark);
            x += 0.3 + width(mark, MARK_SIZE);
        }
        p.text(false, SIZE, x + 1.5, y, ". . . .");
        for (c, v) in values.iter().enumerate() {
            p.right(SIZE, edges[c + 2] - 3.0, y, v);
        }
        y -= PITCH;
    }
    p.line(edges[0], bottom, RIGHT, bottom);
    p
}

/// The markers do not leave their rows as a line of their own (read as a
/// chart axis), so the table is not cut there: every year keeps its values in
/// one table and the row after the markers is not promoted to a header.
#[test]
fn stepped_year_markers_stay_on_their_rows() {
    let md = convert(&footnoted_years_page());
    assert!(!md.lines().any(|l| l.trim() == "10 11 12 13"), "markers left their rows:\n{md}");
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "table cut:\n{md}");
    let body: Vec<String> = tables[0].iter().map(|r| r.join("|")).collect();
    for (_, _, values) in ROWS {
        let tail = values.join("|");
        assert!(body.iter().any(|r| r.ends_with(&tail)), "row {tail} lost:\n{md}");
    }
}
