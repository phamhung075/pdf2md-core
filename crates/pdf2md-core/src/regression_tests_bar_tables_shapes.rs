//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labelled stacked bar charts in the shapes reports draw them: values of
//! narrow segments set close together, a legend listed down the side, legend
//! names with footnote markers, wrapped column labels, a second chart beside
//! the first, two charts one above the other — and the shapes that must stay
//! text because a value or a label cannot be placed. All content is synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

const LABEL: f64 = 6.0;
const ROW_H: f64 = 11.5;
const ROW_PITCH: f64 = 15.5;
const PLOT_W: f64 = 270.0;
const SWATCH: f64 = 7.0;
const GRAYS: [f64; 4] = [0.15, 0.7, 0.4, 0.55];
const NAMES: [&str; 4] = ["Alpha", "Beta", "Gamma", "Delta"];

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// How the legend is laid out.
#[derive(Clone, Copy, PartialEq)]
enum Legend {
    /// One row under the plot.
    Row,
    /// One entry per line under the plot, down the side.
    Column,
    /// Two rows of two entries.
    Grid,
    /// One row far under the plot.
    Far,
    /// One row, each name wrapped onto a second line.
    Wrapped,
}

/// A horizontal stacked bar chart, rows top-down; `None` values are left
/// unprinted. Returns the baseline under the chart.
fn chart(p: &mut Page, x0: f64, top: f64, rows: &[(&str, [Option<u32>; 4])], legend: Legend) -> f64 {
    let left = x0 + 140.0;
    let mut y = top;
    for (name, vals) in rows {
        p.text(false, LABEL, left - 3.0 - width(name, LABEL), y + 3.5, name);
        let mut x = left;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * v.unwrap_or(5) as f64 / 100.0;
            p.bar(x, y, w, ROW_H, GRAYS[s]);
            if let Some(v) = v {
                p.centred(LABEL, x + w / 2.0, y + 3.5, &v.to_string());
            }
            x += w;
        }
        y -= ROW_PITCH;
    }
    let mut ly = y - 4.0;
    if legend == Legend::Far {
        ly -= 80.0;
    }
    for (s, name) in NAMES.iter().enumerate() {
        let (lx, row) = match legend {
            Legend::Row | Legend::Far | Legend::Wrapped => (left + 70.0 * s as f64, 0.0),
            Legend::Column => (left, 13.0 * s as f64),
            Legend::Grid => (left + 90.0 * (s % 2) as f64, 13.0 * (s / 2) as f64),
        };
        p.bar(lx, ly - row, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, lx + SWATCH + 3.0, ly - row + 1.0, name);
        if legend == Legend::Wrapped {
            p.text(false, LABEL, lx + SWATCH + 3.0, ly - row + 1.0 - 7.0, "share");
        }
    }
    ly - 60.0
}

fn some(v: [u32; 4]) -> [Option<u32>; 4] {
    v.map(Some)
}

fn convert_chart(rows: &[(&str, [Option<u32>; 4])], legend: Legend) -> String {
    let mut p = Page::default();
    p.text(true, 8.5, 40.0, 740.0, "Figure 1. Shares by group");
    chart(&mut p, 40.0, 715.0, rows, legend);
    convert(&p)
}

/// The table headed by the series names.
fn series_table(md: &str) -> Option<Vec<Vec<String>>> {
    parse_gfm_tables(md).into_iter().find(|t| t[0].iter().any(|c| NAMES.iter().any(|n| c.starts_with(n)) || c.starts_with("SARL")))
}

fn row(t: &[Vec<String>], label: &str) -> Vec<String> {
    t.iter().find(|r| r[0] == label).cloned().unwrap_or_default()
}

const ROWS: [(&str, [u32; 4]); 3] = [("North", [40, 30, 20, 10]), ("South", [25, 25, 25, 25]), ("West", [10, 20, 30, 40])];

fn rows() -> Vec<(&'static str, [Option<u32>; 4])> {
    ROWS.iter().map(|(n, v)| (*n, some(*v))).collect()
}

#[test]
fn values_set_close_in_narrow_segments_keep_their_own_cells() {
    let mut r = rows();
    r[1].1 = some([90, 6, 2, 2]);
    let md = convert_chart(&r, Legend::Row);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "South"), ["South", "90", "6", "2", "2"], "\n{md}");
}

