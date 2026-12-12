//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Labelled stacked bar charts with no value axis: every bar is split into
//! filled segments, each segment painted in the colour of one legend swatch
//! and carrying its value inside; the category labels sit beside (horizontal
//! bars) or under (vertical bars) each bar. Such a chart is a table of
//! category by series, and reads as one. All content is synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

const LABEL: f64 = 6.0;
const ROW_H: f64 = 11.5;
const ROW_PITCH: f64 = 15.5;
const PLOT_W: f64 = 270.0;
const SWATCH: f64 = 7.0;
const GRAYS: [f64; 4] = [0.15, 0.7, 0.4, 0.55];
const SERIES: [&str; 4] = ["Daily", "Several days per week", "Several days per month", "Once a month or less"];
const ROWS: [(&str, [u32; 4]); 5] = [
    ("Parent, or spouse's or partner's parent", [31, 31, 28, 10]),
    ("Spouse or partner", [64, 16, 12, 8]),
    ("Adult child", [43, 23, 20, 14]),
    ("Another relative", [24, 29, 32, 14]),
    ("Friend or neighbor", [20, 29, 38, 13]),
];
const TITLE: &str = "Figure 14. Frequency of unpaid care (by recipient)";
const NOTE: &str = "Note: Among adults who provided unpaid care. Key identifies bars in order from left to right.";

/// How a horizontal stacked chart is drawn.
#[derive(Clone, Copy)]
struct Look {
    /// Segments too narrow to carry their label: `(row, series)`.
    unlabelled: Option<(usize, usize)>,
    /// Print each bar's total just past its end.
    totals: bool,
    /// Draw the legend.
    legend: bool,
    /// Legend swatch of the last series in a colour no segment uses.
    stray_swatch: bool,
    /// Drop the category label of this row.
    unnamed_row: Option<usize>,
    /// Print the values at all.
    values: bool,
}

const PLAIN: Look =
    Look { unlabelled: None, totals: false, legend: true, stray_swatch: false, unnamed_row: None, values: true };

/// Helvetica advance of `s` at `size` (labels are right-aligned exactly).
fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// SHED-style horizontal stacked bars: title, category labels right-aligned
/// left of the plot, values centred in the segments, a `Percent` unit under
/// the plot's right end, a legend row, a note. Returns the next free baseline.
fn hbars(p: &mut Page, x0: f64, top: f64, look: Look) -> f64 {
    p.text(true, 8.5, x0, top, TITLE);
    let left = x0 + 140.0;
    let mut y = top - 24.0;
    for (r, (name, vals)) in ROWS.iter().enumerate() {
        if look.unnamed_row != Some(r) {
            p.text(false, LABEL, left - 3.0 - width(name, LABEL), y + 3.5, name);
        }
        let mut x = left;
        for (s, v) in vals.iter().enumerate() {
            let w = PLOT_W * *v as f64 / 100.0;
            p.bar(x, y, w, ROW_H, GRAYS[s]);
            if look.values && look.unlabelled != Some((r, s)) {
                p.centred(LABEL, x + w / 2.0, y + 3.5, &v.to_string());
            }
            x += w;
        }
        if look.totals {
            p.text(false, LABEL, x + 3.0, y + 3.5, &vals.iter().sum::<u32>().to_string());
        }
        y -= ROW_PITCH;
    }
    p.text(false, LABEL, left + PLOT_W - width("Percent", LABEL), y + ROW_PITCH - 8.0, "Percent");
    y -= 8.0;
    if look.legend {
        let mut lx = left - 60.0;
        for (s, name) in SERIES.iter().enumerate() {
            let gray = if look.stray_swatch && s == 3 { 0.85 } else { GRAYS[s] };
            p.bar(lx, y, SWATCH, SWATCH, gray);
            p.text(false, LABEL, lx + SWATCH + 3.0, y + 1.0, name);
            lx += 75.0;
        }
    }
    y -= 20.0;
    p.text(false, 8.0, x0, y, NOTE);
    y - 30.0
}

fn page(look: Look) -> Page {
    let mut p = Page::default();
    let y = p.para(40.0, 740.0, 520.0, PARAS[0]);
    let y = hbars(&mut p, 40.0, y, look);
    p.para(40.0, y, 520.0, PARAS[1]);
    p
}

/// A table headed by the legend's series names, if the chart became one.
fn series_table(md: &str) -> Option<Vec<Vec<String>>> {
    parse_gfm_tables(md).into_iter().find(|t| t.iter().flatten().any(|c| SERIES.contains(&c.as_str())))
}

fn expected_rows(blank: Option<(usize, usize)>) -> Vec<Vec<String>> {
    let mut rows = vec![std::iter::once(String::new()).chain(SERIES.iter().map(|s| s.to_string())).collect::<Vec<_>>()];
    for (r, (name, vals)) in ROWS.iter().enumerate() {
        let cells = vals
            .iter()
            .enumerate()
            .map(|(s, v)| if blank == Some((r, s)) { String::new() } else { v.to_string() });
        rows.push(std::iter::once(name.to_string()).chain(cells).collect());
    }
    rows
}

