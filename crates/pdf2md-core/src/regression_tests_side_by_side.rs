//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic statistical-yearbook pages whose content sits in two independent
//! halves separated by a vertical whitespace gutter: two small tables side by
//! side (each with its own title, unit line, header and notes, on baselines
//! that do not line up), and two justified prose columns whose left lines end
//! in a lone space drawn at the column edge. The page must be read left half
//! first, then right half. A control page holds ONE wide table whose rows share
//! every baseline across a wide column gap: it must stay one table. All
//! content is synthetic placeholder text.

use super::regression_tests_common::pdf_string;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::HELVETICA_WIDTHS;

/// Table body and header font size.
const SIZE: f64 = 8.0;
/// Figure title font size.
const TITLE_SIZE: f64 = 10.0;
/// Left half: label x and the right edges of its three value columns.
const LEFT_X: f64 = 56.0;
const LEFT_VALUE_RIGHT: [f64; 3] = [196.0, 241.0, 286.0];
/// Right half: label x and the right edges of its two value columns. The
/// whitespace between x=286 and x=326 is the gutter between the halves.
const RIGHT_X: f64 = 326.0;
const RIGHT_VALUE_RIGHT: [f64; 2] = [506.0, 556.0];
/// Left half: title baseline and row pitch.
const LEFT_TITLE_Y: f64 = 700.0;
const LEFT_PITCH: f64 = 10.0;
/// Right half: its title sits a little higher and its rows run on their own,
/// looser pitch, so the two halves' baselines do not line up.
const RIGHT_TITLE_Y: f64 = 703.0;
const RIGHT_PITCH: f64 = 11.5;
/// Running head and folio baselines (page margins).
const HEAD_Y: f64 = 760.0;
const FOOT_Y: f64 = 30.0;

const LEFT_LABELS: [&str; 10] = [
    "Apples", "Pears", "Plums", "Cherries", "Quinces", "Apricots", "Peaches", "Figs", "Medlars", "Orchard total",
];
const RIGHT_LABELS: [&str; 8] = ["Alder", "Birch", "Cedar", "Dogwood", "Elm", "Fir", "Hazel", "Juniper"];

