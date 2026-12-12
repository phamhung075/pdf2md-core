//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labelled stacked bar charts next to text that must stay out of the table:
//! a total printed over each column, a number or a note set close under a
//! legend name, a lowered (subscript) digit in a legend name, a word printed
//! inside a bar, and bars painted a few points over each other. All content
//! is synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

const LABEL: f64 = 6.0;
const ROW_H: f64 = 11.5;
const ROW_PITCH: f64 = 15.5;
const PLOT_W: f64 = 270.0;
const SWATCH: f64 = 7.0;
const GRAYS: [f64; 4] = [0.15, 0.7, 0.4, 0.55];
const NAMES: [&str; 4] = ["Alpha", "Beta", "Gamma", "Delta"];
const ROWS: [(&str, [u32; 4]); 3] = [("North", [40, 30, 20, 10]), ("South", [25, 25, 25, 25]), ("West", [10, 20, 30, 40])];
/// Left edge of the plot of [`chart`].
const LEFT: f64 = 180.0;
/// Top bar's baseline in [`chart`].
const TOP: f64 = 715.0;
/// Pitch of the legend entries along their row.
const LEGEND_PITCH: f64 = 70.0;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// Horizontal stacked bars, rows top-down, each moved up by its `lift`
/// (points), and a legend row under them whose names are drawn by `name`.
/// Returns the legend's name baseline.
fn chart(p: &mut Page, lift: [f64; 3], name: impl Fn(&mut Page, usize, f64, f64)) -> f64 {
    p.text(true, 8.5, 40.0, 740.0, "Figure 1. Shares by group");
    let mut y = TOP;
    for (r, (label, vals)) in ROWS.iter().enumerate() {
        let by = y + lift[r];
        p.text(false, LABEL, LEFT - 3.0 - width(label, LABEL), by + 3.5, label);
        let mut x = LEFT;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * *v as f64 / 100.0;
            p.bar(x, by, w, ROW_H, GRAYS[s]);
            p.centred(LABEL, x + w / 2.0, by + 3.5, &v.to_string());
            x += w;
        }
        y -= ROW_PITCH;
    }
    let ly = y - 4.0;
    for s in 0..NAMES.len() {
        let lx = LEFT + LEGEND_PITCH * s as f64;
        p.bar(lx, ly, SWATCH, SWATCH, GRAYS[s]);
        name(p, s, lx + SWATCH + 3.0, ly + 1.0);
    }
    ly + 1.0
}

fn plain_name(p: &mut Page, s: usize, x: f64, y: f64) {
    p.text(false, LABEL, x, y, NAMES[s]);
}

/// The table headed by the series names.
fn series_table(md: &str) -> Option<Vec<Vec<String>>> {
    parse_gfm_tables(md).into_iter().find(|t| t[0].iter().any(|c| NAMES.iter().any(|n| c.starts_with(n)) || c.starts_with("CO")))
}

fn row(t: &[Vec<String>], label: &str) -> Vec<String> {
    t.iter().find(|r| r[0] == label).cloned().unwrap_or_default()
}

/// Axis-less stacked columns with each column's total printed just over it.
#[test]
fn a_total_over_each_column_keeps_the_chart_as_text() {
    let build = |totals: bool| {
        let mut p = Page::default();
        p.text(true, 8.5, 40.0, 740.0, "Figure 3. Share of filings by channel");
        for (s, name) in NAMES[..3].iter().enumerate() {
            p.bar(40.0 + 90.0 * s as f64, 720.0, SWATCH, SWATCH, GRAYS[s]);
            p.text(false, LABEL, 40.0 + 90.0 * s as f64 + SWATCH + 3.0, 721.0, name);
        }
        let bottom = 520.0;
        for (k, (cat, vals)) in [("East", [40u32, 35, 25]), ("Coast", [50, 30, 30]), ("Inland", [20, 45, 35])].iter().enumerate() {
            let x = 80.0 + 70.0 * k as f64;
            let mut base = bottom;
            for (s, v) in vals.iter().enumerate() {
                let h = 1.6 * *v as f64;
                p.bar(x, base, 30.0, h, GRAYS[s]);
                p.centred(LABEL, x + 15.0, base + h / 2.0 - 2.0, &v.to_string());
                base += h;
            }
            if totals {
                p.centred(LABEL, x + 15.0, base + 3.0, &vals.iter().sum::<u32>().to_string());
            }
            p.centred(LABEL, x + 15.0, bottom - 9.0, cat);
        }
        convert(&p)
    };
    // The same chart without totals reads as a table (the guard is what
    // refuses it).
    let md = build(false);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "Coast"), ["Coast", "50", "30", "30"], "\n{md}");
    let md = build(true);
    assert!(series_table(&md).is_none(), "a column total maps to no series:\n{md}");
    assert!(flat(&md).contains("110"), "the total stays in the text:\n{md}");
}

