// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Regression tests, part 2: shapes that must *not* be read column by column
//! on a page that carries a table, a body-size gutter gate whose heading sits
//! mid-block, and the paragraph break at a reading-order stream boundary.
//!
//! Every fixture is synthetic.

use super::column_gutter_tests::*;
use super::*;
use crate::layout::tables::{render_with_tables, TableHit};
use crate::models::BoundingBox;

/// A one-row detected table at the top of the page, so the fixture renders
/// through the table path.
fn header_table() -> (Vec<Span>, TableHit) {
    let row = vec![word("hdra", 50.0, 800.0, BODY), word("hdrb", 200.0, 800.0, BODY)];
    let hit = TableHit {
        start: 0,
        end: 0,
        rows: vec![vec!["hdra".to_string(), "hdrb".to_string()]],
        bbox: BoundingBox::new(50.0, 795.0, 220.0, 810.0),
    };
    (row, hit)
}

fn render_beside_table(body: Vec<Vec<Span>>) -> String {
    let (row, hit) = header_table();
    let mut lines = vec![row];
    lines.extend(body);
    render_with_tables(&lines, &[hit], 792.0, Some(612.0))
}

fn words_of(text: &str) -> Vec<&str> {
    text.split(' ').collect()
}

/// Two label/value pairs per row (labels at x 50 and 300, values at 140 and
/// 390) under a table. Every "column" is a list of short fields, not prose, so
/// each label must stay on the line of its own value.
#[test]
fn table_page_key_value_pairs_stay_on_their_row() {
    let labels = ["account holder", "reference code", "date of issue", "amount due now", "payment method",
        "billing period", "contract type", "meter number", "tariff option", "next reading"];
    let values = ["jean the tester", "abc def ghi", "first of march", "one two three", "direct debit plan",
        "march to april", "basic home plan", "the big meter", "peak off peak", "late in june"];
    let body: Vec<Vec<Span>> = (0..labels.len())
        .map(|i| {
            let y = 760.0 - i as f64 * PITCH;
            let j = labels.len() - 1 - i;
            let mut row = ragged(&words_of(labels[i]), 50.0, y);
            row.extend(ragged(&words_of(values[i]), 140.0, y));
            row.extend(ragged(&words_of(labels[j]), 300.0, y));
            row.extend(ragged(&words_of(values[j]), 390.0, y));
            row
        })
        .collect();
    let md = render_beside_table(body);
    for (label, value) in [("account holder", "jean the tester"), ("reference code", "abc def ghi")] {
        assert!(md.contains(&format!("{label} {value}")), "`{label}` lost its value:\n{md}");
    }
}

/// A three-across form (`fieldCR name here: ____`) under a table: each field
/// is its own line, read row by row, never one column fused into a paragraph.
#[test]
fn table_page_form_fields_stay_one_per_line() {
    let rows = 9;
    let body: Vec<Vec<Span>> = (0..rows)
        .map(|i| {
            let y = 760.0 - i as f64 * 14.0;
            let mut row = Vec::new();
            for (c, x) in [50.0, 230.0, 410.0].iter().enumerate() {
                row.extend(ragged(&[&format!("field{c}{i}q"), "name", "here:", "__________"], *x, y));
            }
            row
        })
        .collect();
    let md = render_beside_table(body);
    for line in md.lines().filter(|l| l.contains("field")) {
        assert!(line.matches("field").count() <= 3, "a whole form column fused into one line:\n{md}");
    }
    assert!(pos(&md, "field20q") < pos(&md, "field01q"), "form rows must read row by row:\n{md}");
}

/// A prose line whose last word is drawn as two runs ("leader" + "ship.",
/// 0.6em apart) above a region of three narrow columns on a page with a
/// table. Only the middle and right columns are wrapped prose; the left one is
/// a list of place labels with their district numbers (a map). Reading that
/// region column by column cut the prose word in two and moved its tail under
/// the labels.
#[test]
fn table_page_map_labels_do_not_split_the_prose_above() {
    let mut row0 = justified("leader", 50.0, 126.0, 772.0);
    row0.push(word("ship.", 145.0, 772.0, BODY));
    let mut body = vec![row0];
    let places = ["Dallas", "Boston", "Denver", "Omaha", "Erie", "Akron", "Dayton", "Toledo", "Tulsa"];
    for (i, place) in places.iter().enumerate() {
        let y = 760.0 - i as f64 * PITCH;
        let mut row = vec![word(place, 50.0, y, BODY), word(&format!("{}", i + 1), 100.0, y, BODY)];
        row.extend(ragged(&[&format!("mid{i}q"), "texte", "ici"], 145.0, y));
        row.extend(ragged(&[&format!("rgt{i}q"), "des", "mots"], 240.0, y));
        body.push(row);
    }
    let md = render_beside_table(body);
    let head = pos(&md, "leader");
    let tail = pos(&md, "ship.");
    assert!(tail > head && md[head..tail].trim_start_matches("leader").trim().is_empty(),
        "prose word split around the map:\n{md}");
}

