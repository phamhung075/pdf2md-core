//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A supervision report's figure page: boxed figure panels two side by side
//! (and a 2x2 grid), each a two-line bold title at the top of its box, then a
//! column chart (value axis, gridlines, bars, year labels), then a note. The
//! two titles of a row sit on shared baselines. Each panel must be read as a
//! unit (its whole title as one bold line, then its chart, then its note),
//! left panel before right panel, a grid row by row; a title must never be
//! paired with its neighbour's or carry another title's wrap. All content is
//! synthetic.

use super::regression_tests_charts::{convert, Page};

const TITLE_SIZE: f64 = 9.0;
const TICK: f64 = 7.0;
const NOTE: f64 = 7.5;
const PANEL_W: f64 = 220.0;
const PANEL_H: f64 = 300.0;
const LEFT: f64 = 90.0;
const GUTTER: f64 = 18.0;
const TITLE_PITCH: f64 = 10.0;
const TICKS: usize = 5;
const YEARS: [&str; 5] = ["2020", "2021", "2022", "2023", "2024"];

/// A boxed panel: two-line bold title, column chart, one note line.
fn panel(p: &mut Page, x0: f64, top: f64, title: [&str; 2], note: &str, values: &[f64]) {
    p.frame(x0, top - PANEL_H, PANEL_W, PANEL_H);
    p.text(true, TITLE_SIZE, x0 + 6.0, top - 14.0, title[0]);
    p.text(true, TITLE_SIZE, x0 + 6.0, top - 14.0 - TITLE_PITCH, title[1]);
    let (left, right, bottom, ptop) = (x0 + 34.0, x0 + PANEL_W - 10.0, top - PANEL_H + 60.0, top - 60.0);
    for i in 0..=TICKS {
        let y = bottom + (ptop - bottom) * i as f64 / TICKS as f64;
        p.line(left, y, right, y);
        p.right(TICK, left - 3.0, y - 2.5, &format!("{}", i * 20));
    }
    let slot = (right - left) / values.len() as f64;
    for (k, v) in values.iter().enumerate() {
        let cx = left + (k as f64 + 0.5) * slot;
        p.bar(cx - slot * 0.3, bottom, slot * 0.6, v * (ptop - bottom), 0.4);
        p.centred(TICK, cx, bottom - TICK - 3.0, YEARS[k]);
    }
    p.text(false, NOTE, x0 + 6.0, top - PANEL_H + 20.0, note);
}

const VALUES: [f64; 5] = [0.42, 0.55, 0.61, 0.58, 0.73];

/// Running text under the panels, across the full measure.
const PROSE: [&str; 2] = [
    "Funding risk for banks was generally unchanged in the first half of the year as aggregate deposit and \
     liquid asset levels remained relatively stable over this period and deposits grew slightly.",
    "Uninsured deposits continued to decline in the first half of the year and fell to levels last seen \
     several years ago, which helped reduce funding vulnerabilities for banks of every size.",
];

fn prose_below(p: &mut Page, mut y: f64) {
    for para in PROSE {
        y = p.para(LEFT, y, 2.0 * PANEL_W + GUTTER, para);
    }
}

const F2: [&str; 2] = ["Figure 2. Net fair value gains (losses) on", "investment securities"];
const F3: [&str; 2] = ["Figure 3. Liquid assets as a share of total", "assets"];
const F15: [&str; 2] = ["Figure 15. Top-tier ratings for CBO and RBO", "firms"];
const F16: [&str; 2] = ["Figure 16. Outstanding number of supervisory", "findings, CBO and RBO firms"];
const F17: [&str; 2] = ["Figure 17. Outstanding findings by", "category, CBO firms"];
const F18: [&str; 2] = ["Figure 18. Outstanding findings by", "category, RBO firms"];

fn position(md: &str, needle: &str) -> usize {
    md.find(needle).unwrap_or_else(|| panic!("{needle:?} missing:\n{md}"))
}

/// Each title is one bold line of its own, both its lines joined.
fn assert_whole_title(md: &str, title: [&str; 2]) {
    let whole = format!("**{} {}**", title[0], title[1]);
    assert!(md.lines().any(|l| l.trim() == whole), "title not one whole bold line: {whole:?}\n{md}");
}

#[test]
fn side_by_side_panels_are_read_one_panel_at_a_time() {
    let mut p = Page::default();
    let top = 720.0;
    panel(&mut p, LEFT, top, F2, "Note: Gains are fair value less cost.", &VALUES);
    panel(&mut p, LEFT + PANEL_W + GUTTER, top, F3, "Note: Liquid assets are cash plus securities.", &VALUES);
    prose_below(&mut p, top - PANEL_H - 30.0);
    let md = convert(&p);
    assert_whole_title(&md, F2);
    assert_whole_title(&md, F3);
    let order = [position(&md, F2[0]), position(&md, "Gains are fair"), position(&md, F3[0]), position(&md, "Liquid assets are cash")];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "panels not read one at a time {order:?}:\n{md}");
}

#[test]
fn grid_of_panels_is_read_row_by_row_with_whole_titles() {
    let mut p = Page::default();
    let right = LEFT + PANEL_W + GUTTER;
    panel(&mut p, LEFT, 740.0, F15, "Note: Composite ratings of CBO and RBO firms.", &VALUES);
    panel(&mut p, right, 740.0, F16, "Note: Values prior to 2024 are as of year-end.", &VALUES);
    panel(&mut p, LEFT, 420.0, F17, "Note: Total supervisory findings for CBO firms.", &VALUES);
    panel(&mut p, right, 418.0, F18, "Note: Total supervisory findings for RBO firms.", &VALUES);
    prose_below(&mut p, 418.0 - PANEL_H - 24.0);
    let md = convert(&p);
    for title in [F15, F16, F17, F18] {
        assert_whole_title(&md, title);
    }
    let order = [
        position(&md, F15[0]),
        position(&md, "Composite ratings"),
        position(&md, F16[0]),
        position(&md, "Values prior"),
        position(&md, F17[0]),
        position(&md, "findings for CBO"),
        position(&md, F18[0]),
        position(&md, "findings for RBO"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "grid not read row by row {order:?}:\n{md}");
}
