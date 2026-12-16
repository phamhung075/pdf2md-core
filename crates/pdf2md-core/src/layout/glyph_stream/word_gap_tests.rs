// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Column gaps drawn as one stretched space. Courier: every glyph is 0.6 em.

use super::super::tests_common::{pdf_page_with, rl, walk_page};
use lopdf::content::Operation;
use lopdf::Object;

const SIZE: f64 = 10.0;
const GLYPH: f64 = 6.0;
const LEFT: f64 = 50.0;

/// Runs as `(x, Tw, text)` on one baseline; the spans' texts and places.
fn walk(runs: &[(f64, f64, &str)]) -> Vec<(String, f64)> {
    let mut ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
    ];
    for &(x, tw, text) in runs {
        ops.push(Operation::new("Tm", vec![rl(1.0), rl(0.0), rl(0.0), rl(1.0), rl(x), rl(100.0)]));
        ops.push(Operation::new("Tw", vec![rl(tw)]));
        ops.push(Operation::new("Tj", vec![Object::string_literal(text.to_string())]));
    }
    ops.push(Operation::new("ET", vec![]));
    let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 400.0, 200.0]);
    walk_page(&doc, page_id).0.into_iter().map(|s| (s.text.trim_end().to_string(), s.x)).collect()
}

fn texts(runs: &[(f64, f64, &str)]) -> Vec<String> {
    walk(runs).into_iter().map(|s| s.0).collect()
}

#[test]
fn values_on_both_sides_of_a_stretched_space_stand_at_their_places() {
    let spans = walk(&[(LEFT, 3.0 * SIZE, "3.3 2.3")]);
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_eq!((spans[0].0.as_str(), spans[1].0.as_str()), ("3.3", "2.3"));
    assert!((spans[1].1 - (LEFT + 4.0 * GLYPH + 3.0 * SIZE)).abs() < 0.01, "{spans:?}");
}

#[test]
fn a_whole_row_in_one_string_is_cut_at_every_gap() {
    assert_eq!(texts(&[(LEFT, 2.0 * SIZE, "2031 4.1 5.2 6.3")]), ["2031", "4.1", "5.2", "6.3"]);
}

#[test]
fn a_leading_blank_stays_and_the_later_gap_is_cut() {
    let spans = walk(&[(LEFT, 2.0 * SIZE, " 13.1 14.2")]);
    assert_eq!(spans.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), [" 13.1", "14.2"]);
    assert!((spans[0].1 - LEFT).abs() < 0.01, "{spans:?}");
}

#[test]
fn decimal_values_are_cut_at_a_narrow_column_gap() {
    assert_eq!(texts(&[(LEFT, 0.4 * SIZE, "130.8 130.5 -1.2")]), ["130.8", "130.5", "-1.2"]);
}

#[test]
fn a_narrow_row_may_open_with_a_year() {
    assert_eq!(texts(&[(LEFT, 0.6 * SIZE, "2031 4.1 5.2")]), ["2031", "4.1", "5.2"]);
}

#[test]
fn a_thousands_space_inside_a_narrow_row_is_kept() {
    assert_eq!(texts(&[(LEFT, 0.6 * SIZE, "1 234.5 6.7")]), ["1 234.5", "6.7"]);
}

#[test]
fn whole_numbers_in_a_narrow_run_stay_together() {
    assert_eq!(texts(&[(LEFT, 0.4 * SIZE, "01 23 45 67")]), ["01 23 45 67"]);
}

#[test]
fn words_with_generous_justification_stay_together() {
    assert_eq!(texts(&[(LEFT, 0.8 * SIZE, "the last line")]), ["the last line"]);
    assert_eq!(texts(&[(LEFT, 0.4 * SIZE, "rose 3.3 to 4.1")]), ["rose 3.3 to 4.1"]);
}

#[test]
fn a_space_between_thousands_is_no_gap() {
    for number in ["1 000", "12 345 678", "1 234.5", "-12 345,6"] {
        assert_eq!(texts(&[(LEFT, 0.4 * SIZE, number)]), [number]);
    }
}

#[test]
fn a_label_spread_over_its_column_stays_whole() {
    assert_eq!(texts(&[(LEFT, 2.0 * SIZE, "Large Manufacturing")]), ["Large Manufacturing"]);
    assert_eq!(texts(&[(LEFT, 2.0 * SIZE, "14. Where to find help")]), ["14. Where to find help"]);
}

#[test]
fn a_label_and_its_values_are_cut_apart() {
    assert_eq!(texts(&[(LEFT, 2.0 * SIZE, "All goods 4.1 - ..")]), ["All goods", "4.1", "-", ".."]);
}

