//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic builder for a *rule-framed header band* in the style of
//! statistical-agency appendix tables: a caption line, a bold title and a
//! subtitle, then a full-width rule, a header band of stacked column labels
//! (year spanners over column groups, a wrapped "percent change" label over
//! the last group, `Median value` / `(units)` sub-spanners, leaf labels split
//! over two lines and staggered by a few points), a second full-width rule,
//! and a body of dot-leader stub labels beside eight right-aligned value
//! columns. All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

/// Header and body font size.
const SIZE: f64 = 7.0;
/// Left and right edge of the table frame (the full-width rules).
const FRAME: (f64, f64) = (54.0, 557.0);
/// Rule above and below the header band.
const BAND_TOP_RULE: f64 = 677.0;
const BAND_BOTTOM_RULE: f64 = 619.5;
/// Right edge of each value column.
const VALUE_RIGHT: [f64; 8] = [267.0, 308.0, 350.0, 391.0, 432.0, 473.0, 514.0, 555.0];
/// Where a stub label's dot leader stops.
const LEADER_END: f64 = 224.0;
/// Baseline of the first body line and the body line pitch.
const FIRST_BODY_Y: f64 = 612.0;
const BODY_PITCH: f64 = 9.6;
/// Caption, title and subtitle baselines.
const CAPTION_Y: f64 = 729.0;
const TITLE_Y: f64 = 717.0;
const SUBTITLE_Y: f64 = 705.0;

/// Exact Helvetica advance of an ASCII string at `size`.
fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn hrule(y: f64, x0: f64, x1: f64) -> String {
    format!("0 g 0.5 w {x0:.2} {y:.2} m {x1:.2} {y:.2} l S\n")
}

/// The header band: each label at `(x, baseline)` exactly as an agency table
/// stacks them (spanners centred over their groups, leaf labels staggered).
const BAND: [(&str, f64, f64); 24] = [
    ("2030", 280.0, 670.0),
    ("2031", 405.0, 670.0),
    ("Percent change in", 486.0, 668.0),
    ("real median value", 483.0, 659.0),
    ("Median value", 285.0, 657.0),
    ("Median value", 409.0, 657.0),
    ("(2031 less 2030)", 484.0, 649.0),
    ("Characteristic", 116.0, 648.0),
    ("(units)", 296.0, 648.0),
    ("(units)", 420.0, 648.0),
    ("Number", 364.0, 644.0),
    ("Number", 240.0, 635.0),
    ("Margin of", 318.0, 635.0),
    ("(thou-", 370.0, 635.0),
    ("Margin of", 442.0, 635.0),
    ("Margin of", 524.0, 635.0),
    ("Estimate", 279.0, 626.0),
    ("Estimate", 403.0, 626.0),
    ("Estimate", 485.0, 626.0),
    ("(thousands)", 228.0, 625.0),
    ("error (+/-)", 320.0, 625.0),
    ("sands)", 369.0, 625.0),
    ("error (+/-)", 443.0, 625.0),
    ("error (+/-)", 526.0, 625.0),
];

/// One body line: a section label (bold, no values) or a stub with values.
enum Body {
    Section(&'static str),
    Row(&'static str, [&'static str; 8]),
}

fn body() -> Vec<Body> {
    use Body::*;
    vec![
        Section("SAMPLE UNITS"),
        Row("All sample units", ["131,400", "77,540", "1,006", "132,200", "80,610", "634", "4.0", "1.40"]),
        Section("Type of Unit"),
        Row("Alpha units", ["84,330", "99,250", "996", "84,680", "102,800", "1,200", "3.6", "1.41"]),
        Row("Beta units", ["62,180", "115,200", "1,166", "62,300", "119,400", "1,576", "3.6", "1.55"]),
        Row("Gamma units", ["15,030", "58,260", "1,258", "15,180", "59,470", "1,774", "2.1", "3.72"]),
        Row("Delta units", ["7,128", "76,550", "2,824", "7,208", "81,890", "2,059", "7.0", "4.10"]),
        Section("Region of Unit"),
        Row("North", ["22,630", "83,550", "2,008", "22,590", "86,250", "1,816", "3.2", "2.80"]),
        Row("South", ["51,080", "70,940", "1,533", "51,550", "73,280", "1,750", "3.3", "2.84"]),
        Row("West", ["29,440", "86,190", "2,068", "29,670", "88,290", "2,212", "2.4", "3.01"]),
    ]
}

/// A stub label run out in a dot leader to [`LEADER_END`].
fn leadered(label: &str) -> String {
    let mut s = format!("{label} ");
    while width(&s, SIZE) + width(". ", SIZE) <= LEADER_END - FRAME.0 {
        s.push_str(". ");
    }
    s
}

/// How the band's rules are drawn.
#[derive(Clone, Copy)]
pub(super) enum Rules {
    /// One stroke across the frame.
    Whole,
    /// The bottom edges of the row's cells: one piece per column, plus short
    /// group rules under the year spanners inside the band.
    CellEdges,
}

/// Column edges of the cell-edge rule pieces.
const CELL_EDGES: [f64; 10] = [54.0, 227.3, 270.4, 311.6, 352.8, 394.0, 435.2, 476.4, 517.6, 557.0];
/// Baseline of the group rules under the year spanners.
const GROUP_RULE_Y: f64 = 667.0;

