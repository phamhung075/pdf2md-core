//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! End-labelled bar charts that must stay text: a number that belongs to no
//! bar or to two, a label that belongs to no bar, a value inside its bar,
//! bars not drawn to the scale of their values, a value set far from its
//! bar, a colour no legend names, and bars on a value axis. All content is
//! synthetic.

use super::regression_tests_bar_ends::*;
use super::regression_tests_charts::*;
use super::regression_tests_common::*;

/// Whether a table reads the chart: a row headed by one of its categories
/// (a table built from the chart's text lines alone is a separate matter).
fn chart_table(md: &str, c: &Chart) -> bool {
    let labels: Vec<String> = c.cats.iter().map(|(l, _)| l.join(" ")).collect();
    let rows = expected(c, "", None);
    parse_gfm_tables(md).iter().flatten().any(|row| row.first().is_some_and(|h| labels.contains(h)) && rows.contains(row))
}

fn refused(c: &Chart, horizontal: bool, look: Look, why: &str) {
    let md = convert(&page(c, horizontal, look));
    assert!(!chart_table(&md, c), "{why}:\n{md}");
    let label = c.cats[1].0[0];
    assert!(flat(&md).contains(label), "the chart's text stays:\n{md}");
}

#[test]
fn a_number_between_two_bars_keeps_the_chart_as_text() {
    refused(&PAYMENTS, true, Look { between: true, ..Look::default() }, "a number between two bars belongs to neither");
    refused(&CARE, true, Look { between: true, ..Look::default() }, "a number between two bars belongs to neither");
}

#[test]
fn two_numbers_past_one_bar_keep_the_chart_as_text() {
    refused(&CARE, true, Look { double: true, ..Look::default() }, "a bar has one value");
}

#[test]
fn a_label_with_no_bar_keeps_the_chart_as_text() {
    refused(&CARE, true, Look { header: true, ..Look::default() }, "a group heading maps to no bar");
    refused(&CHALLENGES, false, Look { header: true, ..Look::default() }, "a category maps to no column");
}

#[test]
fn a_value_inside_its_bar_keeps_the_chart_as_text() {
    refused(&CARE, true, Look { inside: true, ..Look::default() }, "values inside and past the bars");
    refused(&CHALLENGES, false, Look { inside: true, ..Look::default() }, "values inside and past the columns");
}

#[test]
fn bars_not_drawn_to_scale_keep_the_chart_as_text() {
    refused(&CARE, true, Look { skew: true, ..Look::default() }, "a bar's length disagrees with its value");
    refused(&CHALLENGES, false, Look { skew: true, ..Look::default() }, "a column's height disagrees with its value");
}

#[test]
fn a_value_far_past_its_bar_keeps_the_chart_as_text() {
    refused(&CARE, true, Look { far: Some(30.0), ..Look::default() }, "a value far from its bar's end");
    refused(&CHALLENGES, false, Look { far: Some(30.0), ..Look::default() }, "a value far over its column");
}

#[test]
fn a_value_a_little_past_its_bar_still_belongs_to_it() {
    for gap in [6.0, -0.5] {
        let md = convert(&page(&CARE, true, Look { far: Some(gap), ..Look::default() }));
        assert_eq!(parse_gfm_tables(&md), vec![expected(&CARE, "Percent", None)], "gap {gap}:\n{md}");
    }
}

#[test]
fn a_bar_in_a_colour_of_its_own_keeps_a_single_series_as_text() {
    refused(&CARE, true, Look { recolour: true, ..Look::default() }, "two colours and no legend");
}

#[test]
fn clustered_bars_without_a_legend_keep_the_chart_as_text() {
    refused(&PAYMENTS, true, Look { no_legend: true, ..Look::default() }, "no legend, no series names");
    refused(&CHALLENGES, false, Look { no_legend: true, ..Look::default() }, "no legend, no series names");
}

#[test]
fn end_labelled_bars_on_a_value_axis_keep_their_chart_text() {
    refused(&CARE, true, Look { axis: true, ..Look::default() }, "a value axis keeps the chart as chart text");
}

/// Equal squares with equal numbers over them (markers of a flat line) are
/// not bars: nothing shows the lengths follow the values.
#[test]
fn equal_marks_with_equal_values_are_not_bars() {
    const FLAT: Chart = Chart {
        cats: &[(&["2021"], &[6]), (&["2022"], &[6]), (&["2023"], &[6]), (&["2024"], &[6])],
        names: &[],
        unit: "Percent",
        scale: 1.0,
        thick: 6.0,
        inner: 0.0,
        outer: 30.0,
    };
    refused(&FLAT, false, Look::default(), "equal marks carry no scale");
}