/// Exact Helvetica advance of an ASCII string at `size`.
fn width(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

fn text(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

fn right_aligned(out: &mut String, right: f64, y: f64, s: &str) {
    out.push_str(&text("F1", SIZE, right - width(s, SIZE), y, s));
}

fn value(r: usize, c: usize) -> String {
    format!("{},{}", 10 + 7 * r + 3 * c, (r + c) % 10)
}

/// The two-figure page: left table, right table, running head and folio.
fn side_by_side_tables_page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", 14.0, 430.0, HEAD_Y, "Sample Almanac 4.2"));
    // Left figure.
    out.push_str(&text("F2", TITLE_SIZE, LEFT_X, LEFT_TITLE_Y, "Orchard harvest by variety"));
    right_aligned(&mut out, LEFT_VALUE_RIGHT[2], LEFT_TITLE_Y - 11.0, "in tonnes");
    let header_y = LEFT_TITLE_Y - 24.0;
    for (c, h) in ["2000", "2010", "2018"].iter().enumerate() {
        right_aligned(&mut out, LEFT_VALUE_RIGHT[c], header_y, h);
    }
    let mut y = header_y - 12.0;
    for (r, label) in LEFT_LABELS.iter().enumerate() {
        out.push_str(&text("F1", SIZE, LEFT_X, y, label));
        for c in 0..3 {
            right_aligned(&mut out, LEFT_VALUE_RIGHT[c], y, &value(r, c));
        }
        y -= LEFT_PITCH;
    }
    out.push_str(&text("F1", 7.0, LEFT_X, y - 4.0, "Source : orchard registry."));
    // Right figure.
    out.push_str(&text("F2", TITLE_SIZE, RIGHT_X, RIGHT_TITLE_Y, "Pond depth by site"));
    right_aligned(&mut out, RIGHT_VALUE_RIGHT[1], RIGHT_TITLE_Y - 11.0, "in metres");
    let header_y = RIGHT_TITLE_Y - 24.0;
    for (c, h) in ["North", "South"].iter().enumerate() {
        right_aligned(&mut out, RIGHT_VALUE_RIGHT[c], header_y, h);
    }
    let mut y = header_y - 12.0;
    for (r, label) in RIGHT_LABELS.iter().enumerate() {
        out.push_str(&text("F1", SIZE, RIGHT_X, y, label));
        for c in 0..2 {
            right_aligned(&mut out, RIGHT_VALUE_RIGHT[c], y, &value(r + 20, c));
        }
        y -= RIGHT_PITCH;
    }
    out.push_str(&text("F1", 7.0, RIGHT_X, y - 4.0, "Note : provisional values."));
    out.push_str(&text("F1", 7.0, RIGHT_X, y - 13.0, "Source : pond survey."));
    out.push_str(&text("F1", SIZE, LEFT_X, FOOT_Y, "Sample Almanac, edition 2026"));
    out.push_str(&text("F1", SIZE, 540.0, FOOT_Y, "35"));
    out
}

pub(super) fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    crate::convert_pdf_bytes_to_markdown(&bytes, &crate::models::ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn has_any(line: &str, words: &[&str]) -> bool {
    words.iter().any(|w| line.contains(w))
}

/// Index of the first/last output line containing any of `words`.
fn line_span(md: &str, words: &[&str]) -> (usize, usize) {
    let idx: Vec<usize> = md
        .lines()
        .enumerate()
        .filter(|(_, l)| has_any(l, words))
        .map(|(i, _)| i)
        .collect();
    (*idx.first().expect("words present"), *idx.last().expect("words present"))
}

#[test]
fn side_by_side_tables_are_read_left_half_then_right_half() {
    let md = convert(side_by_side_tables_page());
    for line in md.lines() {
        assert!(
            !(line.contains("Orchard harvest") && line.contains("Pond depth")),
            "both figure titles merged into one line: {line:?}\n{md}"
        );
        assert!(
            !(has_any(line, &LEFT_LABELS) && has_any(line, &RIGHT_LABELS)),
            "rows of the two tables woven together: {line:?}\n{md}"
        );
        assert!(
            !(line.contains('|') && (line.contains("Source :") || line.contains("Note :"))),
            "figure note glued into a table cell: {line:?}\n{md}"
        );
        // A table value alone on its line (the folio "35" is page furniture).
        let t = line.trim().trim_start_matches('#').trim().trim_matches('*');
        assert!(
            !(t.contains(',') && t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == ' ')),
            "lone number line: {line:?}\n{md}"
        );
    }
    let (_, left_last) = line_span(&md, &LEFT_LABELS);
    let (right_first, _) = line_span(&md, &RIGHT_LABELS);
    assert!(left_last < right_first, "left half must be read before the right half:\n{md}");
    // Each half's rows are one table of label + values.
    assert!(
        md.lines().any(|l| l.starts_with('|') && l.contains("Apples") && l.contains(&value(0, 2))),
        "left table row lost its values:\n{md}"
    );
    assert!(
        md.lines().any(|l| l.starts_with('|') && l.contains("Alder") && l.contains(&value(20, 1))),
        "right table row lost its values:\n{md}"
    );
}

/// Right edges of a wide table's seven value columns; the gap between x=286
/// and the fourth column is as wide as the side-by-side gutter above.
const WIDE_VALUE_RIGHT: [f64; 7] = [196.0, 241.0, 286.0, 376.0, 421.0, 466.0, 556.0];

/// One wide table whose rows share their baseline across a wide column gap,
/// with two labels wrapped onto a label-only line.
fn wide_table_page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", TITLE_SIZE, LEFT_X, 700.0, "Orchard harvest by variety and region"));
    let header_y = 676.0;
    for (c, h) in ["2000", "2010", "2018", "North", "South", "East", "West"].iter().enumerate() {
        right_aligned(&mut out, WIDE_VALUE_RIGHT[c], header_y, h);
    }
    let mut y = header_y - 12.0;
    for (r, label) in LEFT_LABELS.iter().enumerate() {
        if r == 3 || r == 6 {
            out.push_str(&text("F1", SIZE, LEFT_X, y, "Wrapped label head"));
            y -= LEFT_PITCH;
        }
        out.push_str(&text("F1", SIZE, LEFT_X, y, label));
        for c in 0..WIDE_VALUE_RIGHT.len() {
            right_aligned(&mut out, WIDE_VALUE_RIGHT[c], y, &value(r, c));
        }
        y -= LEFT_PITCH;
    }
    out.push_str(&text("F1", 7.0, LEFT_X, y - 4.0, "Source : orchard registry."));
    out
}

