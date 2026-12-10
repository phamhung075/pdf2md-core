//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two wide ruled tables drawn side by side, the right one starting one row
//! lower (a statistical survey page: a six-column table beside an eight-column
//! one). Their rules chain into one frame across the white gutter whose two
//! boxes hold more columns together than one dense grid may, and every right
//! row shares a baseline with the next left row, so a reader that takes the
//! pair as one region glues each left row to the right row above it. Each box
//! must come out as its own table, left first. All content is synthetic
//! placeholder text.

use super::regression_tests_grid::*;
use super::*;

/// Type size and row pitch of both tables.
const SIZE: f64 = 7.0;
const PITCH: f64 = 12.0;
/// Label and value column widths.
const LABEL_W: f64 = 56.0;
const LEFT_VALUE_W: f64 = 30.0;
const RIGHT_VALUE_W: f64 = 28.0;
/// White gutter between the two boxes.
const GUTTER: f64 = 14.0;

const LEFT_HEADER: [&str; 6] = ["Group", "Signal", "Margin", "Volume", "Domain", "Ledger"];
const RIGHT_HEADER: [&str; 8] = ["Sector", "Pebble", "Design", "Harbor", "Cotton", "Jacket", "Spiral", "Window"];
const LEFT_LABELS: [&str; 5] = ["Amber", "Falcon", "Maple", "Orbit", "Estate"];
const RIGHT_LABELS: [&str; 4] = ["Fossil", "Budget", "Basin", "Custom"];
const VALUES: [&str; 9] = ["11.1", "-2.4", "10.4", "8.7", "2.5", "-9.1", "16.0", "0.7", "-3"];

/// A ruled table: a label column and `value_cols` right-aligned value columns.
fn table(header: &[&'static str], labels: &[&'static str], value_w: f64, seed: usize) -> GridSpec {
    let value_cols = header.len() - 1;
    let body = labels
        .iter()
        .enumerate()
        .map(|(r, &label)| {
            let mut row = vec![label];
            row.extend((0..value_cols).map(|c| VALUES[(seed + r * value_cols + c) % VALUES.len()]));
            row
        })
        .collect();
    let mut col_widths = vec![LABEL_W];
    col_widths.extend(std::iter::repeat_n(value_w, value_cols));
    let mut align = vec![Align::Left];
    align.extend(std::iter::repeat_n(Align::Right, value_cols));
    GridSpec {
        header: vec![header.to_vec()],
        body,
        spans: Vec::new(),
        col_widths,
        align,
        ruled: true,
        font_size: SIZE,
        row_height: PITCH,
    }
}

#[test]
fn wide_side_by_side_tables_offset_by_a_row_stay_two_tables() {
    let left = table(&LEFT_HEADER, &LEFT_LABELS, LEFT_VALUE_W, 0);
    let right = table(&RIGHT_HEADER, &RIGHT_LABELS, RIGHT_VALUE_W, 4);
    let mut content = String::new();
    let top = draw_prose(&mut content, TOP, &PROSE_BEFORE) - BLOCK_GAP;
    let a = draw_grid(&mut content, &left, LEFT, top);
    let b = draw_grid(&mut content, &right, LEFT + left.width() + GUTTER, top - PITCH);
    draw_prose(&mut content, a.min(b) - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    let md = convert_pdf_bytes_to_markdown(&page_pdf(content), &ConversionOptions::default())
        .expect("synthetic side-by-side pdf must convert")
        .markdown;
    assert_eq!(gfm_tables(&md), vec![left.drawn_rows(), right.drawn_rows()], "tables differ from the drawn grids:\n{md}");
}

/// A ruled box of bare values beside a labelled box on the same rows is the
/// same table continued (more periods for the same rows), however many
/// columns the two boxes hold together: each row keeps its label with every
/// value, left box first.
#[test]
fn value_box_continuing_a_labelled_box_stays_one_table() {
    let left = table(&LEFT_HEADER, &LEFT_LABELS, LEFT_VALUE_W, 0);
    // The value box has no label column at all: its rows are the left box's.
    let mut right = table(&RIGHT_HEADER, &LEFT_LABELS, RIGHT_VALUE_W, 4);
    for row in right.header.iter_mut().chain(right.body.iter_mut()) {
        row.remove(0);
    }
    right.col_widths.remove(0);
    right.align.remove(0);
    let mut content = String::new();
    let top = draw_prose(&mut content, TOP, &PROSE_BEFORE) - BLOCK_GAP;
    let a = draw_grid(&mut content, &left, LEFT, top);
    let b = draw_grid(&mut content, &right, LEFT + left.width() + GUTTER, top);
    draw_prose(&mut content, a.min(b) - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    let md = convert_pdf_bytes_to_markdown(&page_pdf(content), &ConversionOptions::default())
        .expect("synthetic continued-box pdf must convert")
        .markdown;
    let tables = gfm_tables(&md);
    assert_eq!(tables.len(), 1, "continued box split off:\n{md}");
    for (l, r) in left.body.iter().zip(&right.body) {
        let want: Vec<&str> = l.iter().chain(r.iter()).copied().filter(|c| !c.is_empty()).collect();
        let found = tables[0].iter().any(|row| row.iter().map(String::as_str).filter(|c| !c.is_empty()).eq(want.iter().copied()));
        assert!(found, "row {want:?} not kept whole:\n{md}");
    }
}
