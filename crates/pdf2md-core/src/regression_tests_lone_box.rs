//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A lone closed two-column ruled box (a year column and a text column, as in
//! a report's appendix table) between prose. It draws only three vertical
//! rules, one short of a frame, but its full-width row rules close it into a
//! box, so it must come out as one table with its drawn header, not split
//! into a headed table and a headerless one. The same holds when the box
//! draws only its column rules (and at most a top and bottom rule): three
//! vertical rules sharing one extent are still the box's two columns. All
//! content is synthetic placeholder text.

use super::regression_tests_grid::*;
use super::*;

/// Type size and row pitch of the box.
const SIZE: f64 = 8.0;
const PITCH: f64 = 14.0;
/// Year and text column widths.
const YEAR_W: f64 = 60.0;
const TEXT_W: f64 = 120.0;

/// The lone box: a year column and a text column under a header row, its
/// cells ruled when `ruled`.
fn year_detail_grid(ruled: bool) -> GridSpec {
    GridSpec {
        header: vec![vec!["Fiscal year", "Detail"]],
        body: vec![
            vec!["2021", "Amber falcon"],
            vec!["2022", "Maple orbit"],
            vec!["2023", "Signal ledger"],
            vec!["2024", "Harbor cotton"],
        ],
        spans: Vec::new(),
        col_widths: vec![YEAR_W, TEXT_W],
        align: vec![Align::Left, Align::Right],
        ruled,
        font_size: SIZE,
        row_height: PITCH,
    }
}

#[test]
fn lone_closed_two_column_box_is_one_table() {
    let grid = year_detail_grid(true);
    let mut content = String::new();
    let top = draw_prose(&mut content, TOP, &PROSE_BEFORE) - BLOCK_GAP;
    let bottom = draw_grid(&mut content, &grid, LEFT, top);
    draw_prose(&mut content, bottom - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
    let md = convert_pdf_bytes_to_markdown(&page_pdf(content), &ConversionOptions::default())
        .expect("synthetic lone-box pdf must convert")
        .markdown;
    assert_eq!(gfm_tables(&md), vec![grid.drawn_rows()], "box not kept as one table:\n{md}");
}

/// Draw the text of `grid` (drawn unruled) with only its three column rules, plus a top and bottom
/// rule when `closed`; returns the box's bottom edge.
fn draw_column_ruled(out: &mut String, grid: &GridSpec, top: f64, closed: bool) -> f64 {
    let bottom = draw_grid(out, grid, LEFT, top);
    let right = LEFT + grid.width();
    for x in [LEFT, LEFT + YEAR_W, right] {
        out.push_str(&format!("{x:.2} {top:.2} m {x:.2} {bottom:.2} l S\n"));
    }
    if closed {
        for y in [top, bottom] {
            out.push_str(&format!("{LEFT:.2} {y:.2} m {right:.2} {y:.2} l S\n"));
        }
    }
    bottom
}

#[test]
fn lone_column_ruled_two_column_box_is_one_table() {
    let grid = year_detail_grid(false);
    for closed in [false, true] {
        let mut content = String::new();
        let top = draw_prose(&mut content, TOP, &PROSE_BEFORE) - BLOCK_GAP;
        let bottom = draw_column_ruled(&mut content, &grid, top, closed);
        draw_prose(&mut content, bottom - 2.0 * BLOCK_GAP - LEADING, &PROSE_AFTER);
        let md = convert_pdf_bytes_to_markdown(&page_pdf(content), &ConversionOptions::default())
            .expect("synthetic column-ruled pdf must convert")
            .markdown;
        assert_eq!(gfm_tables(&md), vec![grid.drawn_rows()], "closed={closed}: box not kept as one table:\n{md}");
    }
}
