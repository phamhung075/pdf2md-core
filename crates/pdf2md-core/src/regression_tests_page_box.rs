// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A page shows only what lies inside its visible box (`/CropBox`, else
//! `/MediaBox`). A report exported as spreads draws the whole two-page spread
//! on every page and lets the box show one half; the hidden half is not on the
//! page, so it must not reach the page's markdown, whichever text path reads
//! the page. All content is synthetic.

use super::page_box_fixture::*;

/// Width and height of one page of the spread; the spread is two pages wide.
const PAGE: f64 = 300.0;
const SQUARE: [f64; 4] = [0.0, 0.0, PAGE, PAGE];

/// Prose drawn across a spread: one `Tm`-placed line on each half.
fn prose_spread() -> String {
    tm_line(40.0, 250.0, "Left page opening words") + &tm_line(PAGE + 40.0, 250.0, "Right page closing words")
}

/// Prose drawn across a spread in the string walker's shape.
fn walker_spread() -> String {
    walker_block(40.0, 250.0, &["Left page opening words"]) + &walker_block(PAGE + 40.0, 200.0, &["Right page closing words"])
}

/// A label/value table on each half of a spread, `Tm`-placed.
fn table_spread() -> String {
    let mut s = String::new();
    let left = [("Alpha", "1,111"), ("Bravo", "2,222"), ("Charlie", "3,333"), ("Delta", "4,444")];
    let right = [("Kilo", "6,606"), ("Lima", "7,707"), ("Mike", "8,808"), ("November", "9,909")];
    for (i, ((la, lv), (ra, rv))) in left.iter().zip(right.iter()).enumerate() {
        let y = 250.0 - 14.0 * i as f64;
        s += &tm_line(30.0, y, la);
        s += &tm_line(200.0, y, lv);
        s += &tm_line(PAGE + 30.0, y, ra);
        s += &tm_line(PAGE + 200.0, y, rv);
    }
    s
}

fn assert_shows(md: &str, shown: &[&str], hidden: &[&str]) {
    for s in shown {
        assert!(md.contains(s), "visible `{s}` missing:\n{md}");
    }
    for s in hidden {
        assert!(!md.contains(s), "off-page `{s}` extracted:\n{md}");
    }
}

#[test]
fn left_page_of_a_prose_spread_reads_only_its_half() {
    let md = convert_boxed(BoxedPage::media(prose_spread(), SQUARE));
    assert_shows(&md, &["Left page opening words"], &["Right page closing"]);
}

#[test]
fn right_page_of_a_prose_spread_reads_only_its_half() {
    let md = convert_boxed(BoxedPage::media(shifted(&prose_spread(), PAGE), SQUARE));
    assert_shows(&md, &["Right page closing words"], &["Left page opening"]);
}

#[test]
fn left_page_of_a_table_spread_reads_only_its_table() {
    let md = convert_boxed(BoxedPage::media(table_spread(), SQUARE));
    assert_shows(&md, &["Alpha", "1,111", "4,444"], &["Kilo", "6,606", "9,909"]);
}

#[test]
fn right_page_of_a_table_spread_reads_only_its_table() {
    let md = convert_boxed(BoxedPage::media(shifted(&table_spread(), PAGE), SQUARE));
    assert_shows(&md, &["Kilo", "6,606", "9,909"], &["Alpha", "1,111", "4,444"]);
}

#[test]
fn crop_box_with_an_offset_origin_shows_its_own_region() {
    let crop = Some([PAGE, 0.0, 2.0 * PAGE, PAGE]);
    let media = [0.0, 0.0, 2.0 * PAGE, PAGE];
    for content in [prose_spread(), walker_spread()] {
        let md = convert_boxed(BoxedPage { content, media, crop, rotate: 0, form: None });
        assert_shows(&md, &["Right page closing words"], &["Left page opening"]);
    }
    let md = convert_boxed(BoxedPage { content: table_spread(), media, crop, rotate: 0, form: None });
    assert_shows(&md, &["Kilo", "9,909"], &["Alpha", "1,111"]);
}

#[test]
fn rotated_page_clips_to_its_cropped_region() {
    let crop = Some([PAGE, 0.0, 2.0 * PAGE, PAGE]);
    let media = [0.0, 0.0, 2.0 * PAGE, PAGE];
    for rotate in [90, 180, 270] {
        for content in [prose_spread(), walker_spread()] {
            let md = convert_boxed(BoxedPage { content, media, crop, rotate, form: None });
            assert_shows(&md, &["Right page closing words"], &["Left page opening"]);
        }
    }
}

#[test]
fn media_box_with_a_negative_origin_keeps_text_left_of_zero() {
    let media = [-PAGE / 2.0, -PAGE / 2.0, PAGE / 2.0, PAGE / 2.0];
    let content = walker_block(-120.0, 100.0, &["Negative origin words"]) + &walker_block(PAGE / 2.0 + 20.0, 60.0, &["Beyond the box"]);
    let md = convert_boxed(BoxedPage::media(content, media));
    assert_shows(&md, &["Negative origin words"], &["Beyond the box"]);
}