#[test]
fn a_legend_listed_down_the_side_names_every_series() {
    let md = convert_chart(&rows(), Legend::Column);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0], ["", "Alpha", "Beta", "Gamma", "Delta"], "\n{md}");
    assert_eq!(row(&t, "West"), ["West", "10", "20", "30", "40"], "\n{md}");
}

#[test]
fn a_legend_in_two_rows_reads_row_by_row() {
    let md = convert_chart(&rows(), Legend::Grid);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0], ["", "Alpha", "Beta", "Gamma", "Delta"], "\n{md}");
    assert_eq!(row(&t, "North"), ["North", "40", "30", "20", "10"], "\n{md}");
}

#[test]
fn a_legend_far_from_the_bars_names_no_series() {
    let md = convert_chart(&rows(), Legend::Far);
    assert!(series_table(&md).is_none(), "a distant legend is another figure's:\n{md}");
}

#[test]
fn a_bar_with_no_value_keeps_the_chart_as_text() {
    let mut r = rows();
    r[1].1 = [None; 4];
    let md = convert_chart(&r, Legend::Row);
    assert!(series_table(&md).is_none(), "a bar whose values were not read:\n{md}");
}

#[test]
fn bars_labelled_in_few_segments_keep_the_chart_as_text() {
    let r: Vec<_> = ROWS.iter().map(|(n, v)| (*n, [Some(v[0]), None, None, None])).collect();
    let md = convert_chart(&r, Legend::Row);
    assert!(series_table(&md).is_none(), "most segments unlabelled:\n{md}");
}

#[test]
fn two_values_in_one_segment_keep_the_chart_as_text() {
    let mut p = Page::default();
    chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    // A second number inside North's first segment.
    p.text(false, LABEL, 185.0, 718.5, "7");
    let md = convert(&p);
    assert!(series_table(&md).is_none(), "a segment with two values:\n{md}");
}

#[test]
fn group_labels_beside_the_category_labels_keep_the_chart_as_text() {
    let mut p = Page::default();
    chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    let column = ROWS.iter().map(|(n, _)| 40.0 + 140.0 - 3.0 - width(n, LABEL)).fold(f64::INFINITY, f64::min);
    p.text(false, LABEL, column - 4.0 - width("Region", LABEL), 718.5 - ROW_PITCH, "Region");
    let md = convert(&p);
    assert!(series_table(&md).is_none(), "a group label the table cannot place:\n{md}");
}

#[test]
fn legend_names_with_footnote_markers_read_whole() {
    // Each legend name carries a raised footnote marker after its first word.
    let mut q = Page::default();
    let left = 40.0 + 140.0;
    let mut ty = 715.0;
    for (name, vals) in ROWS {
        q.text(false, LABEL, left - 3.0 - width(name, LABEL), ty + 3.5, name);
        let mut x = left;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * *v as f64 / 100.0;
            q.bar(x, ty, w, ROW_H, GRAYS[s]);
            q.centred(LABEL, x + w / 2.0, ty + 3.5, &v.to_string());
            x += w;
        }
        ty -= ROW_PITCH;
    }
    let ly = ty - 4.0;
    for s in 0..4 {
        let lx = left - 60.0 + 90.0 * s as f64;
        q.bar(lx, ly, SWATCH, SWATCH, GRAYS[s]);
        q.runs(lx + SWATCH + 3.0, ly + 1.0, &[(LABEL, 0.0, "SARL"), (4.0, 2.4, &(s + 1).to_string()), (LABEL, 0.0, " unipersonnelles")]);
    }
    let md = convert(&q);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0][1], "SARL$^{1}$ unipersonnelles", "\n{md}");
    assert_eq!(t[0][4], "SARL$^{4}$ unipersonnelles", "\n{md}");
}

#[test]
fn a_second_chart_beside_the_first_does_not_break_it_apart() {
    let mut p = Page::default();
    chart(&mut p, 20.0, 715.0, &rows(), Legend::Row);
    // Unlabelled bars of a chart to the right, their rows between the
    // first chart's rows.
    for k in 0..6 {
        p.bar(470.0, 722.0 - 7.75 * k as f64, 30.0 + 5.0 * k as f64, 3.5, GRAYS[0]);
    }
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t.len(), 4, "header and three rows:\n{md}");
}

