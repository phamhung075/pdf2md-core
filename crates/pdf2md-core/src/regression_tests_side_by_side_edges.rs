//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Edges of the side-by-side region split (synthetic placeholder pages):
//! a figure unit line that a side region prints alone must not be taken for a
//! running header tagged on other pages; a continuation page of a wide table
//! whose staggered header sits over a body broken by label-only rows keeps
//! its header whole; a paragraph that runs out of a prose side beside a
//! figure into a full-width line stays one paragraph; and a word drawn as
//! touching runs (`… O` `fficer`) is never cut by a false gutter.

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

const SIZE: f64 = 8.0;
const TITLE_SIZE: f64 = 10.0;
const HEAD_Y: f64 = 760.0;
const FOOT_Y: f64 = 30.0;

fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.3} {y:.3} Tm ({}) Tj ET\n", pdf_string(s))
}

fn right_aligned(out: &mut String, right: f64, y: f64, s: &str) {
    out.push_str(&text("F1", SIZE, right - width(s, SIZE), y, s));
}

fn convert_pages(pages: Vec<String>, page_markers: bool) -> String {
    let bytes = stat_pages_pdf(&pages);
    let options = crate::models::ConversionOptions { page_markers, ..Default::default() };
    crate::convert_pdf_bytes_to_markdown(&bytes, &options).expect("synthetic pdf must convert").markdown
}

fn value(r: usize, c: usize) -> String {
    format!("{},{}", 10 + 7 * r + 3 * c, (r + c) % 10)
}

// ---------------------------------------------------------------- unit lines

const UNIT: &str = "in thousands";
const LEFT_LABELS: [&str; 8] = ["Apples", "Pears", "Plums", "Cherries", "Quinces", "Apricots", "Peaches", "Figs"];
const RIGHT_LABELS: [&str; 7] = ["Alder", "Birch", "Cedar", "Dogwood", "Elm", "Fir", "Hazel"];

/// One small figure: bold title, unit line, year header, label + value rows.
fn figure(out: &mut String, x: f64, top: f64, pitch: f64, title: &str, labels: &[&str], rights: &[f64]) {
    out.push_str(&text("F2", TITLE_SIZE, x, top, title));
    right_aligned(out, rights[rights.len() - 1], top - 11.0, UNIT);
    for (c, right) in rights.iter().enumerate() {
        right_aligned(out, *right, top - 24.0, &format!("{}", 2000 + 9 * c));
    }
    for (r, label) in labels.iter().enumerate() {
        let y = top - 36.0 - pitch * r as f64;
        out.push_str(&text("F1", SIZE, x, y, label));
        for (c, right) in rights.iter().enumerate() {
            right_aligned(out, *right, y, &value(r, c));
        }
    }
}

fn running_head(out: &mut String, folio: usize) {
    out.push_str(&text("F2", 14.0, 430.0, HEAD_Y, "Sample Almanac 4.2"));
    out.push_str(&text("F1", SIZE, 56.0, FOOT_Y, "Sample Almanac, edition 2026"));
    out.push_str(&text("F1", SIZE, 540.0, FOOT_Y, &folio.to_string()));
}

/// A page whose chart starts at the top of the text block: its title and unit
/// line sit in the page's top band (the document tags the unit line as a
/// running line), the chart's commentary below.
fn top_figure_page(folio: usize) -> String {
    let mut out = String::new();
    running_head(&mut out, folio);
    out.push_str(&text("F2", TITLE_SIZE, 56.0, 700.0, &format!("Harvest series {folio}")));
    right_aligned(&mut out, 286.0, 689.0, UNIT);
    let filler = "Placeholder commentary sentence for the sample almanac body text.";
    for k in 0..30 {
        out.push_str(&text("F1", 9.0, 56.0, 660.0 - 12.0 * k as f64, filler));
    }
    out
}

