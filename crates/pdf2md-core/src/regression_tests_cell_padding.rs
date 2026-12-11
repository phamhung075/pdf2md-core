// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Table cells drawn as text objects that open with padding spaces.
//!
//! A statistics producer (a monthly construction release) right-aligns each
//! value by drawing its cell as one text object that starts with a run of
//! spaces and a large `TJ` kern: `[( ) -3557.4 (3) 5.3 (8) -2.6 (0) 5.3 (.)
//! -28.7 (9)] TJ`. A cell's object starts well left of its value, so its
//! padding spaces lie on top of the previous cell's digits. Where a padding
//! space began a fraction of a point right of a digit's origin, sorting the
//! line by x put it between that digit and the next one: `380.9` read
//! `3 80.9`. The same producer draws a bold row's cell as `( 589)` with a
//! five-em word spacing (`Tw`), so the value sits a column right of where its
//! string starts; the whole string was one span at the space's origin, ahead
//! of the previous cell, and the row read `5891,281.7 | .2`. All content is
//! synthetic.

use super::regression_tests_common::*;
use super::*;

/// Body size of the table (the `Tm` scale; the font is set at `1 Tf`).
const SIZE: f64 = 7.0;
/// Helvetica advances, 1/1000 em.
const DIGIT_W: f64 = 556.0;
const POINT_W: f64 = 278.0;
const SPACE_W: f64 = 278.0;
/// Left edge of the label column and right edge of the first value column.
const LEFT: f64 = 60.0;
const FIRST_RIGHT: f64 = 230.0;
/// Column pitch of the value columns.
const PITCH: f64 = 45.0;
/// Baseline of the first row and the row pitch.
const TOP_BASELINE: f64 = 640.0;
const ROW_PITCH: f64 = 11.0;
/// How far right of the previous value's first glyph origin a cell's padding
/// space starts (the producer's offset on the real page).
const PAD_INTO_GLYPH: f64 = 0.16;
/// Kerns between the glyphs of a value, as the producer writes them.
const GLYPH_KERN: f64 = 5.3;

const LABELS: [&str; 6] = ["October", "November", "December", "January", "February", "March"];
const VALUES: [[&str; 4]; 6] = [
    ["126.9", "380.9", "118.9", "155.5"],
    ["195.5", "359.1", "114.0", "132.3"],
    ["119.3", "364.4", "114.0", "151.0"],
    ["100.2", "362.0", "113.7", "134.5"],
    ["113.7", "369.8", "113.5", "140.4"],
    ["121.8", "382.2", "114.1", "135.5"],
];

/// Width of a value string in points.
fn width(v: &str) -> f64 {
    v.chars().map(|c| if c.is_ascii_digit() { DIGIT_W } else { POINT_W }).sum::<f64>() / 1000.0 * SIZE
}

/// Right edge of value column `c`.
fn col_right(c: usize) -> f64 {
    FIRST_RIGHT + PITCH * c as f64
}

/// A value's glyphs as separate `TJ` elements with small kerns between them.
fn per_glyph(v: &str) -> String {
    let parts: Vec<String> = v.chars().map(|c| format!("({c})")).collect();
    parts.join(&format!(" {GLYPH_KERN} "))
}

fn label(y: f64, text: &str) -> String {
    format!("BT /F1 1 Tf {SIZE} 0 0 {SIZE} {LEFT} {y} Tm ({} . . . . . . . .) Tj ET\n", pdf_string(text))
}

/// One row: every cell is an object that opens with a padding space starting
/// just right of the previous value's first glyph origin, then kerns to its own
/// right-aligned value.
fn padded_row(y: f64, text: &str, values: &[&str; 4]) -> String {
    let mut out = label(y, text);
    let mut prev_origin = FIRST_RIGHT - PITCH;
    for (c, v) in values.iter().enumerate() {
        let origin = col_right(c) - width(v);
        let start = prev_origin + PAD_INTO_GLYPH;
        let kern = -(origin - start - SPACE_W / 1000.0 * SIZE) / SIZE * 1000.0;
        out.push_str(&format!(
            "BT /F1 1 Tf {SIZE} 0 0 {SIZE} {start:.3} {y} Tm [( ) {kern:.1} {}] TJ ET\n",
            per_glyph(v)
        ));
        prev_origin = origin;
    }
    out
}

