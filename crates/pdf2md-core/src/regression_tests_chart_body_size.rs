//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A survey-report page: a section title, running 10pt prose, and a line
//! chart with no gridlines or value axis whose 7pt data labels sit above each
//! point. The chart is not recognised as a chart, so every label baseline is a
//! line of its own and the labels outnumber the prose lines. The page body size
//! must still be the prose's, so no prose line is graded as a heading and the
//! section title keeps its H2 level. All content is synthetic.

use super::regression_tests_charts::{convert, flat, heading_lines, Page};

const LABEL: f64 = 7.0;
const AXIS: f64 = 8.0;
const TITLE: f64 = 14.0;
const FIGURE_TITLE: f64 = 9.0;
const LEFT: f64 = 90.0;
const TEXT_W: f64 = 430.0;

/// Four series over twelve years, like a share-by-group line chart.
const SERIES: [[f64; 12]; 4] = [
    [77.0, 77.0, 80.0, 82.0, 85.0, 87.0, 88.0, 89.0, 91.0, 88.0, 87.0, 87.0],
    [62.0, 62.0, 66.0, 68.0, 69.0, 72.0, 73.0, 72.0, 74.0, 70.0, 67.0, 68.0],
    [55.0, 60.0, 64.0, 64.0, 69.0, 69.0, 66.0, 67.0, 70.0, 63.0, 63.0, 64.0],
    [47.0, 42.0, 48.0, 46.0, 56.0, 49.0, 54.0, 45.0, 49.0, 49.0, 48.0, 47.0],
];

const OPENING: &str = "Overall a large share of adults said that they received a raise or a promotion over the \
     past year, which is similar to the prior year, and a smaller share said that they asked for \
     a raise or a promotion at their current job before the survey was fielded this year.";

const PARAS: [&str; 3] = [
    "doing okay or living comfortably has increased by ten percentage points among adults with at \
     least a degree. In contrast, those with less schooling have not experienced any lasting gains \
     over the period covered by the survey, and the gap between the groups has widened further.",
    "Differences in financial well-being across groups also persisted this year. Most adults in the \
     largest group were doing okay or living comfortably, followed by smaller shares of adults in \
     each of the other groups that the survey is large enough to measure with any confidence.",
    "Parents living with their children are one group that has seen large changes in well-being \
     since the onset of the pandemic. After rising sharply, the share of parents doing okay has \
     fallen since that time and the gap between parents and all other adults has notably widened.",
];

/// The line chart: figure title, `Percent` unit, one 7pt data label above
/// every point, the stroked series, an 8pt year axis and a 7pt legend.
fn line_chart(p: &mut Page, top: f64) -> f64 {
    p.text(true, FIGURE_TITLE, LEFT + 6.0, top, "Figure 2. Doing okay financially (by year and education)");
    p.text(false, LABEL, LEFT + 12.0, top - 34.0, "Percent");
    let bottom = top - 200.0;
    let (x0, step, scale) = (LEFT + 24.0, 34.4, 3.0);
    let at = |k: usize, v: f64| (x0 + k as f64 * step, bottom + (v - 35.0) * scale);
    for series in SERIES {
        for k in 1..series.len() {
            let (xa, ya) = at(k - 1, series[k - 1]);
            let (xb, yb) = at(k, series[k]);
            p.line(xa, ya, xb, yb);
        }
        for (k, v) in series.iter().enumerate() {
            let (x, y) = at(k, *v);
            p.centred(LABEL, x, y + 6.0, &format!("{v:.0}"));
        }
    }
    let years: Vec<String> = (2013..2025).map(|y| y.to_string()).collect();
    for (k, y) in years.iter().enumerate() {
        p.centred(AXIS, at(k, 35.0).0, bottom - 14.0, y);
    }
    p.text(false, LABEL, LEFT + 40.0, bottom - 28.0, "Bachelor degree   Some college or associate   High school   Less than high school");
    p.text(false, AXIS, LEFT + 6.0, bottom - 48.0, "Note: Among all adults. Results differ slightly from earlier reports.");
    bottom - 72.0
}

/// Section title, opening paragraph, the chart, then the running prose.
fn survey_page() -> Page {
    let mut p = Page::default();
    p.text(true, TITLE, LEFT, 740.0, "Promotions and Moving to New Jobs");
    let y = p.para(LEFT, 714.0, TEXT_W, OPENING);
    let mut y = line_chart(&mut p, y - 10.0);
    for para in PARAS {
        y = p.para(LEFT, y, TEXT_W, para);
    }
    p
}

#[test]
fn line_chart_labels_do_not_grade_prose_as_headings() {
    let md = convert(&survey_page());
    let headings: Vec<&str> =
        heading_lines(&md).into_iter().filter(|h| !h.trim_start().starts_with("### Figure")).collect();
    assert_eq!(headings, vec!["## Promotions and Moving to New Jobs"], "only the section title is a heading:\n{md}");
}

#[test]
fn line_chart_labels_leave_prose_paragraphs_whole() {
    let md = convert(&survey_page());
    let text = flat(&md);
    for para in std::iter::once(&OPENING).chain(PARAS.iter()) {
        let para = para.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(&para), "paragraph split or lost: {para:?}\n{md}");
    }
}
