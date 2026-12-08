//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Two justified prose columns read side by side (synthetic placeholder
//! text, one run per line). A stretch of the right column's lines is drawn as
//! several runs each, cut where a justified producer stretched the word
//! spacing (the run geometry of a yearbook page): read alone, the column must
//! still render as
//! prose, never as a table of sentence fragments. A box heading printed under
//! the left column only, clear of both columns, heads the full-width box below
//! the columns: it is read after the right column, not between the columns
//! (where it would cut the paragraph that runs on from the left column into
//! the right one).

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 9.0;
const BOX_SIZE: f64 = 7.5;
const HEADING_SIZE: f64 = 10.0;
const LEFT_X: f64 = 51.0;
const LEFT_RIGHT: f64 = 222.5;
const RIGHT_X: f64 = 238.0;
const RIGHT_RIGHT: f64 = 411.0;
const TOP_Y: f64 = 640.0;
const LEADING: f64 = 10.5;
const LINES: usize = 30;
/// First right column line drawn as the runs of `SPLIT_ROWS`.
const SPLIT_FIRST: usize = 3;
/// The box heading sits this far below the columns' last baseline.
const BOX_GAP: f64 = 30.0;
const BOX_LINES: usize = 3;

const MINERALS: [&str; 12] = [
    "amber", "basalt", "cobalt", "dolomite", "emerald", "feldspar", "garnet", "hematite", "iolite", "jasper",
    "kyanite", "marble",
];
const ANIMALS: [&str; 12] = [
    "badger", "camel", "dingo", "egret", "ferret", "gecko", "heron", "ibis", "jackal", "koala", "lemur", "marten",
];
const BOX_HEADING: &str = "Definitions";
const BOX_TEXT: &str = "Sample term : a placeholder entry of the definitions box printed across the page.";

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// Short words of running prose, between the pool's words.
const FILLERS: [&str; 5] = ["of", "the", "and", "to", "in"];

/// Words of line `line` of a column (a pool word, then a filler, in turn),
/// filling `measure` points; every fourth line ends its sentence.
fn line_words(pool: &[&str], line: usize, measure: f64) -> Vec<String> {
    let word = |k: usize| if k % 2 == 0 { pool[(k / 2) % pool.len()] } else { FILLERS[(k / 2) % FILLERS.len()] };
    let mut out: Vec<String> = Vec::new();
    let mut k = line * 7;
    while out.is_empty() || width(&out.join(" "), SIZE) + width(word(k), SIZE) + 3.0 < measure {
        out.push(word(k).to_string());
        k += 1;
    }
    if line % 4 == 3 {
        if let Some(last) = out.last_mut() {
            last.push('.');
        }
    }
    out
}

/// The right column's split lines, as a yearbook's justified producer draws
/// them: runs `x advance text` (placeholder letters; digits, spaces and
/// punctuation kept), cut wherever the producer stretched a gap, mid-word
/// too, each scaled to its advance.
const SPLIT_ROWS: [&str; 9] = [
    "238.1 17.5 lore|255.9 51.0 mip su mdolorsi|307.9 29.5 tam 21,3|338.0 2.5  |340.5 69.5 % et 2070. Conse,|411.0 2.5  ",
    "238.1 146.1 ct etur ad ipiscinge litse dd 20 o 64|395.1 2.5  |397.8 13.0 eiu|411.0 2.5  ",
    "238.1 26.5 smodtem|266.5 75.0 por incididun tu tla|352.2 41.5 bor ee 50,0|400.2 2.5  |403.0 8.0 %|411.0 2.5  ",
    "238.1 34.5 td 2070.",
    "247.1 49.5 Olore ma G|301.1 3.0 n|304.1 95.0 aali, qu aloremipsu mdol|408.0 3.0 -",
    "238.1 104.0 orsita metconse ct eturadip|348.3 2.5  |351.0 22.0 : is 1|375.8 4.4 ci|380.3 14.5  nge|396.2 14.5 lits|411.0 2.5  ",
    "238.1 5.0 2|243.1 5.0 0|248.1 5.0 1|253.2 5.0 8|258.2 2.5 ,|260.7 5.0  e|266.5 4.5 d|271.1 7.5  d|279.4 4.5 o|283.9 3.0 e|286.9 2.5 i|289.5 7.5  u|297.8 4.5 s|302.3 3.5 m|305.8 7.5  6|314.2 5.0 5|319.2 2.5  |321.7 4.5 o|326.2 5.0 d|331.3 3.5 t|334.8 7.5  e|343.1 5.0 m|348.1 7.5  p|356.5 2.5 o|359.0 5.0 r|364.0 3.5 i|367.5 5.5  n|373.9 4.5 c|378.4 5.0 i|383.4 3.0 d|386.4 4.5 i|391.0 3.5 d|394.5 4.5 u|399.0 5.0 n|404.0 2.5 t|406.5 4.5 u|411.0 2.5  ",
    "238.1 17.5 19,7|256.2 2.5  |258.8 138.1 % tl ab oreetdolor em a'Gnaal iqua|408.0 3.0 -",
    "238.1 28.5 loremi|266.6 2.5  |269.1 66.0 (PS), umdolo 16,2|336.1 2.5  |338.6 73.5 % rsitam etc onse ",
];