#[test]
fn a_decimal_without_its_zero_is_a_value() {
    assert_eq!(texts(&[(LEFT, 2.0 * SIZE, "61,188 ,919 .75")]), ["61,188", ",919", ".75"]);
}

/// A run drawn from inside the cell before it was always cut at every blank,
/// so each header word lands over its own column.
#[test]
fn a_run_that_starts_on_earlier_ink_is_cut_before_words_too() {
    let runs = [(LEFT, 0.0, "Loadings"), (LEFT + 2.0 * GLYPH, 5.0 * SIZE, " Extraction Reliability")];
    let cells: Vec<String> = texts(&runs).into_iter().filter(|t| !t.trim().is_empty()).collect();
    assert_eq!(cells, ["Loadings", "Extraction", "Reliability"]);
}

#[test]
fn running_text_with_numbers_stays_whole_at_any_spacing() {
    for text in [
        "opened in 1931 by the council",
        "the bridge opened in 1931",
        "on 12 May 2031 at noon",
        "until 12 May 2031",
        "rose from 3.5 to 4.1",
        "prices rose by 4.1",
        "Model 40 pump",
        "12 345 units",
        "3 + 4 = 7 and x - 2 = 5",
        "2 Results of 2031",
        "the years 2030, 2031, 2032,",
        "values were 2.5, 3.1, 4.7",
        "between 2.1 and 3.4 5.6",
        "the loss was - 2.5",
        "12.05.2031 14.30",
    ] {
        for em in [1.2, 3.0] {
            assert_eq!(texts(&[(LEFT, em * SIZE, text)]), [text], "{em} em");
        }
    }
}

#[test]
fn grouped_whole_numbers_stay_whole_at_any_spacing() {
    for text in ["030 123 45 67", "61 1904 3002 3457", "1 234 567,89", "1 234,50"] {
        assert_eq!(texts(&[(LEFT, 1.5 * SIZE, text)]), [text]);
    }
}

#[test]
fn thousands_groups_stay_together_in_a_wide_row() {
    assert_eq!(texts(&[(LEFT, 1.4 * SIZE, "2011 1 234,50 2 345,60")]), ["2011", "1 234,50", "2 345,60"]);
}

/// A row of values drawn with the text matrix `(a, b, c, d)`.
fn turned(m: [f64; 4]) -> Vec<String> {
    let ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
        Operation::new("Tm", vec![rl(m[0]), rl(m[1]), rl(m[2]), rl(m[3]), rl(200.0), rl(100.0)]),
        Operation::new("Tw", vec![rl(2.0 * SIZE)]),
        Operation::new("Tj", vec![Object::string_literal("3.3 2.3 4.1")]),
        Operation::new("ET", vec![]),
    ];
    let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 400.0, 200.0]);
    walk_page(&doc, page_id).0.into_iter().map(|s| s.text).collect()
}

#[test]
fn only_level_text_read_left_to_right_is_cut() {
    assert_eq!(turned([1.0, 0.0, 0.0, 1.0]).len(), 3);
    let (c, s) = (0.985, 0.174);
    for m in [[-1.0, 0.0, 0.0, -1.0], [c, s, -s, c], [0.0, 1.0, -1.0, 0.0]] {
        assert_eq!(turned(m), ["3.3 2.3 4.1"], "{m:?}");
    }
}

/// `Tw` applies to the one-byte code 32 only (PDF 32000-1 9.3.3): in a font
/// of two-byte codes the words stand a plain space apart.
#[test]
fn two_byte_codes_are_not_cut() {
    let cmap = b"1 begincodespacerange <0000> <ffff> endcodespacerange 1 beginbfrange <0000> <00ff> <0000> endbfrange";
    let cm = crate::text_extract::parse_cmap(cmap).expect("cmap");
    let codec = crate::text_extract::Codec::CMap(cm, None, crate::glyph_data::PuaFamily::Unknown);
    let bytes: Vec<u8> = "3.3 2.3 4.1".bytes().flat_map(|b| [0, b]).collect();
    let pieces = super::wide_word_spaced_pieces(&codec, &bytes, 2.0 * SIZE, 1.0, SIZE);
    assert_eq!(pieces.and_then(|p| super::pieces_to_place(&codec, &bytes, p, false, true, 2.0)), None);
}

#[test]
fn values_with_table_marks_are_cut_like_plain_ones() {
    let cells = ["Goods", "4.1", "2.5a", "(3.6)", "n/a", "7.5%"];
    assert_eq!(texts(&[(LEFT, 3.0 * SIZE, &cells.join(" "))]), cells);
}

#[test]
fn no_thousands_space_is_three_ems_wide() {
    assert_eq!(texts(&[(LEFT, 3.0 * SIZE, "3 120.5 118.2")]), ["3", "120.5", "118.2"]);
}
