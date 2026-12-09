// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Where the lines at the edges of an accepted side-by-side band go, and the
//! word count of a prose side, on hand-built (synthetic) lines.

use super::*;

const SIZE: f64 = 8.0;
const PAGE_HEIGHT: f64 = 792.0;
/// Advance per character of the synthetic runs.
const CHAR_W: f64 = 4.4;
const LEFT_X: f64 = 60.0;
const RIGHT_X: f64 = 260.0;
const LEADING: f64 = 10.0;
const ROWS: usize = 12;
/// One prose line of each column (40 characters: 176 points, so the left
/// column ends 24 points before the right one starts).
const LEFT_TEXT: &str = "amber basalt cobalt dolomite and emerald";
const RIGHT_TEXT: &str = "badger camel dingo egret and the ferrets";

fn run(text: &str, x: f64, y: f64) -> Span {
    let advance = text.chars().count() as f64 * CHAR_W;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// `ROWS` two-column prose rows on shared baselines from `top` down.
fn rows(top: f64) -> Vec<Vec<Span>> {
    (0..ROWS)
        .map(|k| {
            let y = top - LEADING * k as f64;
            vec![run(LEFT_TEXT, LEFT_X, y), run(RIGHT_TEXT, RIGHT_X, y)]
        })
        .collect()
}

fn has(rows: &[Vec<Span>], text: &str) -> bool {
    rows.iter().flatten().any(|s| s.text == text)
}

/// The full-width regions and the split halves, in reading order.
fn parts(regions: Vec<PageRegion>) -> (Vec<Vec<Vec<Span>>>, Vec<Halves>) {
    let (mut full, mut split) = (Vec::new(), Vec::new());
    for r in regions {
        match r {
            PageRegion::Full(rows) => full.push(rows),
            PageRegion::Split { left, right } => split.push((left, right)),
        }
    }
    (full, split)
}

#[test]
fn running_head_over_one_column_is_read_before_the_band() {
    const HEAD: &str = "Annual Data Book 2024";
    let mut lines = vec![vec![run(HEAD, 300.0, 700.0)]];
    lines.extend(rows(640.0));
    let (full, split) = parts(split_side_by_side(&lines, PAGE_HEIGHT, &[]).expect("two prose columns are split"));
    assert_eq!(split.len(), 1);
    assert!(!has(&split[0].1, HEAD), "the running head was read as the right column's first line");
    assert!(full.first().is_some_and(|f| has(f, HEAD)), "the running head must be read before the band");
}

#[test]
fn opening_paragraph_of_one_column_stays_in_its_column() {
    // Four lines of the right column above a block gap: a paragraph, not a
    // running head, so it opens the right column.
    let mut lines: Vec<Vec<Span>> = (0..4).map(|k| vec![run(RIGHT_TEXT, RIGHT_X, 700.0 - LEADING * k as f64)]).collect();
    lines.extend(rows(640.0));
    let (full, split) = parts(split_side_by_side(&lines, PAGE_HEIGHT, &[]).expect("two prose columns are split"));
    assert!(full.is_empty(), "the opening paragraph was read as a block of its own");
    assert_eq!(split[0].1.len(), ROWS + 4);
}

#[test]
fn chart_across_the_gutter_under_the_band_is_read_after_it() {
    let tag = "\u{E000}charta\u{E000}";
    let mut lines = rows(640.0);
    let bottom = 640.0 - LEADING * (ROWS - 1) as f64;
    lines.push(vec![Span { text: tag.to_string(), ..run("x", LEFT_X, bottom - 120.0) }]);
    let chart = ChartBlock {
        placeholder: tag.to_string(),
        lines: Vec::new(),
        x0: LEFT_X,
        y0: bottom - 120.0,
        x1: 430.0,
        y1: bottom - 20.0,
    };
    let regions = split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], std::slice::from_ref(&chart));
    let (full, split) = parts(regions.expect("two prose columns are split"));
    assert!(!has(&split[0].0, tag), "a chart drawn under both columns was read inside the left one");
    assert!(full.last().is_some_and(|f| has(f, tag)), "the chart must be read after the band");
}

#[test]
fn last_row_low_on_the_page_stays_in_the_band() {
    // The rows run down into the bottom margin (6% of the page: 47.5 points):
    // the last one sits a leading below the one above it, so it is body text.
    let lines = rows(45.0 + LEADING * (ROWS - 1) as f64);
    let (full, split) = parts(split_side_by_side(&lines, PAGE_HEIGHT, &[]).expect("two prose columns are split"));
    assert!(full.is_empty(), "the last row was left whole, across the gutter");
    assert_eq!((split[0].0.len(), split[0].1.len()), (ROWS, ROWS));
}

#[test]
fn prose_cut_into_runs_mid_word_reads_as_prose() {
    // Runs that touch (a word cut at kerning points): read across the word
    // gaps the line holds three words, read run by run five.
    let line = |y: f64| {
        let mut x = LEFT_X;
        ["Popu", "lation", " et pou", "voir"]
            .iter()
            .map(|t| {
                let s = run(t, x, y);
                x += s.advance;
                s
            })
            .collect::<Vec<Span>>()
    };
    let side: Vec<Vec<Span>> = (0..3).map(|k| line(600.0 - LEADING * k as f64)).collect();
    assert!(is_prose(&side));
}

#[test]
fn folio_under_the_shorter_column_is_no_line_of_the_band() {
    // The right column runs on below the left one down to just above the
    // bottom margin; the folio sits in the margin under the left column, a
    // leading below the right column's last line but far below the left's.
    const FOLIO: &str = "vi";
    let last = 52.0;
    let mut lines: Vec<Vec<Span>> = (0..ROWS)
        .map(|k| {
            let y = last + LEADING * (ROWS - 1 - k) as f64;
            let mut l = vec![run(RIGHT_TEXT, RIGHT_X, y)];
            if k + 3 < ROWS {
                l.insert(0, run(LEFT_TEXT, LEFT_X, y));
            }
            l
        })
        .collect();
    lines.push(vec![run(FOLIO, LEFT_X, last - LEADING)]);
    let (full, split) = parts(split_side_by_side(&lines, PAGE_HEIGHT, &[]).expect("two prose columns are split"));
    assert!(!has(&split[0].0, FOLIO) && !has(&split[0].1, FOLIO), "the folio was read as a line of a column");
    assert!(full.last().is_some_and(|f| has(f, FOLIO)), "the folio must be read after the band");
}

#[test]
fn margin_lines_under_a_band_are_read_one_by_one() {
    // A signature line set low under the right column and the folio under
    // the left one, both in the bottom margin: two lines of furniture, never
    // one paragraph (the folio would be welded onto the signature).
    const SIGNATURE: &str = "Commissioner of Revenue";
    const FOLIO: &str = "vi";
    let mut lines = rows(60.0 + LEADING * (ROWS - 1) as f64);
    lines.push(vec![run(SIGNATURE, RIGHT_X, 36.0)]);
    lines.push(vec![run(FOLIO, LEFT_X, 23.0)]);
    let (full, split) = parts(split_side_by_side(&lines, PAGE_HEIGHT, &[]).expect("two prose columns are split"));
    assert_eq!(split.len(), 1);
    assert!(full.iter().any(|f| has(f, FOLIO)), "the folio was lost");
    assert!(!full.iter().any(|f| has(f, FOLIO) && has(f, SIGNATURE)), "the folio was read with the signature");
}
