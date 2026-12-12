//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! End-labelled bar charts with no value axis: every bar is one filled
//! rectangle grown from a common baseline, its value printed just past its
//! end. One series reads as a category-by-value table headed by the unit set
//! at the plot's corner; clustered bars (one bar per series in each category,
//! each series in the colour of its legend swatch) read as a category-by-
//! series table. All content is synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

pub(crate) const VALUE: f64 = 7.0;
pub(crate) const LABEL: f64 = 8.0;
pub(crate) const GRAYS: [f64; 4] = [0.15, 0.7, 0.4, 0.55];
/// A value starts this far past its bar's end (horizontal) or sits this far
/// over its column (vertical).
pub(crate) const END_GAP: f64 = 2.7;
pub(crate) const SWATCH: f64 = 10.0;
/// Pitch of a wrapped label's lines.
pub(crate) const LINE: f64 = 7.0;

/// One chart: categories (label lines, one value per series), series names
/// (empty for one unnamed series), and its geometry.
#[derive(Clone, Copy)]
pub(crate) struct Chart<'a> {
    pub cats: &'a [(&'a [&'a str], &'a [u32])],
    pub names: &'a [&'a str],
    pub unit: &'a str,
    /// Points per unit of value.
    pub scale: f64,
    pub thick: f64,
    /// Gap between the bars of one category, and between categories.
    pub inner: f64,
    pub outer: f64,
}

/// How the chart is drawn.
#[derive(Clone, Copy, Default)]
pub(crate) struct Look {
    /// `(category, series)` drawn without its value.
    pub missing: Option<(usize, usize)>,
    /// A number set in the gap between the first category's two bars.
    pub between: bool,
    /// A second number just past the first bar's value.
    pub double: bool,
    /// A heading line in the label column above the first category (bars),
    /// or a category label past the last cluster (columns), with no bar.
    pub header: bool,
    /// The first bar's value printed inside the bar.
    pub inside: bool,
    /// The first bar drawn half again as long as its value.
    pub skew: bool,
    /// The first value set this many points past its bar's end.
    pub far: Option<f64>,
    /// The last bar of the only series in another colour.
    pub recolour: bool,
    /// Leave the legend out.
    pub no_legend: bool,
    /// Leave the unit out.
    pub no_unit: bool,
    /// Tick labels and gridlines of a value axis along the plot.
    pub axis: bool,
    /// Every other bar starts this many points off the common baseline.
    pub jitter: f64,
    /// The unit's baseline this many points under the plot (default 3.5).
    pub unit_drop: Option<f64>,
    /// A single word under the plot's start, level with the unit.
    pub left_word: bool,
    /// The last this many categories drawn without values.
    pub bare: usize,
    /// `(category, points)`: the category's first bar drawn this much longer.
    pub stretch: Option<(usize, f64)>,
    /// `(category, series)` left undrawn, bar and value.
    pub drop_bar: Option<(usize, usize)>,
    /// `(category, points)`: the category's second bar set this much lower.
    pub nudge: Option<(usize, f64)>,
    /// Single words near the unit that are not it (see [`decoys`]).
    pub decoys: bool,
    /// A two-word note right under the plot's end, where a unit would be.
    pub note_close: bool,
    /// A second single word right under the unit.
    pub second_word: bool,
    /// The legend lists the series last to first, against the bars' order.
    pub legend_reversed: bool,
}

/// Words near a unit that are not it: horizontal bars get one beside the
/// last bar's end, one under the plot's start, and one far under its end;
/// columns get one over the columns, one far over the start, one far left
/// of it, and one left of the plot level with the columns.
fn decoys(p: &mut Page, horizontal: bool, left: f64, right: f64, low: f64, unit_y: f64) {
    if horizontal {
        p.text(false, VALUE, right - width("Total", VALUE), low + 3.5, "Total");
        p.text(false, VALUE, left + 2.0, unit_y, "Respondents");
        p.text(false, VALUE, right - width("Source", VALUE), unit_y - 30.0, "Source");
    } else {
        p.text(false, VALUE, left + 60.0, unit_y, "Note");
        p.text(false, VALUE, left - 4.0, unit_y + 30.0, "Share");
        p.text(false, VALUE, left - 60.0, unit_y, "Scale");
        p.text(false, VALUE, left - width("Axis", VALUE) - 2.0, low + 20.0, "Axis");
    }
}

pub(crate) fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// `1,546` style thousands.
pub(crate) fn money(v: u32) -> String {
    if v >= 1000 {
        format!("{},{:03}", v / 1000, v % 1000)
    } else {
        v.to_string()
    }
}

