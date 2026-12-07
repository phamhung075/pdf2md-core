//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Dot-leader edge cases beyond the outlook-report shape: a financial
//! statement whose first and total rows carry a currency symbol as its own
//! token after the leader must stay one table with every row, and a table of
//! contents whose entries carry two numbers after the leader (a page range)
//! must stay prose. All content is synthetic placeholder text.

use super::*;
use super::regression_tests_common::*;
use super::regression_tests_grid::gfm_tables;
use super::regression_tests_leader_grid::{
    label_gap_to_values, stat_page_content, stat_pages_pdf, synth_value, text_width, Leader, StatRow, StatSpec,
};

/// Value columns of [`quarterly_spec`].
const QUARTERLY_COLS: usize = 6;

/// Left margin of the label column.
const LABEL_X: f64 = 72.0;
/// The leader's last dot ends here.
const LEADER_END_X: f64 = 330.0;
/// Width of one `.` glyph per point of font size (Helvetica).
const DOT_W_PER_PT: f64 = 0.278;
/// Gap between a label and the first leader dot, in points.
const LEADER_LEAD_PT: f64 = 4.0;
/// Top baseline of the content.
const TOP_Y: f64 = 740.0;
/// Row pitch as a multiple of the font size.
const PITCH_EM: f64 = 1.5;