#[test]
fn text_above_and_below_the_box_is_off_the_page() {
    let content = tm_line(40.0, 250.0, "Body line inside")
        + &tm_line(40.0, -20.0, "Slug below the trim")
        + &tm_line(40.0, PAGE + 12.0, "Marks above the trim");
    let md = convert_boxed(BoxedPage::media(content, SQUARE));
    assert_shows(&md, &["Body line inside"], &["Slug below", "Marks above"]);
}

#[test]
fn text_straddling_the_edge_is_kept() {
    // A run that starts on the page and runs past its edge is partly visible;
    // a figure cut by the edge whose centre sits just past it is too.
    let content = tm_line(40.0, 250.0, "Body line inside")
        + &tm_line(230.0, 200.0, "Straddling the trim edge words")
        + &tm_line(PAGE - 2.0, 150.0, "7");
    let md = convert_boxed(BoxedPage::media(content, SQUARE));
    assert_shows(&md, &["Straddling the trim edge words", "7"], &[]);
}

#[test]
fn page_whose_text_all_lies_on_the_facing_page_reads_nothing() {
    // The left page of a spread whose text is all on the right half (a full
    // photograph on the left): nothing visible, so no fallback to the walker.
    let content = tm_line(PAGE + 30.0, 250.0, "Facing page heading") + &tm_line(PAGE + 30.0, 230.0, "Facing body 2024");
    let md = convert_boxed(BoxedPage::media(content, SQUARE));
    assert_shows(&md, &[], &["Facing page", "Facing body", "2024"]);
}

#[test]
fn walker_read_spread_reads_only_its_half() {
    // Lines placed by the CTM and `T*`: the string walker's page shape, which
    // cannot tell where a line lands.
    let spread = walker_block(40.0, 250.0, &["Left walker line one", "Left walker line two"])
        + &walker_block(PAGE + 40.0, 200.0, &["Right walker line one", "Right walker line two"]);
    let md = convert_boxed(BoxedPage::media(spread.clone(), SQUARE));
    assert_shows(&md, &["Left walker line one", "Left walker line two"], &["Right walker"]);
    let md = convert_boxed(BoxedPage::media(shifted(&spread, PAGE), SQUARE));
    assert_shows(&md, &["Right walker line one", "Right walker line two"], &["Left walker"]);
}

/// A label/value table ruled across both pages of a spread: every row rule
/// runs from the left page's margin to the right page's.
fn ruled_table_across_the_gutter() -> String {
    let mut s = rule(20.0, 2.0 * PAGE - 20.0, 261.0);
    for (i, (left, right)) in [("Alpha", "Kilo"), ("Bravo", "Lima"), ("Charlie", "Mike")].iter().enumerate() {
        let y = 250.0 - 16.0 * i as f64;
        s += &tm_line(30.0, y, left);
        s += &tm_line(200.0, y, &format!("{},111", i + 1));
        s += &tm_line(PAGE + 30.0, y, right);
        s += &tm_line(PAGE + 200.0, y, &format!("{},606", i + 6));
        s += &rule(20.0, 2.0 * PAGE - 20.0, y - 4.0);
    }
    s
}

#[test]
fn a_table_ruled_across_the_gutter_reads_only_this_pages_half() {
    let spread = ruled_table_across_the_gutter();
    let md = convert_boxed(BoxedPage::media(spread.clone(), SQUARE));
    assert_shows(&md, &["Alpha", "1,111", "3,111"], &["Kilo", "6,606", "8,606"]);
    let md = convert_boxed(BoxedPage::media(shifted(&spread, PAGE), SQUARE));
    assert_shows(&md, &["Kilo", "6,606", "8,606"], &["Alpha", "1,111", "3,111"]);
}

#[test]
fn a_slug_off_the_trim_costs_no_visible_form_or_rotated_text() {
    // A walker-shaped page with a printer's slug below the trim goes to the
    // geometry engine; the text it draws through a Form XObject or sideways
    // in the margin is on the page and must survive the move.
    let content = walker_block(40.0, 250.0, &["Body line 1,234", "Body line 5,678"])
        + "q /Fm0 Do Q\n"
        + "q 0 1 -1 0 285 40 cm BT /F1 9 Tf 0 0 Td (Margin code 4,321) Tj ET Q\n"
        + &walker_block(40.0, -30.0, &["Slug 9,876 printed"]);
    let form = Some(walker_block(40.0, 150.0, &["Form line 2,468"]));
    let md = convert_boxed(BoxedPage { content, media: SQUARE, crop: None, rotate: 0, form });
    assert_shows(&md, &["1,234", "5,678", "Form line 2,468", "Margin code 4,321"], &["Slug", "9,876"]);
}
