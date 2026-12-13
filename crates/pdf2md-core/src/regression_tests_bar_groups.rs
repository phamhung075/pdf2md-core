//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Clustered end-labelled bar charts whose categories sit under group
//! headings: a heading is a line of the label column in a bar slot of its own,
//! drawn with no bar, followed by the categories of its group. The chart reads
//! as one category-by-series table, each heading a row with empty value
//! cells, rows in the chart's order. All content is synthetic.

use super::regression_tests_bar_ends::{width, GRAYS, VALUE};
use super::regression_tests_charts::*;
use super::regression_tests_common::*;

pub(crate) const LABEL: f64 = 8.0;
/// Bar thickness, and the gap between two clusters.
pub(crate) const THICK: f64 = 6.4;
pub(crate) const OUTER: f64 = 3.2;
/// Points per unit of value.
pub(crate) const SCALE: f64 = 8.0;
/// A label ends this far left of the plot.
const LABEL_GAP: f64 = 4.4;
/// A value starts this far past its bar's end.
const END_GAP: f64 = 2.0;
pub(crate) const SERIES: [&str; 2] = ["2024", "2023"];

/// One row of the chart, top-down.
#[derive(Clone, Copy)]
pub(crate) enum Row<'a> {
    /// A group heading with no bar.
    Head(&'a str),
    /// A category and its value per series.
    Cat(&'a str, [f64; 2]),
    /// A slot left empty.
    Gap,
}

use Row::{Cat, Gap, Head};

/// Census-style chart: an overall row, then three groups.
pub(crate) const GROUPS: &[Row] = &[
    Cat("All adults", [12.4, 12.1]),
    Head("Age group"),
    Cat("18 to 29", [17.3, 16.8]),
    Cat("30 to 44", [13.9, 14.6]),
    Cat("45 to 64", [9.2, 9.0]),
    Head("Housing status"),
    Cat("Owner*", [6.1, 6.5]),
    Cat("Renter", [21.7, 20.9]),
    Head("Census division2"),
    Cat("Pacific", [11.0, 10.4]),
    Cat("Mountain*", [14.2, 13.1]),
    Cat("New England", [5.6, 5.9]),
];

/// How the chart is drawn.
#[derive(Clone, Copy, Default)]
pub(crate) struct Look {
    /// Values drawn as runs with leading spaces, so the run starts left of
    /// the bar's end and its digits just past it.
    pub padded: bool,
    /// Headings set in the regular weight.
    pub regular: bool,
    /// A word on the first heading's row, out in the plot.
    pub mark: Option<&'static str>,
    /// A small filled mark on the first heading's row, out in the plot.
    pub tick: bool,
    /// Empty slots added after every heading.
    pub extra_slots: usize,
    /// The first category's second value drawn in one run after another
    /// number that sits inside the bar (`5.2  6.9`, the first hidden).
    pub glued: bool,
    /// Headings set this many points under their slot's centre.
    pub head_drop: f64,
    /// A light panel filled behind the whole figure.
    pub panel: bool,
    /// The first category's label ending just inside the plot.
    pub overlap: bool,
}

/// The chart: title, legend at the top right, clusters of two touching bars
/// top-down, labels and headings right-aligned left of the plot, values past
/// the bar ends, a note under it. Returns the next free baseline.
pub(crate) fn grouped(p: &mut Page, rows: &[Row], top: f64, look: Look) -> f64 {
    let x0 = 40.0;
    p.text(false, 9.0, x0, top, "Figure 7.");
    p.text(true, 10.0, x0, top - 12.0, "Share of Adults Without a Regular Doctor by Selected Characteristics");
    let left = x0 + 150.0;
    let pitch = 2.0 * THICK + OUTER;
    let mut y = top - 36.0;
    if look.panel {
        let slots = rows.len() as f64 * (1.0 + look.extra_slots as f64);
        p.bar(x0 - 4.0, y - pitch * slots - 4.0, 516.0, pitch * slots + 8.0, 0.93);
    }
    let longest = rows.iter().filter_map(|r| if let Cat(_, v) = r { Some(v[0].max(v[1])) } else { None }).fold(0.0, f64::max);
    let lx = left + SCALE * longest + 20.0;
    for (s, name) in SERIES.iter().enumerate() {
        let sy = y - 1.0 - 10.2 * s as f64;
        p.bar(lx, sy, 9.9, 8.3, GRAYS[s]);
        p.text(false, LABEL, lx + 12.7, sy + 1.4, name);
    }
    let mut first_head = true;
    let mut first_row = true;
    for row in rows {
        let centre = y - THICK;
        let base = centre - 2.8;
        match *row {
            Head(text) => {
                p.text(!look.regular, LABEL, left - LABEL_GAP - width(text, LABEL), base - look.head_drop, text);
                if first_head {
                    if let Some(m) = look.mark {
                        p.text(false, VALUE, left + 30.0, centre - 2.5, m);
                    }
                    if look.tick {
                        p.bar(left + 30.0, centre - 1.5, 3.0, 3.0, 0.4);
                    }
                }
                first_head = false;
                y -= pitch * look.extra_slots as f64;
            }
            Cat(text, vals) => {
                let first_cat = std::mem::replace(&mut first_row, false);
                let end = if look.overlap && first_cat { left + 0.6 } else { left - LABEL_GAP };
                p.text(false, LABEL, end - width(text, LABEL), base, text);
                for (s, v) in vals.iter().enumerate() {
                    let by = y - (s + 1) as f64 * THICK;
                    let len = SCALE * v;
                    p.bar(left, by, len, THICK, GRAYS[s]);
                    let digits = format!("{v:.1}");
                    let at = left + len + END_GAP;
                    if look.glued && s == 1 && first_cat {
                        let run = format!("5.2  {digits}");
                        p.text(false, VALUE, at + width(&digits, VALUE) - width(&run, VALUE), by + THICK / 2.0 - 2.5, &run);
                    } else if look.padded {
                        let pad = " ".repeat(4 + 3 * s);
                        p.text(false, VALUE, at - width(&pad, VALUE), by + THICK / 2.0 - 2.5, &format!("{pad}{digits}"));
                    } else {
                        p.text(false, VALUE, at, by + THICK / 2.0 - 2.5, &digits);
                    }
                }
            }
            Gap => {}
        }
        y -= pitch;
    }
    p.text(false, 7.0, x0, y - 14.0, "Note: Synthetic survey of adults aged 18 to 64. An asterisk marks a significant change.");
    // The figure's box (its rules also pin the page's axes).
    p.frame(x0 - 6.0, y - 24.0, 520.0, top - y + 36.0);
    y - 40.0
}

/// A paragraph drawn one word per text run, as producers that kern every
/// word do, wrapped at `max_w`. Returns the next free baseline.
fn prose(p: &mut Page, x: f64, mut y: f64, max_w: f64, text: &str) -> f64 {
    let space = width(" ", BODY);
    let mut at = x;
    for word in text.split_whitespace() {
        let w = width(word, BODY);
        if at > x && at + w > x + max_w {
            at = x;
            y -= 12.0;
        }
        p.text(false, BODY, at, y, word);
        at += w + space;
    }
    y - 24.0
}

pub(crate) fn page(rows: &[Row], look: Look) -> Page {
    let mut p = Page::default();
    let y = prose(&mut p, 40.0, 740.0, 520.0, PARAS[0]);
    let y = grouped(&mut p, rows, y, look);
    prose(&mut p, 40.0, y, 520.0, PARAS[1]);
    p
}

/// The table the chart must give: series in legend order, every row in
/// order, a heading's value cells empty.
pub(crate) fn expected(rows: &[Row]) -> Vec<Vec<String>> {
    let mut out = vec![vec![String::new(), SERIES[0].to_string(), SERIES[1].to_string()]];
    for row in rows {
        match row {
            Head(t) => out.push(vec![t.to_string(), String::new(), String::new()]),
            Cat(t, v) => out.push(vec![t.to_string(), format!("{:.1}", v[0]), format!("{:.1}", v[1])]),
            Gap => {}
        }
    }
    out
}

#[test]
fn clustered_bars_under_group_headings_become_one_table_with_heading_rows() {
    let md = convert(&page(GROUPS, Look::default()));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables, vec![expected(GROUPS)], "\n{md}");
    let (title, table, note) = (md.find("Figure 7.").expect("title"), md.find("| All adults").expect("table"), md.find("Note: Synthetic").expect("note"));
    assert!(title < table && table < note, "order title, table, note:\n{md}");
    assert_eq!(count_occurrences(&md, "Housing status"), 1, "a heading is a row, not repeated as text:\n{md}");
    let text = flat(&md);
    for para in &PARAS[..2] {
        assert!(text.contains(&para.split_whitespace().collect::<Vec<_>>().join(" ")), "paragraph split:\n{md}");
    }
}