/// A page with commentary on top and two figures side by side lower down,
/// each with its own unit line (not in the top band).
fn side_by_side_page(folio: usize) -> String {
    let mut out = String::new();
    running_head(&mut out, folio);
    let filler = "Placeholder commentary sentence for the sample almanac body text.";
    for k in 0..12 {
        out.push_str(&text("F1", 9.0, 56.0, 700.0 - 12.0 * k as f64, filler));
    }
    figure(&mut out, 56.0, 520.0, 10.0, "Orchard harvest by variety", &LEFT_LABELS, &[196.0, 241.0, 286.0]);
    figure(&mut out, 326.0, 523.0, 11.5, "Pond depth by site", &RIGHT_LABELS, &[506.0, 556.0]);
    out
}

#[test]
fn unit_lines_of_side_regions_are_not_dropped_as_running_headers() {
    let pages: Vec<String> = (0..3).map(|k| top_figure_page(30 + k)).chain((3..5).map(|k| side_by_side_page(30 + k))).collect();
    let md = convert_pages(pages, true);
    let chunks: Vec<&str> = md.split("<!-- pdf2w:page").collect();
    for (page, chunk) in chunks.iter().enumerate().skip(4) {
        assert!(chunk.contains("Orchard harvest") && chunk.contains("Pond depth"), "page {page} lost its figures:\n{md}");
        let units = chunk.matches(UNIT).count();
        assert_eq!(units, 2, "page {page}: both figures' unit lines must survive (found {units}):\n{md}");
    }
}

// ------------------------------------------------- staggered header, continued

/// Value columns 54 points apart, each value about 51 points wide: the body
/// rows close every gap between the header's label stacks.
const HEADED_VALUE_RIGHT: [f64; 7] = [210.0, 264.0, 318.0, 372.0, 426.0, 480.0, 534.0];
const HEADED_TOP_Y: f64 = 690.0;
const HEADED_GROUP_OFFSET: f64 = 3.0;
const HEADED_HEADER_LINES: usize = 12;
const HEADED_HEADER_PITCH: f64 = 8.0;
const HEADER_WORDS: [&str; 9] = ["Net", "cost", "of", "the", "farm", "per", "year", "and", "tax"];
const RIGHT_HEADER_WORDS: [&str; 9] = ["Gross", "rent", "from", "hired", "land", "lots", "less", "fees", "dues"];
const BODY_LABELS: [&str; 9] = ["Boston", "Albany", "Dover", "Salem", "Camden", "Austin", "Dallas", "Denver", "Reno"];

fn headed_value(r: usize, c: usize) -> String {
    format!("{},{:03},{:03},{:03}", 1 + (r + c) % 9, 100 + 37 * r, 100 + 53 * c, 100 + r * c)
}

/// A table's continuation page: title, staggered multi-line header (left and
/// right label groups 3 points apart), one summary row, then a label-only
/// section line, then the per-site rows and a label-only "Total" line over
/// the total row.
fn continued_table_page() -> String {
    let mut out = String::new();
    running_head(&mut out, 203);
    out.push_str(&text("F2", TITLE_SIZE, 56.0, 710.0, "Table 9.4 continued"));
    for k in 0..HEADED_HEADER_LINES {
        let y = HEADED_TOP_Y - HEADED_HEADER_PITCH * k as f64;
        out.push_str(&text("F1", SIZE, 56.0, y, HEADER_WORDS[k % HEADER_WORDS.len()]));
        for (c, right) in HEADED_VALUE_RIGHT.iter().enumerate() {
            let (y, words) = if c < 4 { (y, HEADER_WORDS) } else { (y - HEADED_GROUP_OFFSET, RIGHT_HEADER_WORDS) };
            right_aligned(&mut out, *right, y, words[(k + c) % words.len()]);
        }
    }
    let mut y = HEADED_TOP_Y - HEADED_HEADER_PITCH * HEADED_HEADER_LINES as f64 - 8.0;
    let row = |out: &mut String, y: f64, label: &str, r: usize| {
        out.push_str(&text("F1", SIZE, 56.0, y, label));
        for (c, right) in HEADED_VALUE_RIGHT.iter().enumerate() {
            right_aligned(out, *right, y, &headed_value(r, c));
        }
    };
    row(&mut out, y, "2024", 0);
    y -= 12.0;
    out.push_str(&text("F2", SIZE, 56.0, y, "Aggregate for each site and branch, 1914-2024"));
    for (r, label) in BODY_LABELS.iter().enumerate() {
        y -= 10.0;
        row(&mut out, y, label, r + 1);
    }
    y -= 12.0;
    out.push_str(&text("F2", SIZE, 56.0, y, "Total"));
    row(&mut out, y - 10.0, "All sites", 20);
    out
}