fn band_rule(out: &mut String, y: f64, rules: Rules) {
    match rules {
        Rules::Whole => out.push_str(&hrule(y, FRAME.0, FRAME.1)),
        Rules::CellEdges => {
            for w in CELL_EDGES.windows(2) {
                out.push_str(&hrule(y, w[0], w[1]));
            }
        }
    }
}

/// Content stream of the synthetic appendix-table page.
pub(super) fn header_band_page(caption: &str) -> String {
    header_band_page_with(caption, Rules::Whole)
}

pub(super) fn header_band_page_with(caption: &str, rules: Rules) -> String {
    let mut out = String::new();
    out.push_str(&text("F1", 9.0, FRAME.0, CAPTION_Y, caption));
    out.push_str(&text("F2", 10.5, FRAME.0, TITLE_Y, "Placeholder Summary Measures by Sample Traits: 2030 and 2031"));
    out.push_str(&text("F1", 8.0, FRAME.0, SUBTITLE_Y, "(Values in placeholder units. Units as of a synthetic reference date.)"));
    band_rule(&mut out, BAND_TOP_RULE, rules);
    for (label, x, y) in BAND {
        out.push_str(&text("F1", SIZE, x, y, label));
    }
    if matches!(rules, Rules::CellEdges) {
        for g in [1, 4] {
            for w in CELL_EDGES[g..g + 4].windows(2) {
                out.push_str(&hrule(GROUP_RULE_Y, w[0], w[1]));
            }
        }
    }
    band_rule(&mut out, BAND_BOTTOM_RULE, rules);
    let mut y = FIRST_BODY_Y;
    for line in body() {
        match line {
            Body::Section(label) => out.push_str(&text("F2", SIZE, FRAME.0, y, label)),
            Body::Row(label, values) => {
                out.push_str(&text("F1", SIZE, FRAME.0, y, &leadered(label)));
                for (v, right) in values.iter().zip(VALUE_RIGHT) {
                    out.push_str(&text("F1", SIZE, right - width(v, SIZE), y, v));
                }
            }
        }
        y -= BODY_PITCH;
    }
    out.push_str(&hrule(y + BODY_PITCH - 3.0, FRAME.0, FRAME.1));
    out.push_str(&text("F1", 6.5, FRAME.0, y - 6.0, "Note: The figures are synthetic placeholder values drawn for a layout test of the table engine."));
    out.push_str(&text("F1", 6.5, FRAME.0, y - 14.0, "Source: Synthetic data generator, placeholder release, sample edition for automated tests only."));
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// Non-blank lines between the line holding `needle` and the first table row.
fn lines_to_table(md: &str, needle: &str) -> Option<usize> {
    let lines: Vec<&str> = md.lines().filter(|l| !l.trim().is_empty()).collect();
    let at = lines.iter().position(|l| l.contains(needle))?;
    lines[at + 1..].iter().position(|l| l.trim_start().starts_with('|'))
}

/// The defect: the band's labels were left as loose lines between the caption
/// and the table (the caption ended up nine lines above its table).
#[test]
fn rule_framed_header_band_joins_its_table() {
    let md = convert(header_band_page("Table Z-1."));
    let gap = lines_to_table(&md, "Table Z-1.");
    assert!(gap.is_some_and(|g| g <= 3), "caption, title and subtitle sit right above the table (gap {gap:?}):\n{md}");
    for label in ["Characteristic", "Margin of", "Percent change in", "Median value", "(units)", "Estimate"] {
        assert!(
            !md.lines().any(|l| !l.trim_start().starts_with('|') && l.contains(label)),
            "header label {label:?} left outside the table:\n{md}"
        );
        assert!(md.lines().any(|l| l.trim_start().starts_with('|') && l.contains(label)), "header label {label:?} lost:\n{md}");
    }
}

/// The body keeps its own rows and columns under the attached band.
#[test]
fn rule_framed_header_band_keeps_the_body_rows() {
    let md = convert(header_band_page("Table Z-2."));
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "one table:\n{md}");
    let t = &tables[0];
    let row = t.iter().find(|r| r.first().is_some_and(|c| c.starts_with("Beta units"))).expect("Beta row");
    assert_eq!(row.len(), 9, "stub + eight value columns:\n{md}");
    assert_eq!(row[1..].to_vec(), ["62,180", "115,200", "1,166", "62,300", "119,400", "1,576", "3.6", "1.55"], "Beta row:\n{md}");
    let header_cells: Vec<&String> = t.iter().take_while(|r| !r[0].starts_with("SAMPLE")).flatten().collect();
    assert!(header_cells.iter().any(|c| c.contains("Characteristic")), "stub header in the stub column:\n{md}");
}

/// The agency draws each band rule as the bottom edges of the row's cells (one
/// piece per column) and puts short group rules under the year spanners: the
/// pieces join into the two framing rules; a group rule frames nothing.
#[test]
fn header_band_framed_by_cell_edge_rules_joins_its_table() {
    let md = convert(header_band_page_with("Table Z-3.", Rules::CellEdges));
    let gap = lines_to_table(&md, "Table Z-3.");
    assert!(gap.is_some_and(|g| g <= 3), "caption sits right above its table (gap {gap:?}):\n{md}");
    for label in ["Characteristic", "Margin of", "Percent change in"] {
        assert!(
            !md.lines().any(|l| !l.trim_start().starts_with('|') && l.contains(label)),
            "header label {label:?} left outside the table:\n{md}"
        );
    }
}