fn legend(p: &mut Page, c: &Chart, lx: f64, y: f64, pitch: f64, reversed: bool) {
    for (s, name) in c.names.iter().enumerate() {
        let at = if reversed { c.names.len() - 1 - s } else { s };
        let x = lx + pitch * at as f64;
        p.bar(x, y, SWATCH, SWATCH, GRAYS[s]);
        for (k, part) in name.split('/').enumerate() {
            p.text(false, VALUE, x + SWATCH + 2.6, y + 5.8 - LINE * k as f64, part);
        }
    }
}

/// Horizontal bars from a common left baseline, categories top-down with
/// their labels right-aligned left of the plot, values past the bar ends, the
/// unit under the plot's right end, the legend under the plot. Returns the
/// next free baseline.
pub(crate) fn hbars(p: &mut Page, c: &Chart, x0: f64, top: f64, look: Look) -> f64 {
    p.text(true, 9.0, x0, top, "Figure 13. Relationship to those you provide unpaid care for");
    let left = x0 + 90.0;
    let n = c.cats[0].1.len();
    let gh = n as f64 * c.thick + (n - 1) as f64 * c.inner;
    let mut y = top - 24.0;
    if look.header {
        p.text(true, LABEL, left - 3.7 - width("Group total", LABEL), y - 6.0, "Group total");
        y -= gh + c.outer;
    }
    let mut longest: f64 = 0.0;
    let mut bottom = y;
    for (k, (label, vals)) in c.cats.iter().enumerate() {
        let gc = y - gh / 2.0;
        for (i, line) in label.iter().enumerate() {
            let base = gc + (label.len() - 1) as f64 * LINE / 2.0 - 2.8 - LINE * i as f64;
            p.text(false, LABEL, left - 3.7 - width(line, LABEL), base, line);
        }
        for (s, v) in vals.iter().enumerate() {
            let first = k == 0 && s == 0;
            let mut by = y - (s + 1) as f64 * c.thick - s as f64 * c.inner;
            if look.nudge.is_some_and(|(nk, _)| nk == k && s == 1) {
                by -= look.nudge.map_or(0.0, |(_, d)| d);
            }
            let mut len = c.scale * *v as f64;
            if first && look.skew {
                len *= 1.5;
            }
            if look.stretch.is_some_and(|(sk, _)| sk == k && s == 0) {
                len += look.stretch.map_or(0.0, |(_, d)| d);
            }
            if look.drop_bar == Some((k, s)) {
                continue;
            }
            let x = left + if (k + s) % 2 == 1 { look.jitter } else { 0.0 };
            let gray = if look.recolour && k + 1 == c.cats.len() { 0.5 } else { GRAYS[s] };
            p.bar(x, by, len, c.thick, gray);
            let len = len + x - left;
            longest = longest.max(len);
            let base = by + c.thick / 2.0 - 2.5;
            let text = money(*v);
            if look.missing == Some((k, s)) || k + look.bare >= c.cats.len() {
            } else if first && look.inside {
                p.text(false, VALUE, left + len - 3.0 - width(&text, VALUE), base, &text);
            } else {
                let gap = if first { look.far.unwrap_or(END_GAP) } else { END_GAP };
                p.text(false, VALUE, left + len + gap, base, &text);
                if first && look.double {
                    p.text(false, VALUE, left + len + gap + width(&text, VALUE) + 6.0, base, "3");
                }
            }
            if first && look.between {
                let gap = if n > 1 { c.inner } else { c.outer };
                p.text(false, VALUE, left + len / 2.0, by - gap / 2.0 - 2.5, "12");
            }
            bottom = by;
        }
        y -= gh + c.outer;
    }
    let right = left + longest + 18.0;
    if look.axis {
        for i in 0..=4 {
            let x = left + (right - left) * i as f64 / 4.0;
            p.line(x, bottom - 2.0, x, top - 24.0);
            let tick = format!("{}", i * 25);
            p.text(false, VALUE, x - width(&tick, VALUE) / 2.0, bottom - 10.0, &tick);
        }
    }
    let drop = look.unit_drop.unwrap_or(3.5);
    if !look.no_unit {
        p.text(false, VALUE, right - width(c.unit, VALUE), bottom - drop, c.unit);
    }
    if look.left_word {
        p.text(false, VALUE, left + 2.0, bottom - drop, "Respondents");
    }
    if look.decoys {
        decoys(p, true, left, right, bottom, bottom - drop);
    }
    if look.second_word {
        p.text(false, VALUE, right - width("Share", VALUE), bottom - drop - 7.0, "Share");
    }
    if look.note_close {
        p.text(false, VALUE, right - width("Source: survey", VALUE), bottom - drop, "Source: survey");
    }
    let mut y = bottom - 26.0;
    if !c.names.is_empty() && !look.no_legend {
        legend(p, c, left - 10.0, y, 65.0, look.legend_reversed);
        y -= 20.0;
    }
    p.text(false, 8.0, x0, y, "Note: Among adults who provided unpaid care. Key identifies bars in order from top to bottom.");
    y - 30.0
}