/// Two justified columns with a 9pt (0.9em) gutter; the left column carries a
/// 20pt section heading line in the *middle* of the block, so no trim of the
/// run's edge rows can drop it. The gutter must still be judged against the
/// body type, not the heading.
#[test]
fn narrow_gutter_with_mid_block_heading_reads_column_by_column() {
    let above = 8;
    let below = 8;
    let mut lines = Vec::new();
    let mut y = 700.0;
    for i in 0..above + 1 + below {
        if i == above {
            let mut row = vec![word("Sectionhd", 40.0, y, 20.0)];
            row.extend(justified(&format!("rw{i}q"), 309.0, 570.0, y));
            lines.push(row);
        } else {
            lines.push(fused(
                justified(&format!("lw{i}q"), 40.0, 300.0, y),
                justified(&format!("rw{i}q"), 309.0, 570.0, y),
            ));
        }
        y -= PITCH;
    }
    let left: Vec<String> = (0..above + 1 + below).filter(|&i| i != above).map(|i| format!("lw{i}q")).collect();
    let right = tags("rw", above + 1 + below);
    let text = render_human_order(&lines, 792.0, false, Some(612.0));
    assert_column_order(&text, &left, &right);
}

/// A full-width running header 40pt above a three-column region: the header
/// is its own reading-order stream. A stream already ends with its line break,
/// so the plain renderer's stream boundary opens exactly one blank line — a
/// paragraph break — never a run of empty lines.
#[test]
fn stream_boundary_under_running_header_opens_one_paragraph() {
    let mut header = word("Running header", 50.0, 800.0, BODY);
    header.advance = 280.0;
    header.word_advance = 280.0;
    let mut lines = vec![vec![header]];
    let rows = 10;
    for i in 0..rows {
        let mut row = ragged(&[&format!("lft{i}q"), "deux", "trois"], 50.0, 760.0 - i as f64 * PITCH);
        row.extend(ragged(&[&format!("mid{i}q"), "texte", "ici"], 145.0, 760.0 - i as f64 * PITCH));
        row.extend(ragged(&[&format!("rgt{i}q"), "des", "mots"], 240.0, 760.0 - i as f64 * PITCH));
        lines.push(row);
    }
    let plain = render_human_order(&lines, 792.0, false, Some(612.0));
    assert!(plain.contains("Running header\n\nlft0q"), "one blank line after the header:\n{plain:?}");
    assert_column_order(&plain, &tags("lft", rows), &tags("mid", rows));
}

/// A line drawn as abutting two-glyph kerning fragments (no white between
/// them), as a producer that kerns every pair writes a display heading.
fn kerned_fragments(text: &str, x0: f64, y: f64, size: f64) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut x = x0;
    chars
        .chunks(2)
        .map(|c| {
            let s = word(&c.iter().collect::<String>(), x, y, size);
            x += s.advance;
            s
        })
        .collect()
}

/// IRS Data Book page 82: a running title and a 20pt heading above two
/// staggered columns both cross the column gutter with no white at it. They
/// are full-width rows. The projection fallback counted them as crossing rows
/// when it chose the gutter, then cut them at it anyway, so the heading read
/// `Chief Counsels for t` ... `he Internal Revenue Service`.
#[test]
fn rows_crossing_the_projection_gutter_without_white_stay_whole() {
    const TITLE: &str = "Internal Revenue Service Data Book, 2023";
    const HEADING: &str = "Chief Counsels for the Internal Revenue Service";
    let mut lines = vec![
        kerned_fragments(TITLE, 100.0, 760.0, BODY),
        kerned_fragments(HEADING, 36.0, 730.0, 2.0 * BODY),
    ];
    let rows = 8;
    for i in 0..rows {
        let y = 700.0 - i as f64 * PITCH;
        lines.push(ragged(&[&format!("lft{i}q"), "deux", "trois", "quatre"], 36.0, y));
        // Staggered baselines: no row pairs a left line with a right line.
        lines.push(ragged(&[&format!("rgt{i}q"), "des", "mots", "ici"], 260.0, y - 0.5 * PITCH));
    }
    let streams = page_read_order(&lines);
    let rows_text: Vec<String> = streams
        .iter()
        .flat_map(|s| s.iter())
        .map(|row| row.iter().map(|s| s.text.as_str()).collect())
        .collect();
    assert!(rows_text.iter().any(|r| r == HEADING), "heading cut at the gutter: {rows_text:?}");
    assert!(rows_text.iter().any(|r| r == TITLE), "title cut at the gutter: {rows_text:?}");
    let pos = |t: &str| rows_text.iter().position(|r| r.starts_with(t)).expect(t);
    assert!(pos("lft0q") < pos("lft7q") && pos("lft7q") < pos("rgt0q"), "columns not read in order: {rows_text:?}");
}