#[test]
fn two_charts_one_above_the_other_are_two_tables() {
    let mut p = Page::default();
    let y = chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    chart(&mut p, 40.0, y, &rows(), Legend::Row);
    let md = convert(&p);
    let tables: Vec<_> = parse_gfm_tables(&md).into_iter().filter(|t| t[0].iter().any(|c| c == "Alpha")).collect();
    assert_eq!(tables.len(), 2, "two charts, two tables:\n{md}");
    assert!(tables.iter().all(|t| t.len() == 4), "{tables:?}");
}

#[test]
fn a_grid_of_coloured_cells_is_not_a_bar_chart() {
    let mut p = Page::default();
    let left = 180.0;
    for (r, (name, _)) in ROWS.iter().enumerate() {
        let y = 700.0 - ROW_H * r as f64;
        p.text(false, LABEL, left - 3.0 - width(name, LABEL), y + 3.5, name);
        for c in 0..4 {
            p.bar(left + 40.0 * c as f64, y, 40.0, ROW_H, GRAYS[c]);
            p.centred(LABEL, left + 40.0 * c as f64 + 20.0, y + 3.5, &(10 * r + c).to_string());
        }
    }
    for (s, name) in NAMES.iter().enumerate() {
        p.bar(left + 70.0 * s as f64, 650.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, left + 70.0 * s as f64 + SWATCH + 3.0, 651.0, name);
    }
    let md = convert(&p);
    assert!(series_table(&md).is_none(), "cells that stack both ways are a shaded grid:\n{md}");
}

/// Stacked columns whose second label line is a little wider than the
/// column's slot, and an axis title under all the columns.
#[test]
fn a_wrapped_column_label_stays_whole_and_an_axis_title_stays_out() {
    let mut p = Page::default();
    let (x0, bottom) = (60.0, 500.0);
    let cats = [("Developed", ""), ("Developing", "(excluding least developed)"), ("Least", "")];
    for (k, (cat, more)) in cats.iter().enumerate() {
        let x = x0 + 70.0 * k as f64;
        let mut base = bottom;
        for (s, v) in [40u32, 35, 25].iter().enumerate() {
            let h = 1.6 * *v as f64;
            p.bar(x, base, 30.0, h, GRAYS[s]);
            p.centred(LABEL, x + 15.0, base + h / 2.0 - 2.0, &v.to_string());
            base += h;
        }
        let cx = x + 15.0;
        p.text(false, LABEL, cx - width(cat, LABEL) / 2.0, bottom - 9.0, cat);
        if !more.is_empty() {
            p.text(false, LABEL, cx - width(more, LABEL) / 2.0, bottom - 17.0, more);
        }
    }
    let title = "Share of all filings received during the year, by region";
    p.text(false, LABEL, x0 + 85.0 - width(title, LABEL) / 2.0, bottom - 26.0, title);
    // A short note well under the first column is no part of its label.
    p.text(false, LABEL, x0 + 4.0, bottom - 60.0, "Est.");
    for (s, name) in NAMES[..3].iter().enumerate() {
        p.bar(x0 + 70.0 * s as f64, bottom + 175.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, x0 + 70.0 * s as f64 + SWATCH + 3.0, bottom + 176.0, name);
    }
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    let labels: Vec<&str> = t[1..].iter().map(|r| r[0].as_str()).collect();
    assert_eq!(labels, ["Developed", "Developing (excluding least developed)", "Least"], "\n{md}");
    assert!(flat(&md).contains(title), "axis title kept as text:\n{md}");
    assert!(flat(&md).contains("Est."), "note kept as text:\n{md}");
}

#[test]
fn a_second_chart_level_with_the_first_keeps_both_apart() {
    let mut p = Page::default();
    chart(&mut p, 20.0, 715.0, &rows(), Legend::Row);
    // Unlabelled bars of the same thickness on the same rows, to the right.
    for k in 0..3 {
        p.bar(470.0, 715.0 - ROW_PITCH * k as f64, 60.0, ROW_H, GRAYS[0]);
    }
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "West"), ["West", "10", "20", "30", "40"], "\n{md}");
}

#[test]
fn a_legend_row_wider_than_the_bars_names_every_series() {
    let short = [("North", some([10, 10, 10, 10])), ("South", some([12, 8, 10, 10])), ("West", some([8, 12, 10, 10]))];
    let md = convert_chart(&short, Legend::Row);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0], ["", "Alpha", "Beta", "Gamma", "Delta"], "\n{md}");
}