#[test]
fn wide_table_whose_column_gap_lines_up_stays_one_table() {
    let md = convert(wide_table_page());
    for (r, label) in LEFT_LABELS.iter().enumerate() {
        assert!(
            md.lines().any(|l| l.starts_with('|') && l.contains(label) && l.contains(&value(r, 0)) && l.contains(&value(r, 6))),
            "row {label:?} must keep its left and right values on one table row:\n{md}"
        );
    }
}

/// Prose column geometry (the yearbook's justified text columns).
const PROSE_SIZE: f64 = 9.0;
const PROSE_LEFT_X: f64 = 51.0;
/// The left column's justified text ends here; the producer then draws one
/// lone space glyph at `PROSE_EDGE_SPACE_X`, right at the gutter.
const PROSE_LEFT_RIGHT: f64 = 222.5;
const PROSE_EDGE_SPACE_X: f64 = 224.0;
const PROSE_RIGHT_X: f64 = 238.0;
const PROSE_RIGHT_EDGE: f64 = 411.0;
const PROSE_TOP_Y: f64 = 600.0;
const PROSE_LEADING: f64 = 10.5;
const PROSE_LINES: usize = 12;

const MINERALS: [&str; 24] = [
    "amber", "basalt", "cobalt", "dolomite", "emerald", "feldspar", "garnet", "hematite", "iolite", "jasper",
    "kyanite", "lazurite", "marble", "nephrite", "obsidian", "pyrite", "quartz", "rhodonite", "sapphire",
    "topaz", "umber", "variscite", "xenotime", "zircon",
];
const ANIMALS: [&str; 24] = [
    "badger", "camel", "dingo", "egret", "ferret", "gecko", "heron", "ibis", "jackal", "koala", "lemur",
    "marten", "newt", "otter", "panda", "quokka", "raven", "skunk", "tapir", "urchin", "vole", "walrus",
    "yak", "zebra",
];

