// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Notes printed under a table (`1. Montant maximal …`, `Champ :`, `Source :`)
//! end the table: they render as prose after it, not as table rows.

use super::render_with_tables;
use super::TableHit;
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

pub(super) fn span(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: 10.0,
        advance: 6.0 * text.chars().count() as f64,
        word_advance: 6.0 * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// One visual line per row: cells at x = 50, 250, 330.
pub(super) fn page(rows: &[&[&str]]) -> Vec<Vec<Span>> {
    let xs = [50.0, 250.0, 330.0];
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let y = 700.0 - 12.0 * i as f64;
            r.iter().zip(xs).filter(|(c, _)| !c.is_empty()).map(|(c, x)| span(c, x, y)).collect()
        })
        .collect()
}

pub(super) fn hit_of(rows: &[&[&str]]) -> TableHit {
    TableHit {
        start: 0,
        end: rows.len() - 1,
        rows: rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect(),
        bbox: BoundingBox::new(50.0, 600.0, 400.0, 710.0),
    }
}

pub(super) fn pipe_text(md: &str) -> String {
    md.lines().filter(|l| l.trim_start().starts_with('|')).collect::<Vec<_>>().join("\n")
}

pub(super) fn prose_text(md: &str) -> String {
    md.lines().filter(|l| !l.trim_start().starts_with('|')).collect::<Vec<_>>().join("\n")
}

const MINIMA: &[&[&str]] = &[
    &["Au 1er avril 2019", "Montants", "Plafonds"],
    &["Revenu de solidarité active (RSA)", "559,74", "559,74"],
    &["Allocation veuvage (AV)", "616,65", "770,82"],
    &["1. Montant maximal sur un mois «", "moyen » calculé (365 jours/12) pour", ""],
    &["l’ADA, l’ATA, l’ASS et l’AER‑R.", "2. Le montant et le plafond sont majorés", ""],
    &["Source : Législation.", "", ""],
];

/// The footnote block under the table is prose: none of its words sit in a
/// table cell, every data row stays in the table.
#[test]
fn footnote_rows_under_a_table_render_as_prose() {
    let md = render_with_tables(&page(MINIMA), &[hit_of(MINIMA)], 792.0, None);
    let table = pipe_text(&md);
    let prose = prose_text(&md);
    assert!(table.contains("Allocation veuvage (AV)"), "data row left the table:\n{md}");
    for note in ["Montant maximal", "l’ADA", "Le montant et le plafond", "Source : Législation."] {
        assert!(!table.contains(note), "note `{note}` rendered inside the table:\n{md}");
        assert!(prose.contains(note), "note `{note}` lost:\n{md}");
    }
}

/// A `Champ :` label line ends the table the same way.
#[test]
fn champ_label_row_ends_the_table() {
    let rows: &[&[&str]] = &[
        &["", "2017", "2018"],
        &["Patrimoine brut", "250,1", "253,4"],
        &["Patrimoine net", "200,3", "201,9"],
        &["Champ : ménages y c. entreprises individuelles.", "", ""],
    ];
    let md = render_with_tables(&page(rows), &[hit_of(rows)], 792.0, None);
    assert!(pipe_text(&md).contains("Patrimoine net"), "data row left the table:\n{md}");
    assert!(!pipe_text(&md).contains("Champ"), "note rendered inside the table:\n{md}");
    assert!(prose_text(&md).contains("Champ : ménages"), "note lost:\n{md}");
}

/// A numbered category with values is a data row, not a footnote.
#[test]
fn numbered_data_rows_stay_in_the_table() {
    let rows: &[&[&str]] = &[
        &["Secteur", "2017", "2018"],
        &["Total", "100,0", "100,0"],
        &["1. Agriculture", "12,5", "13,0"],
        &["2. Industrie", "20,1", "19,8"],
    ];
    let md = render_with_tables(&page(rows), &[hit_of(rows)], 792.0, None);
    let table = pipe_text(&md);
    assert!(table.contains("1. Agriculture") && table.contains("2. Industrie"), "numbered data row left the table:\n{md}");
}

/// A hit made only of note lines (the notes under a chart or a table the
/// detector cut above them) is no table at all.
#[test]
fn hit_of_only_note_rows_renders_as_prose() {
    let rows: &[&[&str]] = &[
        &["1. Corrigée des variations climatiques.", "", ""],
        &["Champ : France métropolitaine pour les années 2010 et antérieures.", "", ""],
    ];
    let md = render_with_tables(&page(rows), &[hit_of(rows)], 792.0, None);
    assert!(pipe_text(&md).is_empty(), "notes rendered as a table:\n{md}");
    assert!(prose_text(&md).contains("Corrigée des variations") && prose_text(&md).contains("Champ : France"), "notes lost:\n{md}");
}
