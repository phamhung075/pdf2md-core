// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Offset overprint: a designed page draws a running head twice on one
//! baseline, the second copy starting about an em to the left with wider
//! tracking so that both end at the same margin (a grey ghost under the
//! visible line). Sorting the glyphs of both copies by x interleaves them
//! (`EcoEcnoonommy ay andnd …`). The line must be read once, not bold. Text
//! repeated beside itself (equal adjacent cells) and a true faux-bold
//! overstrike keep their existing reading. All content is synthetic.

use super::regression_tests_common::*;
use super::*;

const HEAD: &str = "Economy and business";
const SIZE: f64 = 9.5;
const BASELINE: f64 = 780.0;
/// Start of the visible copy and of the ghost copy that starts left of it.
const VISIBLE_X: f64 = 370.3;
const GHOST_X: f64 = 360.7;
/// Extra tracking of the ghost copy (unscaled text space, per glyph), which
/// brings its end back to the visible copy's end.
const GHOST_TC: f64 = 0.05;
const BODY: [&str; 3] = [
    "Synthetic body text explains the trade figures of the year.",
    "A second line of synthetic body prose continues the paragraph.",
    "The third line closes the synthetic paragraph on this page.",
];

/// One copy of the head, as a single `Tj` or one `TJ` element per glyph.
fn head_copy(x: f64, tc: f64, per_glyph: bool) -> String {
    let show = if per_glyph {
        let parts: Vec<String> = HEAD.chars().map(|c| format!("({})", pdf_string(&c.to_string()))).collect();
        format!("[{}] TJ", parts.join(" -1 "))
    } else {
        format!("({}) Tj", pdf_string(HEAD))
    };
    format!("BT /F1 1 Tf {tc} Tc {SIZE} 0 0 {SIZE} {x} {BASELINE} Tm {show} ET\n")
}

fn body() -> String {
    BODY.iter()
        .enumerate()
        .map(|(i, l)| format!("{}\n", tm_text(72.0, 700.0 - 14.0 * i as f64, l)))
        .collect()
}

fn convert_page(content: &str) -> String {
    convert_pdf_bytes_to_markdown(&synth_pages_pdf(&[content.to_string()]), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

#[test]
fn a_head_overprinted_by_an_offset_ghost_copy_is_read_once() {
    for per_glyph in [false, true] {
        let ghost = head_copy(GHOST_X, GHOST_TC, per_glyph);
        let visible = head_copy(VISIBLE_X, 0.0, per_glyph);
        let orders = [
            ("ghost first", format!("{ghost}{visible}{}", body())),
            ("ghost last", format!("{visible}{ghost}{}", body())),
            ("body between", format!("{ghost}{}{visible}", body())),
        ];
        for (name, content) in orders {
            let md = convert_page(&content);
            let ctx = format!("{name} per_glyph={per_glyph}");
            assert_eq!(count_occurrences(&md, HEAD), 1, "{ctx}: head once:\n{md}");
            assert!(!md.contains("**"), "{ctx}: an offset ghost is not bold:\n{md}");
            for l in BODY {
                assert_eq!(count_occurrences(&md, l), 1, "{ctx}: body kept:\n{md}");
            }
        }
    }
}

/// The same label in two cells of one row does not overlap: both stay.
#[test]
fn equal_text_side_by_side_on_one_baseline_is_kept() {
    const LABEL: &str = "Not available";
    let content = format!(
        "{}\n{}\n{}",
        tm_text(72.0, BASELINE, LABEL),
        tm_text(300.0, BASELINE, LABEL),
        body()
    );
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, LABEL), 2, "{md}");
}

/// A faux-bold overstrike (the same run redrawn a fraction of a point over)
/// still reads once, in bold.
#[test]
fn a_faux_bold_overstrike_stays_bold() {
    let content = format!("{}{}{}", head_copy(72.0, 0.0, false), head_copy(72.3, 0.0, false), body());
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, HEAD), 1, "{md}");
    assert!(md.contains(&format!("**{HEAD}**")), "{md}");
}

/// One run of `text` at `size` pt starting at `(x, y)`.
fn text_at(x: f64, y: f64, size: f64, text: &str) -> String {
    format!("BT /F1 1 Tf {size} 0 0 {size} {x} {y} Tm ({}) Tj ET\n", pdf_string(text))
}

/// The same label in two consecutive rows of a column, the second row
/// indented: the runs overlap along x but sit on different baselines. Both
/// stay.
#[test]
fn an_equal_label_on_the_next_row_is_kept() {
    const LABEL: &str = "Not available";
    const ROW_PITCH: f64 = 14.0;
    const INDENT: f64 = 12.0;
    let content = format!(
        "{}{}{}",
        text_at(72.0, 600.0, 11.0, LABEL),
        text_at(72.0 + INDENT, 600.0 - ROW_PITCH, 11.0, LABEL),
        body()
    );
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, LABEL), 2, "{md}");
}