/// A legend set tight over the bars: the value under a legend name is a
/// value, not the name's next line.
#[test]
fn a_number_under_a_legend_name_is_not_part_of_it() {
    let mut p = Page::default();
    // No legend under the plot: its swatches carry no names.
    chart(&mut p, [0.0; 3], |_, _, _, _| {});
    // Over the plot, the legend row, its first name starting where North's
    // first value starts, just under 1.5 em above it.
    let value_x0 = LEFT + PLOT_W * 0.2 - width("40", LABEL) / 2.0;
    let name_y = TOP + 3.5 + 8.8;
    for (s, name) in NAMES.iter().enumerate() {
        let x = value_x0 + LEGEND_PITCH * s as f64;
        p.bar(x - SWATCH - 3.0, name_y - 1.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, x, name_y, name);
    }
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "North"), ["North", "40", "30", "20", "10"], "\n{md}");
    assert_eq!(t[0], ["", "Alpha", "Beta", "Gamma", "Delta"], "a value joined a legend name:\n{md}");
}

/// A note set two to four em under the legend, aligned with its first name,
/// is not that name's next line.
#[test]
fn a_note_under_the_legend_is_not_a_legend_name() {
    for drop in [13.0, 18.0, 23.0] {
        let mut p = Page::default();
        let ny = chart(&mut p, [0.0; 3], plain_name);
        p.text(false, LABEL, LEFT + SWATCH + 3.0, ny - drop, "Source: survey");
        let md = convert(&p);
        let t = series_table(&md).unwrap_or_else(|| panic!("no table (note {drop} pt under):\n{md}"));
        assert_eq!(t[0], ["", "Alpha", "Beta", "Gamma", "Delta"], "note {drop} pt under:\n{md}");
        assert!(flat(&md).contains("Source: survey"), "{md}");
    }
}

/// A lowered digit after a legend name is a subscript (`CO₂`), never a
/// raised footnote marker.
#[test]
fn a_subscript_in_a_legend_name_is_not_a_footnote_marker() {
    let mut p = Page::default();
    chart(&mut p, [0.0; 3], |p, s, x, y| {
        p.runs(x, y, &[(LABEL, 0.0, "CO"), (4.0, -2.4, &(s + 1).to_string()), (LABEL, 0.0, " share")]);
    });
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(t[0][1], "CO$_{1}$ share", "\n{md}");
    assert_eq!(t[0][4], "CO$_{4}$ share", "\n{md}");
}

/// A word printed inside a bar, near its start, is no part of the bar's
/// category label.
#[test]
fn a_word_inside_a_bar_is_not_its_label() {
    let mut p = Page::default();
    chart(&mut p, [0.0; 3], plain_name);
    p.text(false, LABEL, LEFT + 2.0, TOP + 3.5, "est");
    let md = convert(&p);
    let t = series_table(&md).unwrap_or_else(|| panic!("no table:\n{md}"));
    assert_eq!(row(&t, "North"), ["North", "40", "30", "20", "10"], "\n{md}");
    assert!(flat(&md).contains("est"), "{md}");
}

/// Bars painted a few points over each other crosswise are not a chart this
/// reading places; their values could land in the other bar.
#[test]
fn bars_painted_over_each_other_keep_the_chart_as_text() {
    // Control: as drawn, the chart reads.
    let mut p = Page::default();
    chart(&mut p, [0.0; 3], plain_name);
    let md = convert(&p);
    assert!(series_table(&md).is_some(), "control:\n{md}");
    for overlap in [2.0, 3.0, 4.0] {
        let mut p = Page::default();
        // South lifted so its top runs `overlap` points into North.
        chart(&mut p, [0.0, ROW_PITCH - ROW_H + overlap, 0.0], plain_name);
        let md = convert(&p);
        assert!(series_table(&md).is_none(), "bars {overlap} pt over each other:\n{md}");
    }
}