/// Draw one `SPLIT_ROWS` row at baseline `y`.
fn split_line(out: &mut String, row: &str, y: f64) {
    for run in row.split('|') {
        let mut f = run.splitn(3, ' ');
        let (Some(x), Some(adv), Some(s)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let (x, adv): (f64, f64) = (x.parse().expect("x"), adv.parse().expect("advance"));
        let scale = 100.0 * adv / width(s, SIZE).max(f64::EPSILON);
        out.push_str(&format!(
            "BT /F1 {SIZE} Tf {scale:.2} Tz 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n",
            pdf_string(s)
        ));
    }
}

/// One line of a column drawn as a single run.
fn line(out: &mut String, words: &[String], x0: f64, y: f64) {
    out.push_str(&text("F1", SIZE, x0, y, &words.join(" ")));
}

fn two_column_page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", 16.0, LEFT_X, 700.0, "3.2 Minerals and animals"));
    for i in 0..LINES {
        let y = TOP_Y - i as f64 * LEADING;
        // The left column's last line runs on into the right column's first.
        let mut left = line_words(&MINERALS, i, LEFT_RIGHT - LEFT_X);
        if i == LINES - 1 {
            if let Some(last) = left.last_mut() {
                last.retain(|c| c != '.');
            }
        }
        line(&mut out, &left, LEFT_X, y);
        let right = line_words(&ANIMALS, i, RIGHT_RIGHT - RIGHT_X);
        if let Some(row) = i.checked_sub(SPLIT_FIRST).and_then(|k| SPLIT_ROWS.get(k)) {
            split_line(&mut out, row, y);
        } else {
            line(&mut out, &right, RIGHT_X, y);
        }
    }
    let bottom = TOP_Y - (LINES - 1) as f64 * LEADING;
    out.push_str(&text("F2", HEADING_SIZE, LEFT_X + 5.0, bottom - BOX_GAP, BOX_HEADING));
    for k in 0..BOX_LINES {
        let y = bottom - BOX_GAP - 12.0 - 9.0 * k as f64;
        out.push_str(&text("F1", BOX_SIZE, LEFT_X, y, BOX_TEXT));
    }
    out
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn has_any(line: &str, words: &[&str]) -> bool {
    words.iter().any(|w| line.contains(w))
}

#[test]
fn prose_column_with_split_lines_renders_as_prose() {
    let md = convert(two_column_page());
    // The page holds no table at all.
    let row = md.lines().find(|l| l.trim_start().starts_with('|'));
    assert!(row.is_none(), "a prose column was rendered as a table of sentence fragments: {row:?}\n{md}");
}

#[test]
fn box_heading_under_one_column_is_read_after_both_columns() {
    let md = convert(two_column_page());
    let lines: Vec<&str> = md.lines().collect();
    let heading = lines.iter().position(|l| l.contains(BOX_HEADING)).expect("box heading present");
    let last_right = lines.iter().rposition(|l| has_any(l, &ANIMALS)).expect("right column present");
    let first_box = lines.iter().position(|l| l.contains("Sample term")).expect("box text present");
    assert!(
        heading > last_right && heading < first_box,
        "the box heading must sit between the right column and its box:\n{md}"
    );
}