#[test]
fn a_bar_with_two_segments_of_one_colour_keeps_the_chart_as_text() {
    let mut p = Page::default();
    let left = 180.0;
    for (r, (name, vals)) in ROWS.iter().enumerate() {
        let y = 715.0 - ROW_PITCH * r as f64;
        p.text(false, LABEL, left - 3.0 - width(name, LABEL), y + 3.5, name);
        let mut x = left;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * *v as f64 / 100.0;
            // South paints its third segment in the first series' colour.
            let gray = if r == 1 && s == 2 { GRAYS[0] } else { GRAYS[s] };
            p.bar(x, y, w, ROW_H, gray);
            p.centred(LABEL, x + w / 2.0, y + 3.5, &v.to_string());
            x += w;
        }
    }
    for (s, name) in NAMES.iter().enumerate() {
        p.bar(left + 70.0 * s as f64, 660.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, left + 70.0 * s as f64 + SWATCH + 3.0, 661.0, name);
    }
    let md = convert(&p);
    assert!(series_table(&md).is_none(), "one series twice in a bar:\n{md}");
}

#[test]
fn a_fill_laid_over_a_bar_keeps_the_chart_as_text() {
    let mut p = Page::default();
    chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    // A second segment painted over South's last one.
    p.bar(180.0 + PLOT_W * 0.6, 715.0 - ROW_PITCH, PLOT_W * 0.4, ROW_H, GRAYS[0]);
    let md = convert(&p);
    assert!(series_table(&md).is_none(), "overlapping segments:\n{md}");
}

/// A stacked chart drawn on a value axis with gridlines is read by the chart
/// composer (its labels kept as one block), not as a table.
#[test]
fn a_stacked_chart_on_a_value_axis_keeps_its_chart_text() {
    let mut p = Page::default();
    let full = [[0.40, 0.30, 0.25], [0.35, 0.35, 0.25], [0.30, 0.40, 0.25], [0.45, 0.25, 0.25], [0.50, 0.25, 0.20]];
    stacked_chart(&mut p, 40.0, 700.0, 520.0, 250.0, &full);
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert!(!tables.iter().any(|t| t.iter().flatten().any(|c| c == "Paper")), "the axis chart became a table:\n{md}");
    for label in ["Figure 3", "Paper", "40%", "2023"] {
        assert!(flat(&md).contains(label), "chart label {label:?} lost:\n{md}");
    }
}

/// Every segment painted twice (a fill, then the same rectangle again)
/// before its value is set on it.
#[test]
fn segments_painted_twice_read_once() {
    let mut p = Page::default();
    let left = 180.0;
    for (r, (name, vals)) in ROWS.iter().enumerate() {
        let y = 715.0 - ROW_PITCH * r as f64;
        p.text(false, LABEL, left - 3.0 - width(name, LABEL), y + 3.5, name);
        let mut x = left;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * *v as f64 / 100.0;
            p.bar(x, y, w, ROW_H, GRAYS[s]);
            p.bar(x, y, w, ROW_H, GRAYS[s]);
            p.centred(LABEL, x + w / 2.0, y + 3.5, &v.to_string());
            x += w;
        }
    }
    for (s, name) in NAMES.iter().enumerate() {
        p.bar(left + 70.0 * s as f64, 660.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, left + 70.0 * s as f64 + SWATCH + 3.0, 661.0, name);
    }
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "South"), ["South", "25", "25", "25", "25"], "\n{md}");
}

#[test]
fn legend_names_wrapped_onto_two_lines_read_whole() {
    let md = convert_chart(&rows(), Legend::Wrapped);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0], ["", "Alpha share", "Beta share", "Gamma share", "Delta share"], "\n{md}");
}

/// A note set just past a bar's end is no legend entry for that bar.
#[test]
fn a_note_after_a_bar_is_not_a_legend_entry() {
    let mut p = Page::default();
    chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    p.text(false, LABEL, 180.0 + PLOT_W + 3.0, 718.5, "(p)");
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "North"), ["North", "40", "30", "20", "10"], "\n{md}");
}

/// A title banner in the first series' colour just above the bars is not
/// one of them.
#[test]
fn a_title_banner_in_a_series_colour_is_not_a_bar() {
    let mut p = Page::default();
    p.bar(40.0, 735.0, 420.0, 25.0, GRAYS[0]);
    p.text(true, 8.5, 46.0, 744.0, "Figure 1. Shares by group");
    chart(&mut p, 40.0, 715.0, &rows(), Legend::Row);
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t.len(), 4, "header and three rows:\n{md}");
}
