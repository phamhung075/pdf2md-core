//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! End-labelled bar charts drawn with the slack of real charts (bars a
//! fraction of a point off, rounded values, touching clusters), charts set
//! one above the other, and the unit told apart from the words near it. All
//! content is synthetic.

use super::regression_tests_bar_ends::*;
use super::regression_tests_charts::*;
use super::regression_tests_common::*;

#[test]
fn a_unit_level_with_the_last_bar_still_heads_the_values() {
    let md = convert(&page(&CARE, true, Look { unit_drop: Some(1.4), ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "Percent", None)], "\n{md}");
}

#[test]
fn a_word_under_the_plot_start_is_not_the_unit() {
    let md = convert(&page(&CARE, true, Look { left_word: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "Percent", None)], "\n{md}");
    assert!(flat(&md).contains("Respondents"), "the word stays as text:\n{md}");
}

#[test]
fn bars_a_fraction_of_a_point_off_their_baseline_still_read() {
    let md = convert(&page(&PAYMENTS, true, Look { jitter: 0.4, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&PAYMENTS, "", None)], "\n{md}");
}

/// A long scale: a value rounded half a unit down is two points short of
/// its bar, and still its bar's.
#[test]
fn a_rounded_value_still_matches_its_bar() {
    let wide = Chart { scale: 4.0, ..CARE };
    let md = convert(&page(&wide, true, Look { stretch: Some((2, 1.8)), ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&wide, "Percent", None)], "\n{md}");
}

/// A short scale: a bar drawn most of a point long is still its value's.
#[test]
fn a_bar_drawn_a_little_long_still_matches_its_value() {
    let md = convert(&page(&PAYMENTS, true, Look { stretch: Some((1, 0.6)), ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&PAYMENTS, "", None)], "\n{md}");
}

/// Figure 30 style, one series of columns: the unit over the plot's start
/// heads the values.
#[test]
fn a_single_series_of_columns_becomes_a_table_headed_by_its_unit() {
    const FRAUD: Chart = Chart {
        cats: &[(&["18-29"], &[14]), (&["30-44"], &[17]), (&["45-59"], &[25]), (&["60+"], &[26])],
        names: &[],
        unit: "Percent",
        scale: 2.35,
        thick: 10.7,
        inner: 0.0,
        outer: 20.0,
    };
    let md = convert(&page(&FRAUD, false, Look::default()));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&FRAUD, "Percent", None)], "\n{md}");
}

/// Two charts on one baseline, one above the other: two tables.
#[test]
fn two_charts_one_above_the_other_are_two_tables() {
    const OTHER: Chart = Chart {
        cats: &[(&["Renters"], &[40]), (&["Owners"], &[22]), (&["Others"], &[9])],
        names: &[],
        unit: "Percent",
        scale: 1.775,
        thick: 11.9,
        inner: 0.0,
        outer: 9.3,
    };
    let mut p = Page::default();
    let y = hbars(&mut p, &CARE, 40.0, 740.0, Look::default());
    hbars(&mut p, &OTHER, 40.0, y, Look::default());
    let md = convert(&p);
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "Percent", None), expected(&OTHER, "Percent", None)], "\n{md}");
}

#[test]
fn touching_clusters_a_fraction_of_a_point_apart_still_read() {
    let touching = Chart { inner: 0.0, ..PAYMENTS };
    let md = convert(&page(&touching, true, Look { nudge: Some((2, 0.3)), ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&touching, "", None)], "\n{md}");
}

#[test]
fn words_near_the_plot_corner_are_not_the_unit() {
    let md = convert(&page(&CARE, true, Look { decoys: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "Percent", None)], "\n{md}");
    let fraud = Chart { cats: &[(&["18-29"], &[14]), (&["30-44"], &[17]), (&["45-59"], &[25]), (&["60+"], &[26])], names: &[], unit: "Percent", scale: 2.35, thick: 10.7, inner: 0.0, outer: 20.0 };
    let md = convert(&page(&fraud, false, Look { decoys: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&fraud, "Percent", None)], "\n{md}");
}

#[test]
fn two_words_at_the_corner_leave_the_header_empty() {
    let md = convert(&page(&CARE, true, Look { second_word: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "", None)], "which word is the unit is not known:\n{md}");
}

#[test]
fn a_note_under_the_plot_is_not_the_unit() {
    let md = convert(&page(&CARE, true, Look { no_unit: true, note_close: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "", None)], "\n{md}");
    assert!(flat(&md).contains("Source: survey"), "the note stays as text:\n{md}");
}

/// A legend that lists the series in another order than the bars of each
/// cluster: the columns follow the legend, and each value stays under the
/// series whose swatch has its bar's colour.
#[test]
fn columns_follow_the_legend_and_values_follow_their_colour() {
    for (c, horizontal) in [(&PAYMENTS, true), (&CHALLENGES, false)] {
        let md = convert(&page(c, horizontal, Look { legend_reversed: true, ..Look::default() }));
        let mut want = expected(c, "", None);
        for row in want.iter_mut() {
            row[1..].reverse();
        }
        let tables = parse_gfm_tables(&md);
        assert_eq!(tables.len(), 1, "one table:\n{md}");
        assert_eq!(tables[0], want, "each value under its colour's series:\n{md}");
    }
}