#[test]
fn continued_table_header_over_label_rows_is_read_across_its_gutter() {
    let md = convert_pages(vec![continued_table_page()], false);
    let across = |l: &&str| {
        let words: Vec<&str> = l.split(|c: char| !c.is_alphabetic()).collect();
        let has = |pool: &[&str]| pool.iter().any(|w| words.contains(w));
        has(&HEADER_WORDS[1..]) && has(&RIGHT_HEADER_WORDS)
    };
    assert!(md.lines().any(|l| across(&l)), "the continued table's header must be read across its gutter:\n{md}");
    for (r, label) in BODY_LABELS.iter().enumerate() {
        let (first, last) = (headed_value(r + 1, 0), headed_value(r + 1, 6));
        assert!(
            md.lines().any(|l| l.starts_with('|') && l.contains(label) && l.contains(&first) && l.contains(&last)),
            "row {label:?} must keep its values on one table row:\n{md}"
        );
    }
}

// ------------------------------------------- paragraph running out of a side

const PROSE_SIZE: f64 = 9.0;
const PROSE_LEADING: f64 = 12.0;
const PROSE_TOP_Y: f64 = 680.0;
const PROSE_LINES: usize = 9;
const PROSE_WORDS: [&str; 12] =
    ["sample", "district", "covers", "several", "placeholder", "counties", "and", "towns", "along", "the", "river", "valley"];
const MAP_LABELS: [&str; 6] = ["Northport", "Lakeside", "Pine Ridge", "Eastfield", "Harbor", "Westbury"];
const SENTENCE_END: &str = "Also find the";
const CONTINUATION: &str =
    "annual statements of this placeholder district for the sample year in the almanac archive of the region online.";

/// A prose column from `x0` to `x1` beside a figure of map labels, whose last
/// paragraph runs on into one full-width line under both.
fn prose_beside_map_page(prose_x: f64, prose_right: f64, map_x: f64) -> String {
    let mut out = String::new();
    running_head(&mut out, 115);
    out.push_str(&text("F2", 11.0, 56.0, 710.0, "District 5 Northport"));
    for i in 0..PROSE_LINES {
        let y = PROSE_TOP_Y - PROSE_LEADING * i as f64;
        let line = if i + 1 == PROSE_LINES {
            format!("{} {} {}", PROSE_WORDS[i % 12], PROSE_WORDS[(i + 3) % 12], SENTENCE_END)
        } else {
            (0..6).map(|k| PROSE_WORDS[(i + k) % 12]).collect::<Vec<_>>().join(" ")
        };
        // Justified: spread the words over the column measure.
        let words: Vec<&str> = line.split(' ').collect();
        let ink: f64 = words.iter().map(|w| width(w, PROSE_SIZE)).sum();
        let gap = (prose_right - prose_x - ink) / (words.len() - 1) as f64;
        let mut x = prose_x;
        for w in &words {
            out.push_str(&text("F1", PROSE_SIZE, x, y, w));
            x += width(w, PROSE_SIZE) + gap;
        }
    }
    for (k, label) in MAP_LABELS.iter().enumerate() {
        let y = PROSE_TOP_Y - 5.0 - 17.0 * k as f64;
        out.push_str(&text("F1", 7.0, map_x + 12.0 * (k % 3) as f64, y, label));
    }
    let y = PROSE_TOP_Y - PROSE_LEADING * PROSE_LINES as f64;
    // The paragraph's last line runs the full measure, under the figure too.
    out.push_str(&text("F1", PROSE_SIZE, 56.0, y, CONTINUATION));
    out.push_str(&text("F2", SIZE, 56.0, y - 40.0, "Class A"));
    out
}

