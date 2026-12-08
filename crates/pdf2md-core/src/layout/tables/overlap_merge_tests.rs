// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two table hits that overlap on shared rows are one table: a header hit and
//! its body hit, or a body split in two. De-overlapping them must merge them,
//! not drop the second one (its data rows fall out of the table as loose text).

use super::render_with_tables;
use super::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

fn line(text: &str, y: f64) -> Vec<Span> {
    vec![Span {
        text: text.to_string(),
        x: 50.0,
        y,
        size: 10.0,
        advance: 8.0,
        word_advance: 8.0,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }]
}

fn lines(n: usize) -> Vec<Vec<Span>> {
    (0..n).map(|i| line(&format!("line{i}"), 800.0 - 12.0 * i as f64)).collect()
}

fn hit(start: usize, end: usize, x0: f64, rows: &[&[&str]]) -> TableHit {
    TableHit {
        start,
        end,
        rows: rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect(),
        bbox: BoundingBox::new(x0, 500.0, 400.0, 800.0),
    }
}

fn table_blocks(md: &str) -> usize {
    md.lines()
        .filter(|l| l.trim_start().starts_with('|') && l.contains("---"))
        .count()
}

/// Table lines (pipe rows) of the rendered page.
fn pipe_rows(md: &str) -> Vec<&str> {
    md.lines().filter(|l| l.trim_start().starts_with('|')).collect()
}

/// Trimmed cells of every pipe row (an empty cell renders as a blank glyph).
fn cell_rows(md: &str) -> Vec<Vec<String>> {
    pipe_rows(md)
        .iter()
        .map(|r| {
            let inner = r.trim().trim_start_matches('|').trim_end_matches('|');
            inner.split('|').map(|c| c.trim_matches(|ch: char| ch.is_whitespace()).to_string()).collect()
        })
        .collect()
}

fn has_row(md: &str, want: &[&str]) -> bool {
    cell_rows(md).iter().any(|r| r.iter().map(String::as_str).eq(want.iter().copied()))
}

/// A header hit without the label column (rows 0..=2) shares its last row with
/// the body hit (rows 2..=6). Both are one table: every body row is a table row
/// and the header cells sit over their own columns.
#[test]
fn header_hit_overlapping_body_hit_merges_into_one_table() {
    let header = hit(
        0,
        2,
        135.0,
        &[&["Population", "Part", "Part"], &["active", "d’étrangers", "d’immigrés"], &["en milliers", "en %", "en %"]],
    );
    let body = hit(
        2,
        6,
        43.0,
        &[
            &["", "en milliers", "en %", "en %"],
            &["Agriculteurs", "414", "1,0", "1,9"],
            &["Employés", "8 178", "7,0", "11,2"],
            &["Ouvriers", "6 318", "11,9", "16,0"],
            &["Ensemble", "29 824", "6,8", "10,6"],
        ],
    );
    let md = render_with_tables(&lines(7), &[header, body], 792.0, None);
    assert_eq!(table_blocks(&md), 1, "header and body are one table:\n{md}");
    let rows = pipe_rows(&md);
    assert!(rows.iter().any(|r| r.contains("| Ouvriers | 6 318 | 11,9 | 16,0 |")), "body row lost:\n{md}");
    assert!(has_row(&md, &["", "Population", "Part", "Part"]), "header not over its columns:\n{md}");
    assert_eq!(md.matches("en milliers").count(), 1, "the shared row is emitted once:\n{md}");
}

/// Two hits of one body (same columns) sharing their boundary row are one table.
#[test]
fn body_split_on_a_shared_row_merges() {
    let a = hit(0, 3, 230.0, &[&["Femmes", "43", "42"], &["Hommes", "57", "58"], &["Contrats", "", ""], &["CDI", "88", "87"]]);
    let b = hit(3, 5, 230.0, &[&["CDI", "88", "87"], &["CDD", "8", "6"], &["Intérim et autres", "4", "7"]]);
    let md = render_with_tables(&lines(6), &[a, b], 792.0, None);
    assert_eq!(table_blocks(&md), 1, "{md}");
    let rows = pipe_rows(&md);
    assert!(rows.iter().any(|r| r.contains("| Intérim et autres | 4 | 7 |")), "tail row left the table:\n{md}");
    assert_eq!(md.matches("CDI").count(), 1, "shared row duplicated:\n{md}");
}

/// The first shared row of the second hit holds only the last line of a
/// two-line label the first hit read whole: still the same row; the full label
/// is kept.
#[test]
fn shared_row_with_partial_label_merges_keeping_full_label() {
    let a = hit(
        0,
        3,
        230.0,
        &[&["Alimentation", "47,9", "1,0"], &["Magasins non alim.<br>(y c. pharmacie)", "220,1", "0,8"], &["Carburants", "17,8", "– 0,7"]],
    );
    let b = hit(2, 5, 242.0, &[&["(y c. pharmacie)", "220,1", "0,8"], &["Carburants", "17,8", "– 0,7"], &["Habillement", "36,7", "– 0,2"]]);
    let md = render_with_tables(&lines(6), &[a, b], 792.0, None);
    assert_eq!(table_blocks(&md), 1, "{md}");
    let rows = pipe_rows(&md);
    assert!(rows.iter().any(|r| r.contains("| Habillement | 36,7 | – 0,2 |")), "tail row left the table:\n{md}");
    assert!(md.contains("Magasins non alim."), "full label lost:\n{md}");
    assert_eq!(md.matches("Carburants").count(), 1, "shared row duplicated:\n{md}");
}

/// The first hit fused a label and its first value into one cell; the second
/// hit splits them. The merged table takes the finer columns and keeps every
/// word of the first hit in order.
#[test]
fn fused_columns_merge_into_the_finer_grid() {
    let a = hit(0, 2, 43.0, &[&["PERP 18,6", "8"], &["Produits destinés", ""], &["Carel‑Mudel) 25,9", "11"]]);
    let b = hit(2, 4, 51.0, &[&["Carel‑Mudel)", "25,9", "11"], &["RMC", "6,3", "3"], &["Autres contrats", "0,3", "0"]]);
    let md = render_with_tables(&lines(5), &[a, b], 792.0, None);
    assert_eq!(table_blocks(&md), 1, "{md}");
    let rows = pipe_rows(&md);
    assert!(rows.iter().any(|r| r.contains("| Autres contrats | 0,3 | 0 |")), "tail row left the table:\n{md}");
    assert!(has_row(&md, &["PERP 18,6", "", "8"]), "first hit's row not on the finer grid:\n{md}");
    assert_eq!(md.matches("Carel").count(), 1, "shared row duplicated:\n{md}");
}

/// Overlapping hits whose shared rows differ are not one table: nothing merges
/// and the first hit wins, as before.
#[test]
fn overlap_without_a_shared_row_does_not_merge() {
    let a = hit(0, 2, 43.0, &[&["a", "1"], &["b", "2"], &["c", "3"]]);
    let b = hit(2, 4, 43.0, &[&["x", "7"], &["y", "8"], &["z", "9"]]);
    let md = render_with_tables(&lines(5), &[a, b], 792.0, None);
    assert_eq!(table_blocks(&md), 1, "{md}");
    assert!(!md.contains("| z | 9 |"), "unrelated hit merged:\n{md}");
}
