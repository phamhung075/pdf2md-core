//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic builder for a *row-ruled* statistical table in the style of
//! financial-stability reports: a filled title bar, a header band of shaded
//! cells whose labels wrap over one to three lines and are centred vertically,
//! a thin full-width rule under every body row, a blank spacer row, a section
//! label, indented sub-rows, raised footnote markers on labels, and a boxed
//! note block below. All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

/// Body font size.
const SIZE: f64 = 8.0;
/// Footnote-marker font size.
const MARK_SIZE: f64 = 6.0;
/// A footnote marker's baseline sits this far above the label's.
const MARK_RISE: f64 = 3.25;
/// Shaded header cells: column boundaries of the table frame.
const COL_EDGES: [f64; 5] = [90.0, 245.6, 337.4, 429.2, 521.0];
/// Thin row rules run between these x positions.
const RULE_X: (f64, f64) = (90.5, 520.5);
/// Left edge of a body label, and of an indented sub-row label.
const LABEL_X: f64 = 97.0;
const INDENT_X: f64 = 104.0;
/// Right edge each value column's text runs to, *including* the trailing space
/// the producer draws after every value.
const VALUE_RIGHT: [f64; 3] = [302.6, 392.7, 482.0];
/// Top of the title bar, the rule under it, and the rule under the header band.
const TITLE_BAR_TOP: f64 = 702.0;
const HEADER_TOP_RULE: f64 = 682.5;
const HEADER_BOTTOM_RULE: f64 = 646.1;
/// Vertical centre of the header band and the leading of a wrapped header label.
const HEADER_CENTRE: f64 = 660.0;
const HEADER_LEADING: f64 = 10.0;
/// Baseline of the first body row, the row pitch, and the gap from a row's
/// baseline down to the rule under it.
const FIRST_ROW_Y: f64 = 636.15;
const ROW_PITCH: f64 = 13.97;
const RULE_BELOW_BASELINE: f64 = 4.0;
/// Baseline of the first note line below the table, and the note leading.
const NOTE_GAP: f64 = 18.0;
const NOTE_LEADING: f64 = 9.0;

