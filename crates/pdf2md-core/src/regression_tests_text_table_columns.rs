//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A borderless table of wordy text cells in three wide columns (synthetic
//! placeholder text). Each cell wraps to its own line count, so the columns
//! look like three ragged prose columns; but every row starts on one shared
//! baseline across the columns, after a row gap in each of them. The table
//! must read row by row, never column by column (which would part each
//! row's cells from each other).

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;

const SIZE: f64 = 9.0;
const LEADING: f64 = 11.0;
const TOP_Y: f64 = 720.0;
/// Space a row gap adds under the row's tallest cell.
const ROW_GAP: f64 = 0.6 * LEADING;
const COLUMN_XS: [f64; 3] = [60.0, 240.0, 420.0];
const WORDS_PER_LINE: usize = 5;
const WORDS: [&str; 12] =
    ["record", "values", "for", "the", "annual", "survey", "were", "taken", "from", "state", "agency", "files"];

fn line(out: &mut String, x: f64, y: f64, t: &str) {
    out.push_str(&format!("BT /F1 {SIZE} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(t)));
}

fn cell_text(seed: usize) -> String {
    (0..WORDS_PER_LINE).map(|k| WORDS[(seed * 7 + k * 5) % WORDS.len()]).collect::<Vec<_>>().join(" ")
}

/// `rows` table rows under an optional header row; cell `(r, c)` wraps to
/// `1 + (3r + 2c) % 4` lines, each tagged `rRcCxL` (row, column, line).
fn text_table(rows: usize, header: bool) -> String {
    let mut out = String::new();
    let mut y = TOP_Y;
    if header {
        for (c, x) in COLUMN_XS.iter().enumerate() {
            line(&mut out, *x, y, &format!("Column heading {c}"));
        }
        y -= LEADING + ROW_GAP;
    }
    for r in 0..rows {
        let mut tallest = 0;
        for (c, x) in COLUMN_XS.iter().enumerate() {
            let n = 1 + (r * 3 + c * 2) % 4;
            tallest = tallest.max(n);
            for l in 0..n {
                line(&mut out, *x, y - LEADING * l as f64, &format!("{} r{r}c{c}x{l}", cell_text(r + c + l)));
            }
        }
        y -= LEADING * tallest as f64 + ROW_GAP;
    }
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// Row of every cell tag of the markdown, in reading order.
fn row_sequence(md: &str) -> Vec<usize> {
    md.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|w| {
            let rest = w.strip_prefix('r')?;
            let (row, rest) = rest.split_once('c')?;
            let (col, line) = rest.split_once('x')?;
            (col.parse::<usize>().is_ok() && line.parse::<usize>().is_ok()).then(|| row.parse().ok())?
        })
        .collect()
}

fn assert_row_order(md: &str, rows: usize) {
    let seq = row_sequence(md);
    for r in 0..rows {
        assert!(seq.contains(&r), "row {r} missing:\n{md}");
    }
    assert!(seq.windows(2).all(|p| p[0] <= p[1]), "table read column by column, not row by row:\n{md}");
}

#[test]
fn three_column_wordy_text_table_with_header_reads_row_by_row() {
    let md = convert(text_table(8, true));
    assert_row_order(&md, 8);
}

#[test]
fn three_column_wordy_text_table_reads_row_by_row() {
    let md = convert(text_table(10, false));
    assert_row_order(&md, 10);
}
