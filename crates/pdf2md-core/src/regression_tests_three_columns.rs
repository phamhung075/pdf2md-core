//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Justified prose set in columns whose glyphs are each drawn on their own
//! (synthetic placeholder text, the run geometry of a statistical report:
//! a producer that kerns every glyph of a justified line apart in one TJ
//! array, so each glyph is a text run of its own). The columns
//! run on their own baselines, so a visual line of the page holds the rows of
//! the columns that happen to share one baseline. The page must read column
//! by column, never row by row across the gutters.

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 9.0;
const TOP_Y: f64 = 730.0;
const LEADING: f64 = 13.0;
const LINES: usize = 30;
/// Column width and the gap between columns (about 2.4 em).
const MEASURE: f64 = 152.0;
const GUTTER: f64 = 22.0;
const LEFT_X: f64 = 53.0;

const POOLS: [[&str; 8]; 3] = [
    ["amber", "basalt", "cobalt", "dolomite", "emerald", "feldspar", "garnet", "hematite"],
    ["badger", "camel", "dingo", "egret", "ferret", "gecko", "heron", "jackal"],
    ["danube", "elbe", "ganges", "indus", "jordan", "loire", "mekong", "oder"],
];
const FILLERS: [&str; 5] = ["of", "the", "and", "to", "in"];

fn width(s: &str) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * SIZE / 1000.0
}

/// Words of line `line` of a column (a pool word, then a filler, in turn)
/// that fit the measure with normal spaces.
fn line_words(pool: &[&'static str], line: usize) -> Vec<&'static str> {
    let word = |k: usize| if k % 2 == 0 { pool[(k / 2) % pool.len()] } else { FILLERS[(k / 2) % FILLERS.len()] };
    let mut out: Vec<&'static str> = Vec::new();
    let mut k = line * 5;
    while out.is_empty() || width(&out.join(" ")) + width(" ") + width(word(k)) < MEASURE {
        out.push(word(k));
        k += 1;
    }
    out
}

/// Kerning (thousandths of an em) the producer puts between two glyphs of
/// a word: tiny, but it ends a text run at every glyph.
const GLYPH_KERN: f64 = -12.0;

/// Draw one line glyph by glyph, as a TJ array that kerns every glyph apart;
/// a `justified` line stretches each word space so it fills the measure.
fn glyph_line(out: &mut String, words: &[&str], x0: f64, y: f64, justified: bool) {
    let text = words.join(" ");
    let glyphs = text.chars().count();
    let kerned = GLYPH_KERN.abs() * SIZE / 1000.0 * (glyphs - 1) as f64;
    let room = if justified { MEASURE - width(&text) - kerned } else { 0.0 };
    let stretch = room / (words.len().max(2) - 1) as f64;
    let space_kern = GLYPH_KERN - stretch * 1000.0 / SIZE;
    let mut tj = String::new();
    for c in text.chars() {
        let kern = if c == ' ' { space_kern } else { GLYPH_KERN };
        tj.push_str(&format!("({}) {kern:.1} ", pdf_string(&c.to_string())));
    }
    out.push_str(&format!("BT /F1 {SIZE} Tf 1 0 0 1 {x0:.2} {y:.2} Tm [{tj}] TJ ET\n"));
}

/// Extra space a paragraph break adds under the paragraph's last line.
const PARAGRAPH_GAP: f64 = LEADING / 2.0;

/// `columns` justified columns; column `c` starts `offsets[c]` points below
/// the top baseline, so rows of different columns share a baseline only when
/// their offsets agree. A paragraph of column `c` ends after each line of
/// `breaks[c]` (a short last line, then `PARAGRAPH_GAP`), which shifts the
/// column's rows against its neighbours' from there on.
fn column_page(columns: usize, offsets: &[f64], breaks: &[&[usize]]) -> String {
    let mut out = String::new();
    for c in 0..columns {
        let x0 = LEFT_X + c as f64 * (MEASURE + GUTTER);
        let mut y = TOP_Y - offsets[c];
        for i in 0..LINES {
            let mut words = line_words(&POOLS[c], i);
            let ends = breaks.get(c).is_some_and(|b| b.contains(&i));
            if ends {
                words.truncate(words.len() / 2);
            }
            glyph_line(&mut out, &words, x0, y, !ends);
            y -= LEADING + if ends { PARAGRAPH_GAP } else { 0.0 };
        }
    }
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// Column of every pool word of the markdown, in reading order.
fn column_sequence(md: &str) -> Vec<usize> {
    md.split(|c: char| !c.is_alphabetic())
        .filter_map(|w| POOLS.iter().position(|p| p.contains(&w)))
        .collect()
}

fn assert_column_order(md: &str, columns: usize) {
    let seq = column_sequence(md);
    for c in 0..columns {
        assert!(seq.contains(&c), "column {c} missing:\n{md}");
    }
    assert!(seq.windows(2).all(|p| p[0] <= p[1]), "columns read interleaved, not one after the other:\n{md}");
}

#[test]
fn three_staggered_glyph_columns_read_column_by_column() {
    // The middle column sits half a leading lower than its neighbours (the
    // census report shape): its rows never share a baseline with theirs.
    let md = convert(column_page(3, &[0.0, LEADING / 2.0, 0.0], &[]));
    assert_column_order(&md, 3);
}

#[test]
fn three_aligned_glyph_columns_read_column_by_column() {
    let md = convert(column_page(3, &[0.0, 0.0, 0.0], &[]));
    assert_column_order(&md, 3);
}

#[test]
fn two_aligned_glyph_columns_read_column_by_column() {
    let md = convert(column_page(2, &[0.0, 0.0], &[]));
    assert_column_order(&md, 2);
}

#[test]
fn two_staggered_glyph_columns_read_column_by_column() {
    let md = convert(column_page(2, &[0.0, LEADING / 2.0], &[]));
    assert_column_order(&md, 2);
}

#[test]
fn three_glyph_columns_shifted_by_paragraph_breaks_read_column_by_column() {
    // All three columns start on one baseline; their paragraphs end at
    // different lines, so which columns share a row changes down the page
    // (the census report's three-column pages).
    let md = convert(column_page(3, &[0.0, 0.0, 0.0], &[&[9, 21], &[5, 13], &[17]]));
    assert_column_order(&md, 3);
}

#[test]
fn two_glyph_columns_shifted_by_paragraph_breaks_read_column_by_column() {
    let md = convert(column_page(2, &[0.0, 0.0], &[&[9, 21], &[5, 13]]));
    assert_column_order(&md, 2);
}