/// Five words of `pool`, rotating per line.
fn words(pool: &[&'static str], line: usize) -> Vec<&'static str> {
    (0..5).map(|k| pool[(line * 5 + k) % pool.len()]).collect()
}

/// Two justified prose columns. Each left line is drawn word by word and
/// justified to `PROSE_LEFT_RIGHT`, then a lone space at the gutter edge; each
/// right line is one run plus a trailing space run at the right edge.
fn prose_columns_page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", 18.0, PROSE_LEFT_X, 643.0, "19.3 Minerals and animals of the sample region"));
    for i in 0..PROSE_LINES {
        let y = PROSE_TOP_Y - i as f64 * PROSE_LEADING;
        let ws = words(&MINERALS, i);
        let ink: f64 = ws.iter().map(|w| width(w, PROSE_SIZE)).sum();
        let gap = (PROSE_LEFT_RIGHT - PROSE_LEFT_X - ink) / (ws.len() - 1) as f64;
        let mut x = PROSE_LEFT_X;
        for w in &ws {
            out.push_str(&text("F1", PROSE_SIZE, x, y, w));
            x += width(w, PROSE_SIZE) + gap;
        }
        out.push_str(&text("F1", PROSE_SIZE, PROSE_EDGE_SPACE_X, y, " "));
        let right = words(&ANIMALS, i).join(" ");
        out.push_str(&text("F1", PROSE_SIZE, PROSE_RIGHT_X, y, &right));
        out.push_str(&text("F1", PROSE_SIZE, PROSE_RIGHT_EDGE, y, " "));
    }
    // A full-width definitions box below both columns.
    let y = PROSE_TOP_Y - (PROSE_LINES as f64 + 3.0) * PROSE_LEADING;
    out.push_str(&text(
        "F1",
        7.5,
        PROSE_LEFT_X,
        y,
        "Definitions : every sample term used in both columns above is listed in the annex of this almanac.",
    ));
    out
}

#[test]
fn prose_columns_with_edge_spaces_are_read_left_then_right() {
    let md = convert(prose_columns_page());
    for line in md.lines() {
        assert!(
            !(has_any(line, &MINERALS) && has_any(line, &ANIMALS)),
            "the two prose columns are interleaved: {line:?}\n{md}"
        );
    }
    let (_, left_last) = line_span(&md, &MINERALS);
    let (right_first, _) = line_span(&md, &ANIMALS);
    assert!(left_last < right_first, "left column must be read before the right column:\n{md}");
}

/// A wide table with a staggered multi-line header: its label stacks sit on
/// two sets of baselines (left group, right group 3 points lower) with a
/// whitespace gutter between the groups, over body rows whose wide middle
/// column closes that gutter. The header heads the table; it is no region.
const HEADED_VALUE_RIGHT: [f64; 7] = [196.0, 241.0, 298.0, 350.0, 421.0, 466.0, 556.0];
const HEADED_TOP_Y: f64 = 690.0;
const HEADED_GROUP_OFFSET: f64 = 3.0;
const HEADED_HEADER_LINES: usize = 12;
const HEADED_HEADER_PITCH: f64 = 8.0;
const HEADER_WORDS: [&str; 9] = ["Net", "cost", "of", "the", "farm", "per", "year", "and", "tax"];
/// The right group's labels, distinct from the left group's.
const RIGHT_HEADER_WORDS: [&str; 9] = ["Gross", "rent", "from", "hired", "land", "lots", "less", "fees", "dues"];

fn headed_value(r: usize, c: usize) -> String {
    if c == 3 {
        format!("1 234 5{r},{c}")
    } else {
        value(r, c)
    }
}

fn staggered_header_table_page() -> String {
    let mut out = String::new();
    out.push_str(&text("F2", TITLE_SIZE, LEFT_X, 710.0, "Farm accounts by year"));
    for k in 0..HEADED_HEADER_LINES {
        let y = HEADED_TOP_Y - HEADED_HEADER_PITCH * k as f64;
        out.push_str(&text("F1", SIZE, LEFT_X, y, HEADER_WORDS[k % HEADER_WORDS.len()]));
        for (c, right) in HEADED_VALUE_RIGHT.iter().enumerate() {
            let (y, words) = if c < 3 { (y, HEADER_WORDS) } else { (y - HEADED_GROUP_OFFSET, RIGHT_HEADER_WORDS) };
            right_aligned(&mut out, *right, y, words[(k + c) % words.len()]);
        }
    }
    let mut y = HEADED_TOP_Y - HEADED_HEADER_PITCH * HEADED_HEADER_LINES as f64 - 8.0;
    for (r, label) in LEFT_LABELS.iter().enumerate() {
        out.push_str(&text("F1", SIZE, LEFT_X, y, label));
        for (c, right) in HEADED_VALUE_RIGHT.iter().enumerate() {
            right_aligned(&mut out, *right, y, &headed_value(r, c));
        }
        y -= LEFT_PITCH;
    }
    out
}

#[test]
fn staggered_table_header_over_a_gutter_is_read_across_it() {
    let md = convert(staggered_header_table_page());
    for (r, label) in LEFT_LABELS.iter().enumerate() {
        let (first, last) = (headed_value(r, 0), headed_value(r, 6));
        assert!(
            md.lines().any(|l| l.starts_with('|') && l.contains(label) && l.contains(&first) && l.contains(&last)),
            "row {label:?} must keep its values on one table row:\n{md}"
        );
    }
    // Read as one block, header lines run across both label groups; split
    // into regions, the left group's labels would all come first.
    let across = |l: &&str| {
        let words: Vec<&str> = l.split(|c: char| !c.is_alphabetic()).collect();
        let has = |pool: &[&str]| pool.iter().any(|w| words.contains(w));
        has(&HEADER_WORDS[1..]) && has(&RIGHT_HEADER_WORDS)
    };
    assert!(md.lines().any(|l| across(&l)), "the staggered header must be read across its gutter:\n{md}");
}
