//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Repeated figure captions are content, not running furniture. A chart
//! gallery puts the same attribution line ("Data source: …") under every
//! chart, so on most pages the last chart's attribution is also the last text
//! of the page and repeats identically there page after page — exactly the
//! shape of a running footer. What tells it apart is that the same line also
//! appears in the body of the pages, under the charts above. Every occurrence
//! must survive, while a real running footer (bottom of every page, never in
//! the body) is still kept only once.
//! All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_common2::convert_synth;

const SOURCE: &str = "Data source: Synthetic Energy Agency, Monthly Outlook, November";
const FOOTER: &str = "Synthetic Energy Agency | Monthly Outlook";
/// Pages of the gallery (the furniture passes need at least three).
const GALLERY_PAGES: usize = 4;
/// Baselines of the stacked charts' titles, top to bottom, in points; the
/// attribution sits `SOURCE_DROP_PT` below its chart's title.
const CHART_TOP_Y: [f64; 3] = [740.0, 500.0, 260.0];
const SOURCE_DROP_PT: f64 = 190.0;
/// Rows of values in each chart, and their pitch below the title.
const CHART_ROWS: usize = 3;
const ROW_PITCH_PT: f64 = 30.0;
const LEFT_X: f64 = 72.0;
const FOOTER_Y: f64 = 30.0;

fn gallery_page(page: usize, with_footer: bool) -> String {
    let mut ops = Vec::new();
    for (c, top) in CHART_TOP_Y.iter().enumerate() {
        ops.push(tm_text(LEFT_X, *top, &format!("Figure {page}.{c} production by synthetic region")));
        for r in 0..CHART_ROWS {
            let y = top - ROW_PITCH_PT * (r + 1) as f64;
            ops.push(tm_text(LEFT_X, y, &format!("region {r} of figure {page}.{c}: {} units", 10 + r + c)));
        }
        ops.push(tm_text(LEFT_X, top - SOURCE_DROP_PT, SOURCE));
    }
    if with_footer {
        ops.push(tm_text(LEFT_X, FOOTER_Y, FOOTER));
    }
    ops.join("\n")
}

#[test]
fn attribution_repeated_under_every_chart_is_not_a_running_footer() {
    for with_footer in [false, true] {
        let pages: Vec<String> = (1..=GALLERY_PAGES).map(|p| gallery_page(p, with_footer)).collect();
        let md = convert_synth(&pages);
        let plain = strip_emphasis(&md);
        assert_eq!(
            count_occurrences(&plain, SOURCE),
            GALLERY_PAGES * CHART_TOP_Y.len(),
            "footer={with_footer}: every chart keeps its attribution:\n{md}"
        );
        if with_footer {
            assert_eq!(count_occurrences(&plain, FOOTER), 1, "the real running footer is kept once:\n{md}");
        }
    }
}