#[test]
fn a_chart_opening_with_a_group_heading_starts_with_its_row() {
    let rows = &GROUPS[1..];
    let md = convert(&page(rows, Look::default()));
    assert_eq!(parse_gfm_tables(&md), vec![expected(rows)], "\n{md}");
}

#[test]
fn group_headings_in_the_regular_weight_are_rows_too() {
    let md = convert(&page(GROUPS, Look { regular: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(GROUPS)], "\n{md}");
}

/// Each value is a run padded with leading spaces: the run starts over the
/// bar, its digits just past the bar's end.
#[test]
fn values_padded_with_leading_spaces_belong_to_the_bar_their_digits_follow() {
    let md = convert(&page(GROUPS, Look { padded: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(GROUPS)], "\n{md}");
    let rows = &GROUPS[2..5];
    let md = convert(&page(rows, Look { padded: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(rows)], "without headings:\n{md}");
}

/// A heading set a little under its slot's centre (its baseline dropped by an
/// eighth of the pitch) still heads its group.
#[test]
fn a_heading_a_little_off_its_slot_still_heads_its_group() {
    let md = convert(&page(GROUPS, Look { head_drop: 2.0, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(GROUPS)], "\n{md}");
}

/// The figure on a light panel: the panel behind a heading's row is no mark.
#[test]
fn a_grouped_chart_on_a_shaded_panel_reads_too() {
    let md = convert(&page(GROUPS, Look { panel: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(GROUPS)], "\n{md}");
}

/// Most groups hold one category: the pitch is read between clusters of one
/// group, never across a heading's slot.
#[test]
fn groups_of_one_category_keep_their_headings_apart() {
    let rows = &[
        Cat("All adults", [12.4, 12.1]),
        Cat("Veterans", [8.3, 9.1]),
        Head("Housing status"),
        Cat("Renter", [21.7, 20.9]),
        Head("Insurance"),
        Cat("Uninsured", [17.6, 18.2]),
        Head("Region"),
        Cat("Pacific", [11.0, 10.4]),
    ];
    let md = convert(&page(rows, Look::default()));
    assert_eq!(parse_gfm_tables(&md), vec![expected(rows)], "\n{md}");
}

/// A category label reaching just into the plot is a label, digits and all.
#[test]
fn a_label_reaching_just_into_the_plot_still_labels_its_cluster() {
    let rows = &GROUPS[1..5];
    let md = convert(&page(rows, Look { overlap: true, ..Look::default() }));
    assert_eq!(parse_gfm_tables(&md), vec![expected(rows)], "\n{md}");
}