/// A table's shaded header: cells side by side under their years (`2011`,
/// `2016`), sub-headings in the cells under them. Equal cells show no scale,
/// however close the two years' ratio comes to one.
#[test]
fn equal_shaded_cells_under_years_are_not_bars() {
    let mut p = Page::default();
    p.text(true, 9.0, 42.5, 449.4, "Structure des familles avec enfants mineurs");
    let tint = 0.9;
    p.bar(42.5, 424.6, 84.9, 20.4, tint);
    p.bar(127.4, 434.8, 43.9, 10.2, tint);
    p.bar(171.4, 434.8, 43.9, 10.2, tint);
    for (x, w) in [(127.4, 25.5), (152.9, 18.4), (171.4, 25.5), (196.9, 18.4)] {
        p.bar(x, 424.6, w, 10.2, tint);
    }
    p.text(false, 5.7, 143.7, 437.6, "2011");
    p.text(false, 5.7, 187.6, 437.6, "2016");
    for x in [129.1, 173.1] {
        p.text(false, 5.7, x, 427.4, "en milliers");
    }
    for x in [158.3, 202.2] {
        p.text(false, 5.7, x, 427.4, "en %");
    }
    let rows = [("Couples avec enfant(s)", ["6 253,6", "78,4", "6 176,6", "76,9"]), ("Familles monoparentales", ["1 721,1", "21,6", "1 855,6", "23,1"])];
    for (r, (name, cells)) in rows.iter().enumerate() {
        let y = 416.2 - 8.1 * r as f64;
        p.text(false, 6.7, 42.5, y, name);
        for (c, x1) in cells.iter().zip([150.1, 169.9, 194.1, 213.9]) {
            p.text(false, 6.7, x1 - width(c, 6.7), y, c);
        }
    }
    let md = convert(&p);
    // A bar table reads one value per category: `| 6 253,6 1 721,1 | 2011 |`.
    let year_value = parse_gfm_tables(&md).into_iter().flatten().any(|r| r.len() == 2 && (r[1] == "2011" || r[1] == "2016"));
    assert!(!year_value, "a heading year is no bar's value:\n{md}");
}

#[test]
fn bars_mostly_without_values_keep_the_chart_as_text() {
    refused(&CARE, true, Look { bare: 3, ..Look::default() }, "most bars carry no value");
}

#[test]
fn a_cluster_missing_a_bar_keeps_the_chart_as_text() {
    // Thick bars, so the hole stays within one run of bars.
    let thick = Chart { thick: 11.0, inner: 2.0, outer: 8.0, scale: 0.08, ..PAYMENTS };
    refused(&thick, true, Look { drop_bar: Some((1, 0)), ..Look::default() }, "a cluster's bars no longer follow the series order");
}

#[test]
fn a_value_on_two_overlapping_bars_keeps_the_chart_as_text() {
    // The first cluster's two bars end close together, so its value starts
    // just past either bar's end.
    let overlapping = Chart {
        cats: &[(&["Renters"], &[1100, 1120]), (&["Owners"], &[700, 1500]), (&["Others"], &[600, 1400])],
        inner: -4.0,
        ..PAYMENTS
    };
    // The first cluster's second bar carries no value of its own, so the
    // first value could be either bar's.
    refused(&overlapping, true, Look { missing: Some((0, 1)), ..Look::default() }, "a value on two bars' bands");
}

/// A table's shaded header: two equal cells side by side under the year row
/// (`2017 (r)`, `2018`), the year just over the second cell's sub-heading
/// cell. One number past one of two equal cells shows no scale at all.
#[test]
fn one_year_over_two_equal_shaded_cells_is_not_a_bar_value() {
    // INSEE geometry, raised to the middle of the page.
    const DY: f64 = 400.0;
    let mut p = Page::default();
    p.para(42.5, 740.0, 520.0, PARAS[0]);
    p.text(true, 9.0, 42.5, DY + 213.9, "Prelevements obligatoires des administrations publiques");
    let tint = 0.9;
    p.bar(42.5, DY + 169.8, 87.9, 27.6, tint);
    p.bar(130.4, DY + 187.2, 42.5, 10.2, tint);
    p.bar(172.9, DY + 187.2, 42.5, 10.2, tint);
    for (x, w) in [(130.4, 22.7), (153.1, 19.8), (172.9, 22.7), (195.6, 19.8)] {
        p.bar(x, DY + 169.8, w, 17.4, tint);
    }
    p.text(false, 6.0, 142.1, DY + 190.0, "2017 (r)");
    p.text(false, 6.0, 188.2, DY + 190.0, "2018");
    for (x, top, low) in [(140.4, "en", "Md"), (157.4, "en %", "du PIB"), (182.2, "en", "Md"), (199.9, "en %", "du PIB")] {
        p.text(false, 6.0, x, DY + 179.8, top);
        p.text(false, 6.0, x, DY + 172.6, low);
    }
    let rows = [
        ("Etat", ["324,7", "14,1", "322,8", "13,7"]),
        ("Impots", ["316,4", "13,8", "314,5", "13,4"]),
        ("Cotisations sociales", ["8,3", "0,4", "8,3", "0,4"]),
        ("Odac", ["14,2", "0,6", "11,8", "0,5"]),
        ("Administrations publiques locales", ["142,8", "6,2", "150,8", "6,4"]),
        ("Total", ["1 036,9", "45,2", "1 058,1", "45,0"]),
    ];
    for (r, (name, cells)) in rows.iter().enumerate() {
        let y = DY + 161.5 - 8.1 * r as f64;
        p.text(false, 6.7, 42.5, y, name);
        for (c, x1) in cells.iter().zip([151.7, 168.7, 194.2, 211.2]) {
            p.text(false, 6.7, x1 - width(c, 6.7), y, c);
        }
    }
    // The page's other numbers: footnote markers and the page number.
    p.text(false, 3.9, 68.4, DY + 155.7, "1");
    p.text(false, 3.9, 103.1, DY + 107.1, "2");
    p.para(42.5, DY + 100.0, 520.0, PARAS[1]);
    p.text(false, 8.0, 300.0, 40.0, "126");
    let md = convert(&p);
    // A bar table reads one value per category: `| 322,8 13,7 … | 2018 |`.
    let year_value = parse_gfm_tables(&md).into_iter().flatten().any(|r| r.iter().skip(1).any(|c| c == "2018" || c == "2017 (r)") && r[0].contains("322,8"));
    assert!(!year_value, "a heading year is no bar's value:\n{md}");
}