/// One body row of the synthetic table.
#[derive(Clone)]
pub(super) enum Row {
    /// Label, footnote marker, indent, values (`None` = empty cell), whether
    /// every value carries the producer's trailing space.
    Data { label: &'static str, mark: Option<&'static str>, indent: bool, values: [Option<&'static str>; 3], trailing_space: bool },
    /// A band with no text (spacer row).
    Spacer,
    /// A label-only row (section label).
    Section(&'static str),
    /// A band whose label lines are centred in one value column (a mid-table
    /// sub-header such as "Outstanding" over "(billions of units)").
    SubHeader { col: usize, lines: [&'static str; 2] },
}

/// Exact Helvetica advance of an ASCII string at `size`.
fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn rule(y: f64) -> String {
    format!("0 g 0.5 w {:.2} {y:.2} m {:.2} {y:.2} l S\n", RULE_X.0, RULE_X.1)
}

/// Centre x of column `c`'s frame.
fn col_centre(c: usize) -> f64 {
    0.5 * (COL_EDGES[c] + COL_EDGES[c + 1])
}

/// Draw a label centred in column `c` with its baseline at `y`.
fn centred(out: &mut String, c: usize, y: f64, s: &str) {
    out.push_str(&text("F1", SIZE, col_centre(c) - 0.5 * width(s, SIZE), y, s));
}

/// The header band: column `c`'s label lines, centred both ways.
pub(super) fn header_band(out: &mut String, header: &[Vec<&str>]) {
    for (c, cell) in header.iter().enumerate() {
        out.push_str(&format!(
            "0.9 g {:.2} {:.2} {:.2} {:.2} re f\n",
            COL_EDGES[c] + 0.05,
            HEADER_BOTTOM_RULE,
            COL_EDGES[c + 1] - COL_EDGES[c] - 0.1,
            HEADER_TOP_RULE - HEADER_BOTTOM_RULE
        ));
        let n = cell.len() as f64;
        for (k, line) in cell.iter().enumerate() {
            let y = HEADER_CENTRE + 0.5 * HEADER_LEADING * (n - 1.0) - HEADER_LEADING * k as f64;
            centred(out, c, y, line);
        }
    }
}

/// One body row at baseline `y`.
fn body_row(out: &mut String, row: &Row, y: f64) {
    match row {
        Row::Data { label, mark, indent, values, trailing_space } => {
            let x = if *indent { INDENT_X } else { LABEL_X };
            out.push_str(&text("F1", SIZE, x, y, label));
            if let Some(m) = mark {
                out.push_str(&text("F1", MARK_SIZE, x + width(label, SIZE), y + MARK_RISE, m));
            }
            for (c, v) in values.iter().enumerate() {
                let Some(v) = v else { continue };
                if *trailing_space {
                    let s = format!("{v} ");
                    out.push_str(&text("F1", SIZE, VALUE_RIGHT[c] - width(&s, SIZE), y, &s));
                } else {
                    // Drawn as two runs with no trailing space ("2." then "7").
                    let right = VALUE_RIGHT[c] - width(" ", SIZE);
                    let (head, tail) = v.split_at(v.len() - 1);
                    let x0 = right - width(v, SIZE);
                    out.push_str(&text("F1", SIZE, x0, y, head));
                    out.push_str(&text("F1", SIZE, x0 + width(head, SIZE), y, tail));
                }
            }
        }
        Row::Spacer => {}
        Row::Section(label) => out.push_str(&text("F1", SIZE, LABEL_X, y, label)),
        Row::SubHeader { col, lines } => {
            centred(out, *col, y + 0.5 * HEADER_LEADING, lines[0]);
            centred(out, *col, y - 0.5 * HEADER_LEADING, lines[1]);
        }
    }
}

/// Content stream of one page: title bar, header band, ruled body, notes box.
pub(super) fn ruled_table_page(title: &str, header: &[Vec<&str>], rows: &[Row]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "0 0.35 0.6 rg {:.2} {:.2} {:.2} {:.2} re f\n",
        COL_EDGES[0],
        HEADER_TOP_RULE - 1.4,
        COL_EDGES[4] - COL_EDGES[0],
        TITLE_BAR_TOP - HEADER_TOP_RULE + 1.4
    ));
    out.push_str(&format!("1 g BT /F2 9 Tf 1 0 0 1 96 689.3 Tm ({}) Tj ET\n", pdf_string(title)));
    out.push_str(&rule(HEADER_TOP_RULE));
    header_band(&mut out, header);
    out.push_str("0 g\n");
    out.push_str(&rule(HEADER_BOTTOM_RULE));
    let mut y = FIRST_ROW_Y;
    for row in rows {
        // A sub-header band is two lines tall: it takes two row pitches.
        let band = if matches!(row, Row::SubHeader { .. }) { 2.0 } else { 1.0 };
        let base = y - 0.5 * (band - 1.0) * ROW_PITCH;
        body_row(&mut out, row, base);
        y -= band * ROW_PITCH;
        out.push_str(&rule(y + ROW_PITCH - RULE_BELOW_BASELINE));
    }
    // The producer strokes the bottom rule twice (a heavier close).
    let bottom = y + ROW_PITCH - RULE_BELOW_BASELINE;
    out.push_str(&rule(bottom));
    let mut ny = bottom - NOTE_GAP;
    for note in [
        "Note: The figures are synthetic placeholder values drawn for a layout test of the table engine.",
        "1 The placeholder loan line counts only the sample pool and excludes every other synthetic item.",
        "2 The placeholder property change is measured over a synthetic period with made-up index values.",
        "Source: Synthetic data generator, placeholder release, sample edition for automated tests only.",
    ] {
        out.push_str(&text("F1", SIZE, LABEL_X, ny, note));
        ny -= NOTE_LEADING;
    }
    // The whole table and its notes sit in one box whose bottom edge spans the
    // frame like the row rules do.
    out.push_str(&format!("0 g 0.5 w {:.2} {ny:.2} m {:.2} {ny:.2} l S\n", COL_EDGES[0], COL_EDGES[4]));
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// The defect shape: a Size-of-selected-markets table.
pub(super) fn asset_rows() -> Vec<Row> {
    let d = |label, mark, indent, values, trailing_space| Row::Data { label, mark, indent, values, trailing_space };
    vec![
        d("Alpha holdings", None, false, [Some("51,234"), Some("12.5"), Some("7.7")], true),
        d("Beta receivables", None, false, [Some("48,765"), Some("5.0"), Some("6.4")], true),
        d("Gamma notes", None, false, [Some("20,901"), Some("-9.8"), Some("5.8")], true),
        d("Delta corporate bonds", None, false, [Some("6,820"), Some("6.2"), Some("7.9")], true),
        d("Epsilon loans", Some("1"), false, [Some("1,392"), Some("-.1"), Some("12.4")], true),
        Row::Spacer,
        Row::Section("Price change (real)"),
        d("Commercial property", Some("2"), true, [None, Some("-2.0"), Some("3.0")], true),
        d("Residential property", Some("3"), true, [None, Some("1.7"), Some("2.7")], false),
    ]
}

fn asset_header() -> Vec<Vec<&'static str>> {
    vec![
        vec!["Item"],
        vec!["Holdings", "(billions of units)"],
        vec!["Change,", "2023-2024", "(percent)"],
        vec!["Average change,", "1998-2024", "(percent)"],
    ]
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn row_ruled_table_with_wrapped_header_band_is_one_table() {
    let md = convert(ruled_table_page("Table 9.1. Size of sample asset pools", &asset_header(), &asset_rows()));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "header band and body must form one table:\n{md}");
    let t = &tables[0];
    assert_eq!(
        t[0],
        strs(&["Item", "Holdings (billions of units)", "Change, 2023-2024 (percent)", "Average change, 1998-2024 (percent)"]),
        "header row:\n{md}"
    );
    let expected_body: Vec<Vec<String>> = vec![
        strs(&["Alpha holdings", "51,234", "12.5", "7.7"]),
        strs(&["Beta receivables", "48,765", "5.0", "6.4"]),
        strs(&["Gamma notes", "20,901", "-9.8", "5.8"]),
        strs(&["Delta corporate bonds", "6,820", "6.2", "7.9"]),
        strs(&["Epsilon loans$^{1}$", "1,392", "-.1", "12.4"]),
        strs(&["Price change (real)", "", "", ""]),
        strs(&["Commercial property$^{2}$", "", "-2.0", "3.0"]),
        strs(&["Residential property$^{3}$", "", "1.7", "2.7"]),
    ];
    assert_eq!(t[1..].to_vec(), expected_body, "body rows:\n{md}");
    assert!(!md.contains("<u>"), "a row rule is not an underline:\n{md}");
    assert!(!md.contains("<br>"), "a wrapped header label joins with a space:\n{md}");
}

/// The last row's values are drawn without the trailing space every other row
/// carries: its right edges still line up with the column.
#[test]
fn last_row_without_trailing_space_stays_in_the_table() {
    let md = convert(ruled_table_page("Table 9.2. Sample pools", &asset_header(), &asset_rows()));
    let tables = parse_gfm_tables(&md);
    let last = tables.last().and_then(|t| t.last()).cloned().unwrap_or_default();
    assert_eq!(last.get(2..).map(|s| s.to_vec()), Some(strs(&["1.7", "2.7"])), "last row:\n{md}");
    for value in ["1.7", "2.7"] {
        assert!(
            !md.lines().any(|l| !l.starts_with('|') && l.contains(value)),
            "{value} fell out of the table:\n{md}"
        );
    }
}

/// A mid-table band (a sub-header centred in one column, between two rules)
/// keeps the rows above and below it in one table.
#[test]
fn mid_table_sub_header_band_keeps_one_table() {
    let d = |label, values| Row::Data { label, mark: None, indent: false, values, trailing_space: true };
    let rows = vec![
        d("Sample banks", [Some("27,717"), Some("1.7"), Some("5.6")]),
        d("Sample funds", [Some("20,995"), Some("11.4"), Some("8.3")]),
        d("Sample insurers", [Some("13,337"), Some("5.8"), Some("5.4")]),
        Row::SubHeader { col: 1, lines: ["Outstanding", "(billions of units)"] },
        d("Sample pools", [Some("13,579"), Some("1.0"), Some("5.4")]),
        d("Agency pools", [Some("12,037"), Some(".7"), Some("5.8")]),
    ];
    let header = vec![
        vec!["Item"],
        vec!["Total assets", "(billions of units)"],
        vec!["Change,", "2023-2024", "(percent)"],
        vec!["Average change,", "1998-2024", "(percent)"],
    ];
    let md = convert(ruled_table_page("Table 9.3. Size of sample sectors", &header, &rows));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table across the sub-header band:\n{md}");
    let t = &tables[0];
    assert_eq!(t[0][1], "Total assets (billions of units)", "header:\n{md}");
    assert_eq!(t.len(), 1 + 6, "header + 5 data rows + the sub-header row:\n{md}");
    assert_eq!(t[4], strs(&["", "Outstanding (billions of units)", "", ""]), "sub-header row:\n{md}");
    assert_eq!(t[6], strs(&["Agency pools", "12,037", ".7", "5.8"]), "last row:\n{md}");
    assert!(!md.contains("<u>"), "no rule read as an underline:\n{md}");
}