/// Vertical columns from a common baseline, categories left to right with
/// their labels under the plot, values over the columns, the unit over the
/// plot's left end, the legend under the labels. Returns the next free
/// baseline.
pub(crate) fn vbars(p: &mut Page, c: &Chart, x0: f64, top: f64, look: Look) -> f64 {
    p.text(true, 9.0, x0, top, "Figure 6. Categories of self-reported main financial challenges");
    let left = x0 + 30.0;
    let bottom = top - 150.0;
    // The unit sits over the plot's start, just above the tallest value.
    let tallest = c.cats.iter().flat_map(|(_, v)| v.iter()).copied().max().unwrap_or(0) as f64;
    let unit_y = bottom + c.scale * tallest + END_GAP + 10.0;
    if !look.no_unit {
        p.text(false, VALUE, left - 4.0, unit_y, c.unit);
    }
    if look.decoys {
        decoys(p, false, left, 0.0, bottom, unit_y);
    }
    let n = c.cats[0].1.len();
    let gw = n as f64 * c.thick + (n - 1) as f64 * c.inner;
    let mut x = left + 8.0;
    for (k, (label, vals)) in c.cats.iter().enumerate() {
        for (s, v) in vals.iter().enumerate() {
            let first = k == 0 && s == 0;
            let bx = x + s as f64 * (c.thick + c.inner);
            let mut h = c.scale * *v as f64;
            if first && look.skew {
                h *= 1.5;
            }
            p.bar(bx, bottom, c.thick, h, GRAYS[s]);
            let text = money(*v);
            if look.missing == Some((k, s)) || k + look.bare >= c.cats.len() {
            } else if first && look.inside {
                p.centred(VALUE, bx + c.thick / 2.0, bottom + h - 8.0, &text);
            } else {
                p.centred(VALUE, bx + c.thick / 2.0, bottom + h + look.far.filter(|_| first).unwrap_or(END_GAP) + 1.0, &text);
            }
        }
        for (i, line) in label.iter().enumerate() {
            p.centred(LABEL, x + gw / 2.0, bottom - 11.6 - LINE * i as f64, line);
        }
        x += gw + c.outer;
    }
    if look.header {
        p.centred(LABEL, x + gw / 2.0, bottom - 11.6, "Other");
    }
    let mut y = bottom - 36.0;
    if !c.names.is_empty() && !look.no_legend {
        legend(p, c, left + 90.0, y, 45.0, look.legend_reversed);
        y -= 20.0;
    }
    p.text(false, 8.0, x0, y, "Note: Among respondents. Key identifies bars in order from left to right.");
    y - 30.0
}

/// Figure 13 style: one series, a wrapped first label.
pub(crate) const CARE: Chart = Chart {
    cats: &[
        (&["Parent, or spouse's", "or partner's parent"], &[61]),
        (&["Another relative"], &[26]),
        (&["Friend or neighbor"], &[17]),
        (&["Spouse or partner"], &[14]),
        (&["Adult child"], &[14]),
    ],
    names: &[],
    unit: "Percent",
    scale: 1.775,
    thick: 11.9,
    inner: 0.0,
    outer: 9.3,
};

/// Figure 11 style: two series clustered per category.
pub(crate) const PAYMENTS: Chart = Chart {
    cats: &[
        (&["Renters, use 20", "or more hours"], &[1100, 1546]),
        (&["Renters, any", "paid childcare"], &[668, 1370]),
        (&["Homeowners, use", "20 or more hours"], &[1460, 2100]),
        (&["Homeowners, any", "paid childcare"], &[1060, 2016]),
    ],
    names: &["Median childcare/payment", "Median housing/payment"],
    unit: "Dollars",
    scale: 0.0446,
    thick: 7.0,
    inner: 3.8,
    outer: 11.0,
};

