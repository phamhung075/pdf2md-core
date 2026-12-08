// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! When two overlapping hits must *not* merge, and which text a merge keeps.
//! Each test pins one guard of `overlap_merge`.

use super::render_with_tables;
use super::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

fn lines(n: usize) -> Vec<Vec<Span>> {
    (0..n)
        .map(|i| {
            vec![Span {
                text: format!("line{i}"),
                x: 50.0,
                y: 800.0 - 12.0 * i as f64,
                size: 10.0,
                advance: 8.0,
                word_advance: 8.0,
                is_bold: false,
                is_italic: false,
                is_underline: false,
                is_vertical: false,
            }]
        })
        .collect()
}

fn hit_at(start: usize, end: usize, x0: f64, x1: f64, rows: &[&[&str]]) -> TableHit {
    TableHit {
        start,
        end,
        rows: rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect(),
        bbox: BoundingBox::new(x0, 500.0, x1, 800.0),
    }
}

fn hit(start: usize, end: usize, rows: &[&[&str]]) -> TableHit {
    hit_at(start, end, 230.0, 400.0, rows)
}

fn render(n: usize, hits: &[TableHit]) -> String {
    render_with_tables(&lines(n), hits, 792.0, None)
}

/// The second hit holds the whole two-line label, the first only its tail:
/// the merged row keeps the whole label.
#[test]
fn fuller_label_of_the_second_hit_is_kept() {
    let a = hit(0, 2, &[&["Alimentation", "47,9", "1,0"], &["Carburants", "17,8", "0,7"], &["(y c. pharmacie)", "220,1", "0,8"]]);
    let b = hit(2, 4, &[&["Magasins non alim. (y c. pharmacie)", "220,1", "0,8"], &["Habillement", "36,7", "0,2"], &["Autres", "21,0", "4,2"]]);
    let md = render(5, &[a, b]);
    assert!(md.contains("| Habillement | 36,7 | 0,2 |"), "hits not merged:\n{md}");
    assert!(md.contains("| Magasins non alim. (y c. pharmacie) | 220,1 | 0,8 |"), "label head lost:\n{md}");
}

/// A number is no label tail: `112` and `12` are different rows.
#[test]
fn number_suffix_is_no_shared_row() {
    let a = hit(0, 2, &[&["X", "1", "2"], &["Y", "3", "4"], &["Total", "112", "5"]]);
    let b = hit(2, 4, &[&["Total", "12", "5"], &["Z", "6", "7"], &["W", "8", "9"]]);
    let md = render(5, &[a, b]);
    assert!(!md.contains("| Z | 6 | 7 |"), "different rows merged:\n{md}");
}

/// Only the first shared row may hold a label tail; a later shared row must
/// match whole.
#[test]
fn label_tail_on_a_later_shared_row_is_no_match() {
    let a = hit(0, 2, &[&["X", "1", "2"], &["Alimentation", "47,9", "1,0"], &["Autres services", "3,0", "4,0"]]);
    let b = hit(1, 4, &[&["Alimentation", "47,9", "1,0"], &["services", "3,0", "4,0"], &["Z", "6,0", "7,0"]]);
    let md = render(5, &[a, b]);
    assert!(!md.contains("| Z | 6,0 | 7,0 |"), "rows with different labels merged:\n{md}");
}

/// On different grids the merged table takes the second hit's cells, so a
/// label tail would drop the first hit's label head: no merge.
#[test]
fn label_tail_across_different_grids_is_no_match() {
    let a = hit(0, 2, &[&["Alimentation 47,9", "1,0"], &["Magasins non alim. (y c. pharmacie) 220,1", "0,8"], &["Carburants 17,8", "0,7"]]);
    let b = hit(1, 3, &[&["(y c. pharmacie)", "220,1", "0,8"], &["Carburants", "17,8", "0,7"], &["Habillement", "36,7", "0,2"]]);
    let md = render(4, &[a, b]);
    assert!(!md.contains("Habillement |"), "label head dropped by a merge:\n{md}");
    assert!(md.contains("Magasins non alim."), "{md}");
}

/// Side-by-side panels (x-disjoint) are separate tables even when a row of
/// one repeats a row of the other.
#[test]
fn x_disjoint_hits_do_not_merge() {
    let left = hit_at(0, 2, 40.0, 200.0, &[&["A", "1"], &["B", "2"], &["Ensemble", "100,0"]]);
    let right = hit_at(2, 4, 300.0, 500.0, &[&["Ensemble", "100,0"], &["C", "3"], &["D", "4"]]);
    let md = render(5, &[left, right]);
    let blocks = md.lines().filter(|l| l.starts_with("| ---")).count();
    assert_eq!(blocks, 2, "side-by-side panels merged:\n{md}");
    assert_eq!(md.matches("| Ensemble | 100,0 |").count(), 2, "a panel lost its row:\n{md}");
}