fn assert_paragraph_runs_on(md: &str) {
    let flat = md.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat.find(SENTENCE_END).expect("sentence end present");
    let cont = flat.find(CONTINUATION).unwrap_or_else(|| panic!("the continuation line was cut apart:\n{md}"));
    assert!(end < cont, "the paragraph must be read before its continuation:\n{md}");
    let between = &flat[end..cont];
    assert!(
        !MAP_LABELS.iter().any(|l| between.contains(l)),
        "figure labels cut the sentence {SENTENCE_END:?} … from its continuation:\n{md}"
    );
}

#[test]
fn paragraph_running_out_of_a_left_prose_side_stays_whole() {
    assert_paragraph_runs_on(&convert_pages(vec![prose_beside_map_page(56.0, 330.0, 400.0)], false));
}

#[test]
fn paragraph_running_out_of_a_right_prose_side_stays_whole() {
    assert_paragraph_runs_on(&convert_pages(vec![prose_beside_map_page(290.0, 556.0, 60.0)], false));
}

// ------------------------------------------------------------ touching runs

const HEADING_SIZE: f64 = 11.0;
/// Where the heading's prefix ends and its ` O` run starts: in the prose gutter.
const HEADING_BREAK_X: f64 = 223.0;
const COL_LEFT_X: f64 = 51.0;
const COL_LEFT_RIGHT: f64 = 222.5;
const COL_RIGHT_X: f64 = 238.0;
const COLUMN_LINES: usize = 10;

fn prose_column_line(out: &mut String, x0: f64, x1: f64, y: f64, words: &[&str]) {
    let ink: f64 = words.iter().map(|w| width(w, PROSE_SIZE)).sum();
    let gap = (x1 - x0 - ink) / (words.len() - 1) as f64;
    let mut x = x0;
    for w in words {
        out.push_str(&text("F1", PROSE_SIZE, x, y, w));
        x += width(w, PROSE_SIZE) + gap;
    }
}

/// Two prose columns broken by a heading drawn as three touching runs; its
/// ` O` run (a narrow space and a wide capital) starts in the gutter.
fn heading_over_gutter_page() -> String {
    let mut out = String::new();
    let prefix = "Office of Chief Financial";
    let start = HEADING_BREAK_X - width(prefix, HEADING_SIZE);
    let mut y = 700.0;
    for half in 0..2 {
        for i in 0..COLUMN_LINES {
            let left: Vec<&str> = (0..5).map(|k| PROSE_WORDS[(i + k) % 12]).collect();
            let right: Vec<&str> = (0..5).map(|k| PROSE_WORDS[(i + k + 6) % 12]).collect();
            prose_column_line(&mut out, COL_LEFT_X, COL_LEFT_RIGHT, y, &left);
            prose_column_line(&mut out, COL_RIGHT_X, 411.0, y, &right);
            y -= 10.5;
        }
        if half == 0 {
            out.push_str(&text("F1", HEADING_SIZE, start, y, prefix));
            out.push_str(&text("F1", HEADING_SIZE, HEADING_BREAK_X, y, " O"));
            out.push_str(&text("F1", HEADING_SIZE, HEADING_BREAK_X + width(" O", HEADING_SIZE), y, "fficer"));
            y -= 10.5;
        }
    }
    out
}

#[test]
fn word_drawn_as_touching_runs_is_not_cut_by_a_gutter() {
    let md = convert_pages(vec![heading_over_gutter_page()], false);
    assert!(
        md.lines().any(|l| l.contains("Financial Officer")),
        "the heading word `Officer` was cut at a false gutter:\n{md}"
    );
}