#[test]
fn a_labelled_horizontal_stacked_bar_chart_becomes_a_table() {
    let md = convert(&page(PLAIN));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected_rows(None), "\n{md}");
    // Title above, unit and note below, prose untouched.
    let (title, table) = (md.find("Figure 14.").expect("title"), md.find("| Parent").expect("table"));
    let (unit, note) = (md.find("Percent").expect("unit"), md.find("Note: Among").expect("note"));
    assert!(title < table && table < unit && unit < note, "order title, table, unit, note:\n{md}");
    let text = flat(&md);
    for para in &PARAS[..2] {
        assert!(text.contains(&para.split_whitespace().collect::<Vec<_>>().join(" ")), "paragraph split:\n{md}");
    }
}

#[test]
fn a_segment_too_narrow_for_its_label_leaves_its_cell_empty() {
    let look = Look { unlabelled: Some((1, 1)), ..PLAIN };
    let md = convert(&page(look));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected_rows(Some((1, 1))), "values must not shift left:\n{md}");
}

#[test]
fn a_value_outside_every_segment_keeps_the_chart_as_text() {
    let md = convert(&page(Look { totals: true, ..PLAIN }));
    assert!(series_table(&md).is_none(), "a bar total maps to no series:\n{md}");
    assert!(flat(&md).contains("Spouse or partner"), "{md}");
}

#[test]
fn bars_without_a_legend_keep_the_chart_as_text() {
    let md = convert(&page(Look { legend: false, ..PLAIN }));
    assert!(series_table(&md).is_none(), "no legend, no series names:\n{md}");
}

#[test]
fn a_segment_colour_missing_from_the_legend_keeps_the_chart_as_text() {
    let md = convert(&page(Look { stray_swatch: true, ..PLAIN }));
    assert!(series_table(&md).is_none(), "a segment maps to no series:\n{md}");
}

#[test]
fn a_bar_without_a_category_label_keeps_the_chart_as_text() {
    let md = convert(&page(Look { unnamed_row: Some(2), ..PLAIN }));
    assert!(series_table(&md).is_none(), "a row maps to no category:\n{md}");
}

#[test]
fn unlabelled_bars_keep_the_chart_as_text() {
    let md = convert(&page(Look { values: false, ..PLAIN }));
    assert!(series_table(&md).is_none(), "no values, nothing to tabulate:\n{md}");
}

/// Axis-less stacked columns: categories under the columns, values inside.
fn columns(p: &mut Page, x0: f64, top: f64) {
    p.text(true, 8.5, x0, top, "Figure 3. Share of filings by channel");
    let mut lx = x0;
    for (s, name) in SERIES[..3].iter().enumerate() {
        p.bar(lx, top - 20.0, SWATCH, SWATCH, GRAYS[s]);
        p.text(false, LABEL, lx + SWATCH + 3.0, top - 19.0, name);
        lx += 90.0;
    }
    let bottom = top - 200.0;
    for (k, (cat, vals)) in [("North", [40u32, 35, 25]), ("South", [50, 30, 20]), ("West", [20, 45, 35])].iter().enumerate() {
        let x = x0 + 40.0 + 70.0 * k as f64;
        let mut base = bottom;
        for (s, v) in vals.iter().enumerate() {
            let h = 1.6 * *v as f64;
            p.bar(x, base, 30.0, h, GRAYS[s]);
            p.centred(LABEL, x + 15.0, base + h / 2.0 - 2.0, &v.to_string());
            base += h;
        }
        p.centred(LABEL, x + 15.0, bottom - 9.0, cat);
    }
}

#[test]
fn labelled_vertical_stacked_columns_become_a_table() {
    let mut p = Page::default();
    let y = p.para(40.0, 740.0, 520.0, PARAS[0]);
    columns(&mut p, 40.0, y);
    p.para(40.0, y - 240.0, 520.0, PARAS[1]);
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    let want: Vec<Vec<&str>> = vec![
        vec!["", "Daily", "Several days per week", "Several days per month"],
        vec!["North", "40", "35", "25"],
        vec!["South", "50", "30", "20"],
        vec!["West", "20", "45", "35"],
    ];
    assert_eq!(tables[0], want, "\n{md}");
}

/// The chart in the right column of a two-column page: the prose on the left
/// stays whole and in order.
#[test]
fn a_bar_chart_beside_prose_becomes_a_table_and_leaves_the_prose_whole() {
    let mut p = Page::default();
    p.text(true, 20.0, 40.0, 740.0, "Care Work");
    let mut y = 700.0;
    for para in PARAS {
        y = p.para(40.0, y, 120.0, para);
    }
    hbars(&mut p, 180.0, 700.0, PLAIN);
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected_rows(None), "\n{md}");
    let text = flat(&md);
    for para in PARAS {
        assert!(text.contains(&para.split_whitespace().collect::<Vec<_>>().join(" ")), "paragraph split:\n{md}");
    }
}