fn op(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// Label, then a dot leader up to [`LEADER_END_X`].
fn label_with_leader(size: f64, y: f64, label: &str) -> String {
    let start = LABEL_X + text_width(label, size) + LEADER_LEAD_PT;
    let n = ((LEADER_END_X - start) / (DOT_W_PER_PT * size)).floor() as usize;
    op("F1", size, LABEL_X, y, label) + &op("F1", size, LEADER_END_X - n as f64 * DOT_W_PER_PT * size, y, &".".repeat(n))
}

fn convert(content: String) -> String {
    convert_pdf_bytes_to_markdown(&stat_pages_pdf(&[content]), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// Balance-sheet rows: label and the two year values. The first and the
/// total row print a `$` sign as its own token at the column's left.
const SHEET: [(&str, &str, &str, bool); 6] = [
    ("Cash and equivalents", "1,234", "1,100", true),
    ("Short-term investments", "2,500", "2,310", false),
    ("Accounts receivable", "3,875", "3,620", false),
    ("Inventories", "2,960", "2,980", false),
    ("Prepaid expenses", "1,600", "1,530", false),
    ("Total current assets", "12,169", "11,540", true),
];

/// A financial statement keeps every row, the `$` rows included, in one
/// table without leader dots and under its year header, at several font sizes and column positions.
#[test]
fn leader_statement_with_currency_tokens_keeps_every_row() {
    for (size, col_rights, dollar_xs) in [(9.0, [420.0, 520.0], [350.0, 450.0]), (7.5, [400.0, 470.0], [345.0, 415.0])] {
        let pitch = PITCH_EM * size;
        let mut c = op("F2", size * 1.3, LABEL_X, TOP_Y, "Synthetic Balance Statement (in thousands)");
        let mut y = TOP_Y - 2.0 * pitch;
        for (year, right) in ["2024", "2023"].iter().zip(col_rights) {
            c += &op("F2", size, right - text_width(year, size), y, year);
        }
        for (label, a, b, dollar) in SHEET {
            y -= pitch;
            c += &label_with_leader(size, y, label);
            for ((v, right), dx) in [a, b].iter().zip(col_rights).zip(dollar_xs) {
                if dollar {
                    c += &op("F1", size, dx, y, "$");
                }
                c += &op("F1", size, right - text_width(v, size), y, v);
            }
        }
        let md = convert(c);
        let tables = gfm_tables(&md);
        assert_eq!(tables.len(), 1, "{size}pt: expected one table:\n{md}");
        let t = &tables[0];
        assert_eq!(t[0], ["", "2024", "2023"], "{size}pt: year header not the table header:\n{md}");
        assert!(!t.iter().flatten().any(|cell| cell.contains("....")), "{size}pt: leader dots in a cell:\n{md}");
        for (label, a, b, _) in SHEET {
            let row = t.iter().find(|r| r[0] == label).unwrap_or_else(|| panic!("{size}pt: row {label:?} not in the table:\n{md}"));
            assert_eq!(row.len(), 3, "{size}pt: {label:?} split over extra columns:\n{md}");
            assert!(row[1].ends_with(a) && row[2].ends_with(b), "{size}pt: {label:?} values misplaced:\n{md}");
        }
    }
}

/// Guard: a table of contents whose entries carry two numbers after the
/// leader (a page range, at two right-aligned positions) stays prose.
#[test]
fn toc_with_page_ranges_after_leaders_is_not_a_table() {
    let entries = [("1  Overview", "3", "5"), ("2  Methods", "7", "11"), ("3  Results", "12", "18"), ("4  Outlook", "19", "22")];
    for size in [9.0, 11.0] {
        let mut c = op("F2", size * 1.4, LABEL_X, TOP_Y, "Contents");
        for (i, (title, from, to)) in entries.iter().enumerate() {
            let y = TOP_Y - 3.0 * size - PITCH_EM * size * i as f64;
            c += &label_with_leader(size, y, title);
            c += &op("F1", size, 360.0 - text_width(from, size), y, from);
            c += &op("F1", size, 390.0 - text_width(to, size), y, to);
        }
        let md = convert(c);
        assert!(gfm_tables(&md).is_empty(), "{size}pt: a table of contents was tabled:\n{md}");
        assert!(md.contains("Overview") && md.contains("Outlook"), "{size}pt: TOC text lost:\n{md}");
    }
}

/// A one-group quarterly table (`Q1`..`Q4` plus two year columns) of
/// two-digit values, one row per `(label, leader)`.
fn quarterly_spec(size: f64, section: Option<&'static str>, rows: &[(&'static str, bool)]) -> StatSpec {
    let rows = rows
        .iter()
        .enumerate()
        .map(|(r, &(label, leader))| StatRow {
            level: if leader { 1 } else { 2 },
            label,
            values: (0..QUARTERLY_COLS).map(|c| synth_value(r, c, 2)).collect(),
            leader,
            bold: false,
            gap_before: false,
        })
        .collect();
    StatSpec {
        groups: vec![("2025", 4), ("Year", 2)],
        sub: vec!["Q1", "Q2", "Q3", "Q4", "2025", "2026"],
        section,
        rows,
        font_size: size,
        leader: Leader::Full,
        leader_gap: 1.0,
        header_gap_rows: 0.0,
    }
}

/// A leaderless row whose long label ends closer to the first value column
/// than a column gutter (but clear of it) is still a row of the table, not
/// a loose line splitting the table in two — at several font sizes, with
/// the leader at the larger sizes ending close enough to the first value to
/// be read as one token with it. (The label uses only letters whose
/// Helvetica advance equals the builder's estimate, so the drawn gap is the
/// computed one.)
#[test]
fn leaderless_row_with_label_near_the_values_stays_in_the_table() {
    const LONG: &str = "pound depended upon good dough bogged hound";
    for size in [6.0, 7.0, 8.0] {
        let rows = [
            ("Refinery output", true),
            ("Light gases", true),
            ("Heavy gases", true),
            (LONG, false),
            ("Total consumption", true),
            ("Light liquids", true),
        ];
        let spec = quarterly_spec(size, None, &rows);
        let gap = label_gap_to_values(&spec, &spec.rows[3]);
        assert!(gap > 0.0 && gap < (1.1 * size).max(6.0), "{size}pt: fixture gap {gap} not under a gutter");
        let md = convert(stat_page_content(&spec));
        let tables = gfm_tables(&md);
        assert_eq!(tables.len(), 1, "{size}pt: table split in two:\n{md}");
        assert_eq!(tables[0], spec.expected_rows(), "{size}pt: table differs from the drawn grid:\n{md}");
    }
}

/// A section label between the header and the body whose text carries a
/// number-like token ("billion $2017", "(2020=100)"), or runs on over the
/// first value columns, is a label, not a data row: the header above it
/// still belongs to the table.
#[test]
fn section_label_with_a_number_keeps_the_header_in_the_table() {
    for (section, size) in [
        ("Real output (billion $2017)", 6.0),
        ("Price index (2020=100) 2024", 7.5),
        ("Real income (billion $2017)", 9.0),
        ("Real gross output of every synthetic member region (billion $2017)", 6.5),
        ("Industrial output of every synthetic member region (index, 2017=100)", 8.0),
    ] {
        let rows = [("North", true), ("South", true), ("East", true), ("West", true)];
        let spec = quarterly_spec(size, Some(section), &rows);
        let md = convert(stat_page_content(&spec));
        let tables = gfm_tables(&md);
        assert_eq!(tables.len(), 1, "{size}pt: expected one table:\n{md}");
        assert_eq!(tables[0], spec.expected_rows(), "{size}pt {section:?}: table differs from the drawn grid:\n{md}");
    }
}