fn convert_page(content: &str) -> String {
    convert_pdf_bytes_to_markdown(&synth_pages_pdf(&[content.to_string()]), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn table_rows(md: &str) -> Vec<Vec<String>> {
    parse_gfm_tables(md).into_iter().flatten().collect()
}

#[test]
fn a_cell_padding_space_on_a_previous_value_does_not_split_it() {
    let content: String = LABELS
        .iter()
        .zip(VALUES.iter())
        .enumerate()
        .map(|(i, (l, v))| padded_row(TOP_BASELINE - ROW_PITCH * i as f64, l, v))
        .collect();
    let md = convert_page(&content);
    let rows = table_rows(&md);
    for (l, values) in LABELS.iter().zip(VALUES.iter()) {
        let row = rows
            .iter()
            .find(|r| r.first().is_some_and(|c| c.starts_with(l)))
            .unwrap_or_else(|| panic!("row {l} in a table:\n{md}"));
        let cells: Vec<&str> = row.iter().skip(1).map(|c| c.trim()).filter(|c| !c.is_empty()).collect();
        assert_eq!(cells, values.to_vec(), "row {l} values intact:\n{md}");
    }
}

/// Right edge of the label's first value, drawn in the label object.
const B_FIRST: &str = "1,281.7";
const B_SECOND: &str = "589.2";
/// Word spacing of the bold row's second cell, in ems: its leading space pushes
/// the value a whole column right.
const WIDE_TW_EM: f64 = 5.0;

/// A row whose label object carries the first value and whose second cell is
/// `( 589.2)` with a wide `Tw`, started left of the first value.
fn word_spaced_row(y: f64) -> String {
    let first_origin = col_right(0) - width(B_FIRST);
    let mut out = format!(
        "BT /F1 1 Tf {SIZE} 0 0 {SIZE} {LEFT} {y} Tm (Total . . . . . . . .) Tj ET\n\
         BT /F1 1 Tf {SIZE} 0 0 {SIZE} {first_origin:.3} {y} Tm ({B_FIRST}) Tj ET\n"
    );
    let second_origin = col_right(1) - width(B_SECOND);
    // The cell string starts left of the first value; its one space (plus
    // `Tw`) carries the pen to the value's right-aligned origin.
    let start = first_origin - 2.0;
    let tw = (second_origin - start) / SIZE - SPACE_W / 1000.0;
    assert!(tw > WIDE_TW_EM - 1.0, "fixture: the word spacing is column-sized");
    out.push_str(&format!(
        "BT /F1 1 Tf {SIZE} 0 0 {SIZE} {start:.3} {y} Tm {tw:.4} Tw ( {B_SECOND}) Tj 0 Tw ET\n"
    ));
    for (c, v) in ["16.8", "675.7"].iter().enumerate() {
        let origin = col_right(c + 2) - width(v);
        out.push_str(&format!("BT /F1 1 Tf {SIZE} 0 0 {SIZE} {origin:.3} {y} Tm ({v}) Tj ET\n"));
    }
    out
}

/// A plain row: label and one object per value at its right-aligned origin.
fn plain_row(y: f64, text: &str, values: &[&str; 4]) -> String {
    let mut out = label(y, text);
    for (c, v) in values.iter().enumerate() {
        let origin = col_right(c) - width(v);
        out.push_str(&format!("BT /F1 1 Tf {SIZE} 0 0 {SIZE} {origin:.3} {y} Tm ({v}) Tj ET\n"));
    }
    out
}

#[test]
fn a_word_spaced_cell_string_reads_at_its_value_not_its_leading_space() {
    let mut content: String = LABELS
        .iter()
        .zip(VALUES.iter())
        .enumerate()
        .map(|(i, (l, v))| plain_row(TOP_BASELINE - ROW_PITCH * i as f64, l, v))
        .collect();
    content.push_str(&word_spaced_row(TOP_BASELINE - ROW_PITCH * LABELS.len() as f64));
    let md = convert_page(&content);
    assert!(!md.contains("5891"), "value glued onto the previous cell:\n{md}");
    let rows = table_rows(&md);
    let row = rows
        .iter()
        .find(|r| r.first().is_some_and(|c| c.starts_with("Total")))
        .unwrap_or_else(|| panic!("Total row in a table:\n{md}"));
    let cells: Vec<&str> = row.iter().skip(1).map(|c| c.trim()).filter(|c| !c.is_empty()).collect();
    assert_eq!(cells, vec![B_FIRST, B_SECOND, "16.8", "675.7"], "Total row:\n{md}");
}

/// A moderate justification `Tw` on prose keeps the line's words as they are.
#[test]
fn justified_prose_word_spacing_still_reads_as_words() {
    const LINE: &str = "Synthetic prose is justified with a small word spacing here.";
    let content = format!(
        "BT /F1 1 Tf 10 0 0 10 72 700 Tm 0.4 Tw ({}) Tj 0 Tw ET\n",
        pdf_string(LINE)
    );
    let md = convert_page(&content);
    assert!(md.contains(LINE), "prose kept:\n{md}");
}