/// A hit that ends on the first hit's last line continues nothing.
#[test]
fn hit_ending_with_the_first_does_not_merge() {
    let a = hit(0, 3, &[&["A", "1"], &["B", "2"], &["C", "3"], &["D", "4"]]);
    let b = hit(2, 3, &[&["C", "3"], &["D", "4"], &["E", "5"]]);
    let md = render(4, &[a, b]);
    assert!(!md.contains("| E | 5 |"), "nested hit merged:\n{md}");
}

/// Empty rows are no shared rows.
#[test]
fn empty_shared_rows_do_not_merge() {
    let a = hit(0, 2, &[&["a", "1"], &["b", "2"], &["", ""]]);
    let b = hit(2, 4, &[&["", ""], &["x", "7"], &["y", "8"]]);
    let md = render(5, &[a, b]);
    assert!(!md.contains("| y | 8 |"), "merged on an empty row:\n{md}");
}

/// A shared row with a value the other hit lacks is a different row.
#[test]
fn extra_value_in_shared_row_does_not_merge() {
    let a = hit(0, 1, &[&["A", "1"], &["Ensemble", "100"]]);
    let b = hit(1, 3, &[&["Ensemble", "100", "42"], &["C", "3", "9"], &["D", "4", "8"]]);
    let md = render(4, &[a, b]);
    assert!(!md.contains("| C | 3 | 9 |"), "rows with different values merged:\n{md}");
}

/// When several overlaps match, the longest shared run wins: no shared row
/// is emitted twice.
#[test]
fn longest_shared_run_wins() {
    let a = hit(0, 2, &[&["A", "1"], &["Autres", "0"], &["Autres", "0"]]);
    let b = hit(1, 3, &[&["Autres", "0"], &["Autres", "0"], &["Z", "9"]]);
    let md = render(4, &[a, b]);
    assert!(md.contains("| Z | 9 |"), "hits not merged:\n{md}");
    assert_eq!(md.matches("| Autres | 0 |").count(), 2, "shared row emitted twice:\n{md}");
}

/// When the first hit has the finer grid, its shared row stays as it is: the
/// second hit's fused cell is not copied over the label.
#[test]
fn fused_cell_of_the_coarser_second_hit_is_not_copied() {
    let a = hit(0, 1, &[&["X", "1,0", "2,0"], &["Alimentation", "47,9", "1,0"]]);
    let b = hit(1, 3, &[&["Alimentation 47,9", "1,0"], &["Carburants 17,8", "0,7"], &["Habillement 36,7", "0,2"]]);
    let md = render(4, &[a, b]);
    assert!(md.contains("Habillement 36,7"), "hits not merged:\n{md}");
    assert!(md.contains("| Alimentation | 47,9 | 1,0 |"), "shared row altered:\n{md}");
}
/// The merged table owns every line of both hits, across the union of their
/// boxes: no source line of either hit is rendered again as loose text.
#[test]
fn merged_table_owns_the_lines_and_box_of_both_hits() {
    let header = hit_at(0, 2, 135.0, 400.0, &[&["Population", "Part"], &["active", "d’étrangers"], &["en milliers", "en %"]]);
    let body = hit_at(2, 5, 43.0, 400.0, &[&["", "en milliers", "en %"], &["Agriculteurs", "414", "1,0"], &["Employés", "8 178", "7,0"], &["Ouvriers", "6 318", "11,9"]]);
    let md = render(6, &[header, body]);
    assert!(md.contains("| Ouvriers | 6 318 | 11,9 |"), "hits not merged:\n{md}");
    assert!(!md.contains("line"), "a line of the merged table rendered as loose text:\n{md}");
}
/// A shared row with an empty cell (a label without its value) still maps
/// onto the finer grid: the empty cell lands on an empty column.
#[test]
fn shared_row_with_an_empty_cell_merges() {
    let a = hit(0, 1, &[&["PERP 18,6", "8"], &["Produits destinés", ""]]);
    let b = hit(1, 3, &[&["Produits destinés", "", ""], &["RMC", "6,3", "3"], &["Autres contrats", "0,3", "0"]]);
    let md = render(4, &[a, b]);
    assert!(md.contains("| RMC | 6,3 | 3 |"), "hits not merged:\n{md}");
    assert_eq!(md.matches("Produits destinés").count(), 1, "shared row duplicated:\n{md}");
}
/// The column map comes from the fullest shared row: a sparse shared row
/// (`Produits destinés | |`) would map the fused label wrongly and lose the merge.
#[test]
fn column_map_comes_from_the_fullest_shared_row() {
    let a = hit(0, 2, &[&["PERP 18,6", "8"], &["Produits destinés", ""], &["Carel‑Mudel) 25,9", "11"]]);
    let b = hit(1, 4, &[&["Produits destinés", "", ""], &["Carel‑Mudel)", "25,9", "11"], &["RMC", "6,3", "3"]]);
    let md = render(5, &[a, b]);
    assert!(md.contains("| RMC | 6,3 | 3 |"), "hits not merged:\n{md}");
    assert_eq!(md.matches("Carel").count(), 1, "shared row duplicated:\n{md}");
}
