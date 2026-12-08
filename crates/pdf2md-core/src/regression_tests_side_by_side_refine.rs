//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two refinements of the side-by-side split (synthetic placeholder pages):
//! a small table of figures printed inside a prose column, its labels too
//! long for a brief grid, is still a table (a yearbook column ending in a
//! figure box); and a paragraph of a side set larger than the page's body,
//! at its own wide leading, is not cut before its last line (an annual
//! report's district page, whose link line was split off as a heading of
//! the block under the band).

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /F1 {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

const FILLERS: [&str; 5] = ["of", "the", "and", "to", "in"];
const POOL: [&str; 12] = [
    "amber", "basalt", "cobalt", "dolomite", "emerald", "feldspar", "garnet", "hematite", "iolite", "jasper",
    "kyanite", "marble",
];

/// Placeholder prose filling `measure` points at `size` (a pool word, then
/// a filler, in turn), starting at word `seed`.
fn prose_line(seed: usize, size: f64, measure: f64) -> String {
    let word = |k: usize| if k % 2 == 0 { POOL[(k / 2) % POOL.len()] } else { FILLERS[(k / 2) % FILLERS.len()] };
    let mut out: Vec<&str> = Vec::new();
    let mut k = seed;
    while out.is_empty() || width(&out.join(" "), size) + width(word(k), size) + 3.0 < measure {
        out.push(word(k));
        k += 1;
    }
    out.join(" ")
}

// ------------------------------------------------- figures in a prose column

const COL_SIZE: f64 = 9.0;
const COL_LEADING: f64 = 10.5;
const LEFT_X: f64 = 51.0;
const LEFT_RIGHT: f64 = 222.5;
const RIGHT_X: f64 = 238.0;
const RIGHT_RIGHT: f64 = 411.0;
const COL_TOP: f64 = 640.0;
const LEFT_LINES: usize = 24;
const RIGHT_PROSE_LINES: usize = 16;
/// Right edges of the box's two value columns.
const VALUE_RIGHTS: [f64; 2] = [372.0, 411.0];
/// Labels of the figure box: brief, but over five words each (a long label
/// like "Part des emplois aidés parmi les emplois occupés").
const FIGURE_LABELS: [&str; 4] = [
    "Share of jobs in the north",
    "Share of jobs in the south",
    "Share of jobs on the coast",
    "Share of jobs in the hills",
];
const FIGURE_VALUES: [[&str; 2]; 4] = [["12,5", "18,4"], ["9,4", "24,8"], ["41,7", "66,8"], ["6,8", "25,9"]];

/// Two justified prose columns; the right one ends in a figure box: a year
/// header and label rows with two right-aligned values each.
fn figure_in_prose_column_page() -> String {
    let mut out = String::new();
    out.push_str(&text(16.0, LEFT_X, 700.0, "4.1 Employment by region"));
    for i in 0..LEFT_LINES {
        let y = COL_TOP - i as f64 * COL_LEADING;
        out.push_str(&text(COL_SIZE, LEFT_X, y, &prose_line(7 * i, COL_SIZE, LEFT_RIGHT - LEFT_X)));
    }
    for i in 0..RIGHT_PROSE_LINES {
        let y = COL_TOP - i as f64 * COL_LEADING;
        out.push_str(&text(COL_SIZE, RIGHT_X, y, &prose_line(5 * i + 3, COL_SIZE, RIGHT_RIGHT - RIGHT_X)));
    }
    let header = COL_TOP - RIGHT_PROSE_LINES as f64 * COL_LEADING - 6.0;
    for (c, right) in VALUE_RIGHTS.iter().enumerate() {
        let year = format!("{}", 2010 + 8 * c);
        out.push_str(&text(COL_SIZE, right - width(&year, COL_SIZE), header, &year));
    }
    for (r, label) in FIGURE_LABELS.iter().enumerate() {
        let y = header - (r + 1) as f64 * COL_LEADING;
        out.push_str(&text(COL_SIZE, RIGHT_X, y, label));
        for (value, right) in FIGURE_VALUES[r].iter().zip(VALUE_RIGHTS) {
            out.push_str(&text(COL_SIZE, right - width(value, COL_SIZE), y, value));
        }
    }
    out
}

#[test]
fn figure_box_with_long_labels_in_prose_column_stays_a_table() {
    let md = convert(figure_in_prose_column_page());
    for (label, values) in FIGURE_LABELS.iter().zip(FIGURE_VALUES) {
        let row = md.lines().find(|l| l.contains(label));
        let is_row = row.is_some_and(|l| {
            l.trim_start().starts_with('|') && values.iter().all(|v| l.contains(&format!("| {v} |")))
        });
        assert!(is_row, "figure row {label:?} must stay a table row with its values, got {row:?}:\n{md}");
    }
}

// ---------------------------------------- a larger paragraph's last line

const BODY_SIZE: f64 = 7.0;
const BODY_LEADING: f64 = 8.5;
const PARA_SIZE: f64 = 8.5;
/// A paragraph's own leading: over two body ems, under two of its own ems.
const PARA_LEADING: f64 = 15.5;
const PAGE_X: f64 = 56.0;
const PAGE_RIGHT: f64 = 556.0;
const BAND_LEFT_RIGHT: f64 = 280.0;
const BAND_RIGHT_X: f64 = 300.0;
const BAND_TOP: f64 = 700.0;
/// The left side's leading: half the paragraph's, so every other left line
/// shares a paragraph line's baseline.
const BAND_LEFT_LEADING: f64 = PARA_LEADING / 2.0;
/// An even count: the left side's last line sits between two paragraph
/// lines, and the paragraph runs on alone for three more lines.
const BAND_LEFT_LINES: usize = 12;
const PARA_LINES: usize = 9;
/// The paragraph's last line: a link, alone under the left side's end.
const PARA_LAST: &str = "statements at sample.example/files/district2024.pdf";
/// The full-width block under the band starts this far below the
/// paragraph's last baseline (nearer than the paragraph's leading).
const BELOW_GAP: f64 = 12.0;
const BELOW_LINES: usize = 10;

/// Line `i` of the larger paragraph (all but its last).
fn para_line(i: usize) -> String {
    prose_line(9 * i + 2, PARA_SIZE, PAGE_RIGHT - BAND_RIGHT_X)
}

/// A band whose left side is body-size prose and whose right side is one
/// paragraph set larger at its own wider leading, running three lines past the
/// left side's end; a full-width body block follows just under it.
fn large_paragraph_page() -> String {
    let mut out = String::new();
    for i in 0..2 {
        let y = 740.0 - i as f64 * BODY_LEADING;
        let mut s = prose_line(11 * i, BODY_SIZE, PAGE_RIGHT - PAGE_X);
        if i == 1 {
            s.push('.');
        }
        out.push_str(&text(BODY_SIZE, PAGE_X, y, &s));
    }
    for i in 0..BAND_LEFT_LINES {
        let y = BAND_TOP - i as f64 * BAND_LEFT_LEADING;
        out.push_str(&text(BODY_SIZE, PAGE_X, y, &prose_line(7 * i + 1, BODY_SIZE, BAND_LEFT_RIGHT - PAGE_X)));
    }
    for i in 0..PARA_LINES {
        let y = BAND_TOP - i as f64 * PARA_LEADING;
        let s = if i + 1 == PARA_LINES { PARA_LAST.to_string() } else { para_line(i) };
        out.push_str(&text(PARA_SIZE, BAND_RIGHT_X, y, &s));
    }
    let last = BAND_TOP - (PARA_LINES - 1) as f64 * PARA_LEADING;
    for i in 0..BELOW_LINES {
        let y = last - BELOW_GAP - i as f64 * BODY_LEADING;
        out.push_str(&text(BODY_SIZE, PAGE_X, y, &prose_line(3 * i + 4, BODY_SIZE, PAGE_RIGHT - PAGE_X)));
    }
    out
}

#[test]
fn larger_side_paragraph_keeps_its_last_line() {
    let md = convert(large_paragraph_page());
    let before_last = para_line(PARA_LINES - 2);
    let line = md.lines().find(|l| l.contains(PARA_LAST)).expect("the paragraph's last line is present");
    assert!(
        line.contains(&format!("{before_last} {PARA_LAST}")),
        "the paragraph's last line was split off the paragraph:\n{md}"
    );
}