/// Figure 6 style: four series of columns named by year.
pub(crate) const CHALLENGES: Chart = Chart {
    cats: &[
        (&["Inflation", "and prices"], &[8, 33, 35, 37]),
        (&["Basic living", "expenses"], &[11, 22, 21, 22]),
        (&["Housing"], &[7, 10, 12, 13]),
        (&["Employment"], &[10, 9, 9, 8]),
        (&["None"], &[53, 28, 31, 29]),
    ],
    names: &["2016", "2022", "2023", "2024"],
    unit: "Percent",
    scale: 1.966,
    thick: 11.5,
    inner: 1.3,
    outer: 14.0,
};

pub(crate) fn page(c: &Chart, horizontal: bool, look: Look) -> Page {
    let mut p = Page::default();
    let y = p.para(40.0, 740.0, 520.0, PARAS[0]);
    let y = if horizontal { hbars(&mut p, c, 40.0, y, look) } else { vbars(&mut p, c, 40.0, y, look) };
    p.para(40.0, y, 520.0, PARAS[1]);
    p
}

/// The rows a converted chart must give: the unit (one series) or the
/// series names over the categories, `blank` left empty.
pub(crate) fn expected(c: &Chart, unit: &str, blank: Option<(usize, usize)>) -> Vec<Vec<String>> {
    let head: Vec<String> = if c.names.is_empty() { vec![unit.to_string()] } else { c.names.iter().map(|n| n.replace('/', " ")).collect() };
    let mut rows = vec![std::iter::once(String::new()).chain(head).collect::<Vec<_>>()];
    for (k, (label, vals)) in c.cats.iter().enumerate() {
        let cells = vals.iter().enumerate().map(|(s, v)| if blank == Some((k, s)) { String::new() } else { money(*v) });
        rows.push(std::iter::once(label.join(" ")).chain(cells).collect());
    }
    rows
}

#[test]
fn a_single_series_of_end_labelled_bars_becomes_a_table_headed_by_its_unit() {
    let md = convert(&page(&CARE, true, Look::default()));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&CARE, "Percent", None), "\n{md}");
    let (title, table, note) = (md.find("Figure 13.").expect("title"), md.find("| Parent").expect("table"), md.find("Note: Among").expect("note"));
    assert!(title < table && table < note, "order title, table, note:\n{md}");
    assert_eq!(count_occurrences(&md, "Percent"), 1, "the unit heads the column and is not repeated:\n{md}");
    let text = flat(&md);
    for para in &PARAS[..2] {
        assert!(text.contains(&para.split_whitespace().collect::<Vec<_>>().join(" ")), "paragraph split:\n{md}");
    }
}

#[test]
fn a_single_series_without_a_unit_has_an_empty_value_header() {
    let md = convert(&page(&CARE, true, Look { no_unit: true, ..Look::default() }));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&CARE, "", None), "\n{md}");
}

#[test]
fn clustered_horizontal_bars_become_a_category_by_series_table() {
    let md = convert(&page(&PAYMENTS, true, Look::default()));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&PAYMENTS, "", None), "\n{md}");
    assert!(flat(&md).contains("Dollars"), "the unit stays as text:\n{md}");
}

#[test]
fn clustered_columns_named_by_year_become_a_category_by_series_table() {
    let md = convert(&page(&CHALLENGES, false, Look::default()));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&CHALLENGES, "", None), "\n{md}");
}

#[test]
fn a_clustered_bar_without_its_value_leaves_its_cell_empty() {
    let look = Look { missing: Some((2, 1)), ..Look::default() };
    let md = convert(&page(&PAYMENTS, true, look));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&PAYMENTS, "", Some((2, 1))), "values must not shift:\n{md}");
}

#[test]
fn a_column_without_its_value_leaves_its_cell_empty() {
    let look = Look { missing: Some((1, 2)), ..Look::default() };
    let md = convert(&page(&CHALLENGES, false, look));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&CHALLENGES, "", Some((1, 2))), "values must not shift:\n{md}");
}

/// The chart in the right column of a two-column page: the prose on the left
/// stays whole and in order.
#[test]
fn an_end_labelled_chart_beside_prose_leaves_the_prose_whole() {
    let mut p = Page::default();
    let mut y = 700.0;
    for para in PARAS {
        y = p.para(40.0, y, 170.0, para);
    }
    hbars(&mut p, &CARE, 270.0, 700.0, Look::default());
    let md = convert(&p);
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    assert_eq!(tables[0], expected(&CARE, "Percent", None), "\n{md}");
    let text = flat(&md);
    for para in PARAS {
        assert!(text.contains(&para.split_whitespace().collect::<Vec<_>>().join(" ")), "paragraph split:\n{md}");
    }
}