/// The ghost under a head can be set at another size: the copy drawn first
/// lies beneath the other whatever its size, and is dropped the same way.
#[test]
fn a_ghost_copy_at_another_size_is_read_once() {
    const VISIBLE_SIZE: f64 = 14.0;
    let content = format!("{}{}{}", head_copy(GHOST_X, 0.0, false), text_at(VISIBLE_X, BASELINE, VISIBLE_SIZE, HEAD), body());
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, HEAD), 1, "{md}");
}

/// The folio drawn on the head's baseline right after the ghost, a few ems to
/// the right, is another run: the ghost still matches the visible head, and
/// the folio stays.
#[test]
fn a_ghost_drawn_with_the_folio_on_its_baseline_is_read_once() {
    const FOLIO: &str = "47";
    const FOLIO_X: f64 = 500.0;
    let content = format!(
        "{}{}{}{}",
        head_copy(GHOST_X, GHOST_TC, false),
        text_at(FOLIO_X, BASELINE, SIZE, FOLIO),
        head_copy(VISIBLE_X, 0.0, false),
        body()
    );
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, HEAD), 1, "{md}");
    assert!(md.lines().any(|l| l.trim() == FOLIO), "{md}");
}

/// A two-digit value drawn right to left, glyph by glyph: each digit is a run
/// of its own, equal to its neighbour. Short runs are never matched, so both
/// digits stay.
#[test]
fn a_number_drawn_right_to_left_keeps_its_digits() {
    const DIGIT_PITCH: f64 = 6.1;
    let content = format!("{}{}{}", text_at(300.0 + DIGIT_PITCH, 600.0, 11.0, "0"), text_at(300.0, 600.0, 11.0, "0"), body());
    let md = convert_page(&content);
    assert!(md.contains("00"), "{md}");
}

/// A short value under an offset ghost copy (a chart label with a shadow) is
/// read once, like a long one.
#[test]
fn a_short_value_under_an_offset_ghost_is_read_once() {
    const VALUE: &str = "18%";
    const SHIFT: f64 = 4.0;
    let content = format!("{}{}{}", text_at(300.0, 600.0, 11.0, VALUE), text_at(300.0 + SHIFT, 600.0, 11.0, VALUE), body());
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, VALUE), 1, "{md}");
}

/// Text drawn right after the ghost but on another baseline (a date under
/// the head) or at another size (a large folio beside it) is another run, so
/// the ghost still matches the visible head.
#[test]
fn a_ghost_followed_by_another_line_or_size_is_read_once() {
    const AFTER_X: f64 = 472.0;
    const LINE_BELOW: f64 = 12.0;
    const FOLIO_SIZE: f64 = 18.0;
    let followers = [
        ("next line", text_at(AFTER_X, BASELINE - LINE_BELOW, SIZE, "2024")),
        ("larger folio", text_at(AFTER_X, BASELINE, FOLIO_SIZE, "47")),
    ];
    for (name, follower) in followers {
        let content =
            format!("{}{follower}{}{}", head_copy(GHOST_X, GHOST_TC, false), head_copy(VISIBLE_X, 0.0, false), body());
        let md = convert_page(&content);
        assert_eq!(count_occurrences(&md, HEAD), 1, "{name}:\n{md}");
    }
}

/// Rotated labels of neighbouring bars repeat one phrase side by side. Read
/// along their rotated baseline they are a line apart, not copies: both stay
/// (their unrotated x extents overlap and their y origins agree).
#[test]
fn equal_rotated_labels_of_neighbouring_bars_are_kept() {
    const LABEL: &str = "Total population of the region";
    const BAR_PITCH: f64 = 12.0;
    let rotated = |x: f64| format!("BT /F1 1 Tf 0 -11 11 0 {x} 400 Tm ({LABEL}) Tj ET\n");
    let md = convert_page(&format!("{}{}", rotated(200.0), rotated(200.0 + BAR_PITCH)));
    assert_eq!(count_occurrences(&md, LABEL), 2, "{md}");
}

/// A rotated axis label drawn just before the ghost, its origin on the head's
/// baseline, is not part of the ghost's run: the head still reads once.
#[test]
fn a_rotated_label_drawn_before_the_ghost_does_not_hide_it() {
    const LABEL: &str = "Q4";
    const LABEL_X: f64 = 346.0;
    let rotated = format!("BT /F1 1 Tf 0 {SIZE} -{SIZE} 0 {LABEL_X} {BASELINE} Tm ({LABEL}) Tj ET\n");
    let content = format!("{rotated}{}{}{}", head_copy(GHOST_X, GHOST_TC, false), head_copy(VISIBLE_X, 0.0, false), body());
    let md = convert_page(&content);
    assert_eq!(count_occurrences(&md, HEAD), 1, "{md}");
}
