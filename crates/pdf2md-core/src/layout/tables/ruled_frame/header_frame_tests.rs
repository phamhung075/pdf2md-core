// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A frame whose column rules are drawn over the header band only (statistical
//! annex tables: the rules separate the header cells and stop at the column
//! number row) must not replace the text-aligned table whose body rows continue
//! below the rules.

use super::super::{apply_ruled_frame_model, TableHit};
use super::header_frame::{body_column_extents, body_continues_below, leader_reads_body_better};
use crate::layout::glyph_stream::Span;
use crate::models::BoundingBox;

const SIZE: f64 = 7.0;
const GLYPH_W: f64 = 3.5;
/// Header line pitch and body row pitch.
const PITCH: f64 = 9.0;
/// Column rules of the header band: 9 rules, 8 drawn columns.
const RULES: [f64; 9] = [100.0, 140.0, 180.0, 220.0, 260.0, 300.0, 340.0, 380.0, 420.0];
/// The stub column sits left of the first rule, the memo column right of the last.
const STUB_X: f64 = 40.0;
const MEMO_X: f64 = 430.0;
/// Baseline of the first header line.
const TOP: f64 = 600.0;

fn sp(text: &str, x: f64, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance: GLYPH_W * text.chars().count() as f64,
        word_advance: GLYPH_W * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Header band (3 label lines + the column-number row) under rules that end
/// just below the number row, then `body` value rows with a stub and a memo
/// column outside the rules. Returns the lines and the vertical rules.
fn annex_table(body: usize) -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>) {
    let labels = [
        ["Total", "Loans", "Debt", "Equity", "Revalua-", "Other", "Interest-", "Primary"],
        ["and", "", "secur-", "and", "tion", "", "growth", "deficit"],
        ["deposits", "", "ities", "fund", "effects", "", "differ.", "(+)/(-)"],
    ];
    let mut lines: Vec<Vec<Span>> = Vec::new();
    for (r, row) in labels.iter().enumerate() {
        let y = TOP - PITCH * r as f64;
        lines.push(
            row.iter()
                .enumerate()
                .filter(|(_, c)| !c.is_empty())
                .map(|(c, cell)| sp(cell, RULES[c] + 2.0, y))
                .collect(),
        );
    }
    let numbers_y = TOP - PITCH * labels.len() as f64;
    let mut numbers: Vec<Span> = (0..RULES.len() - 1).map(|c| sp(&(c + 1).to_string(), RULES[c] + 30.0, numbers_y)).collect();
    numbers.push(sp("9", MEMO_X + 20.0, numbers_y));
    lines.push(numbers);
    let rule_bottom = numbers_y - 3.0;
    let rule_top = TOP + PITCH;
    // A row gap (two pitches) splits the annual rows from the quarterly rows.
    let mut y = rule_bottom - 2.0 * PITCH;
    for r in 0..body {
        if r == body / 2 {
            y -= PITCH;
        }
        let mut line = vec![sp(&format!("{}", 2016 + r), STUB_X, y)];
        for &x in RULES.iter().take(RULES.len() - 1) {
            line.push(sp(&format!("-{}.{}", r % 9, r % 7), x + 22.0, y));
        }
        line.push(sp("2.7", MEMO_X + 18.0, y));
        lines.push(line);
        y -= PITCH;
    }
    let rules = RULES.iter().map(|&x| (x, rule_bottom, rule_top)).collect();
    (lines, rules)
}

/// The generic word-gap table over lines `start..=end`: stub, 8 ruled columns
/// and the memo column, one row per line.
fn generic_hit(lines: &[Vec<Span>], start: usize, end: usize) -> TableHit {
    let span = &lines[start..=end];
    let x0 = span.iter().flatten().map(|s| s.x).fold(f64::INFINITY, f64::min);
    let x1 = span.iter().flatten().map(|s| s.x + s.advance).fold(f64::NEG_INFINITY, f64::max);
    let y0 = span.iter().flatten().map(|s| s.y).fold(f64::INFINITY, f64::min);
    let y1 = span.iter().flatten().map(|s| s.y).fold(f64::NEG_INFINITY, f64::max);
    TableHit {
        start,
        end,
        rows: span.iter().map(|l| l.iter().map(|s| s.text.clone()).collect()).collect(),
        bbox: BoundingBox::new(x0, y0, x1, y1),
    }
}

#[test]
fn header_band_frame_keeps_the_aligned_body_below_it() {
    let (lines, rules) = annex_table(8);
    let numbers_row = 3;
    let hit = generic_hit(&lines, numbers_row, lines.len() - 1);
    let out = apply_ruled_frame_model(&lines, vec![hit.clone()], &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    assert!(
        out.iter().any(|h| h.start <= numbers_row + 1 && h.end == lines.len() - 1),
        "the body rows must stay in a table, got {spans:?}"
    );
    assert!(
        out.iter().all(|h| h.end < lines.len() - 1 || h.rows.len() >= 8),
        "every body row stays a row, got {spans:?}"
    );
}

#[test]
fn header_band_frame_keeps_its_header_over_the_body() {
    let (lines, rules) = annex_table(8);
    let numbers_row = 3;
    let last = lines.len() - 1;
    let out = apply_ruled_frame_model(&lines, vec![generic_hit(&lines, numbers_row, last)], &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    // The drawn header heads the body in one table: a body that is a table of
    // its own would have its first data row rendered as the header row.
    let table = out
        .iter()
        .find(|h| h.start == 0 && h.end == last)
        .unwrap_or_else(|| panic!("one table from the header to the last row, got {spans:?}"));
    assert!(!table.rows[0].iter().any(|c| c.contains("2016")), "a data row heads the table: {:?}", table.rows[0]);
    // The column-number row lines up with the values, including the memo
    // column outside the rules and the stub column left of them.
    let numbers = table.rows.iter().find(|r| r.iter().any(|c| c == "1")).expect("number row");
    let first = table.rows.iter().find(|r| r.first().is_some_and(|c| c == "2016")).expect("first body row");
    let col = |label: &str| numbers.iter().position(|c| c == label).unwrap_or_else(|| panic!("{label} in {numbers:?}"));
    assert_eq!(numbers.len(), first.len(), "header and body columns differ: {numbers:?} / {first:?}");
    assert_eq!(col("1"), 1, "stub column first: {numbers:?}");
    assert_eq!(first[col("1")], "-0.0");
    assert_eq!(first[col("9")], "2.7", "memo column: {numbers:?} / {first:?}");
}

#[test]
fn header_labels_keep_the_column_their_drawn_rules_give_them() {
    let (lines, rules) = annex_table(8);
    let last = lines.len() - 1;
    let out = apply_ruled_frame_model(&lines, vec![generic_hit(&lines, 3, last)], &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    let table = out.iter().find(|h| h.start == 0).unwrap_or_else(|| panic!("header table, got {spans:?}"));
    let numbers = table.rows.iter().find(|r| r.iter().any(|c| c == "1")).expect("number row");
    let col = |label: &str| numbers.iter().position(|c| c == label).unwrap_or_else(|| panic!("{label} in {numbers:?}"));
    // "and" starts just right of the rule of column 4, nearer to column 3's
    // values than to column 4's: the drawn rule, not the halfway point of the
    // gap between the value columns, places it.
    let header = &table.rows[0];
    assert!(header[col("3")].starts_with("Debt") && !header[col("3")].contains("and"), "{:?}", table.rows);
    assert!(header[col("4")].contains("Equity") && header[col("4")].contains("and"), "{:?}", table.rows);
}

/// `annex_table(body)` twice, the second `shift` pt lower, with no caption
/// between: lines, rules, and the first line of the second table.
fn stacked_annex_tables(body: usize, shift: f64) -> (Vec<Vec<Span>>, Vec<(f64, f64, f64)>, usize) {
    let (mut lines, mut rules) = annex_table(body);
    let (lower, lower_rules) = annex_table(body);
    let off = lines.len();
    lines.extend(lower.into_iter().map(|l| l.into_iter().map(|mut s| { s.y -= shift; s }).collect::<Vec<_>>()));
    rules.extend(lower_rules.iter().map(|&(x, y0, y1)| (x, y0 - shift, y1 - shift)));
    (lines, rules, off)
}

#[test]
fn stacked_header_band_frames_never_share_a_line() {
    let (lines, rules, off) = stacked_annex_tables(8, 250.0);
    let last = lines.len() - 1;
    // The text scan ran one hit from the first table's number row to the end
    // of the second, and found the second table's own hit as well.
    let hits = vec![generic_hit(&lines, 3, last), generic_hit(&lines, off + 3, last)];
    let out = apply_ruled_frame_model(&lines, hits, &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    for (i, a) in out.iter().enumerate() {
        for b in &out[i + 1..] {
            assert!(a.end < b.start || b.end < a.start, "a line falls in two tables: {spans:?}");
        }
    }
    assert!(out.iter().any(|h| h.start == 0 && h.end == off - 1), "first table, got {spans:?}");
    assert!(out.iter().any(|h| h.start == off && h.end == last), "second table, got {spans:?}");
}

#[test]
fn a_body_with_no_full_row_still_gets_a_header_row_of_its_own() {
    let (mut lines, rules) = annex_table(8);
    // Every body row lacks one value, a different one per row: no row states
    // all the columns, so the header cannot be laid over the body columns.
    for (r, line) in lines.iter_mut().skip(4).enumerate() {
        line.remove(1 + r % 8);
    }
    let last = lines.len() - 1;
    let out = apply_ruled_frame_model(&lines, vec![generic_hit(&lines, 3, last)], &rules, &[]);
    let spans: Vec<(usize, usize)> = out.iter().map(|h| (h.start, h.end)).collect();
    let body = out.iter().find(|h| h.end == last).unwrap_or_else(|| panic!("body table, got {spans:?}"));
    assert!(body.rows[0].iter().all(|c| c.trim().is_empty()), "a data row heads the body: {:?}", body.rows[0]);
    assert!(body.rows.iter().any(|r| r.first().is_some_and(|c| c == "2016")), "first data row kept: {:?}", body.rows);
}

/// A bare hit over lines `start..=end`, `x0..x1` wide, `ncols` columns.
fn bare(start: usize, end: usize, x0: f64, x1: f64, ncols: usize) -> TableHit {
    TableHit {
        start,
        end,
        rows: vec![vec![String::new(); ncols]; end - start + 1],
        bbox: BoundingBox::new(x0, 0.0, x1, 10.0),
    }
}

#[test]
fn only_a_hit_spanning_the_drawn_band_and_running_on_below_continues_it() {
    let (fx0, fx1, start, end) = (100.0, 420.0, 0, 3);
    assert!(body_continues_below(&bare(3, 12, 40.0, 470.0, 10), fx0, fx1, start, end));
    // Narrower than the drawn band: a fragment inside the frame, not its body.
    assert!(!body_continues_below(&bare(3, 12, 150.0, 470.0, 10), fx0, fx1, start, end));
    assert!(!body_continues_below(&bare(3, 12, 40.0, 300.0, 10), fx0, fx1, start, end));
    // Starting below the frame: it never shared a line with it.
    assert!(!body_continues_below(&bare(4, 12, 40.0, 470.0, 10), fx0, fx1, start, end));
    // Ending inside the frame: nothing runs on below.
    assert!(!body_continues_below(&bare(0, 3, 40.0, 470.0, 10), fx0, fx1, start, end));
}

#[test]
fn leader_body_wins_only_when_it_reaches_as_far_and_holds_the_stubs() {
    let generic = vec![bare(4, 18, 40.0, 470.0, 15)];
    let labelled = |mut h: TableHit| {
        h.rows[0][0] = "2021".to_string();
        h
    };
    assert!(leader_reads_body_better(&[labelled(bare(6, 18, 40.0, 470.0, 15))], &generic));
    // Stops above the generic table's last row (a row gap it does not cross).
    assert!(!leader_reads_body_better(&[labelled(bare(6, 12, 40.0, 470.0, 15))], &generic));
    // Its label column is empty in every row: it read the stubs as values.
    assert!(!leader_reads_body_better(&[bare(6, 18, 40.0, 470.0, 16)], &generic));
    assert!(!leader_reads_body_better(&[], &generic));
}


#[test]
fn body_columns_are_read_only_off_lines_that_state_a_whole_row() {
    let line = |words: &[(&str, f64)]| words.iter().map(|&(w, x)| sp(w, x, 100.0)).collect::<Vec<_>>();
    let body = TableHit {
        start: 0,
        end: 0,
        rows: vec![vec!["2016".to_string(), String::new(), "1.0".to_string()]],
        bbox: BoundingBox::new(40.0, 100.0, 200.0, 100.0),
    };
    // Three words for three columns, but not the row's cells: a split stub
    // and a missing value would misplace every column.
    assert!(body_column_extents(&[line(&[("2016", 40.0), ("Q1", 70.0), ("1.0", 180.0)])], &body).is_none());
    let full = TableHit { rows: vec![vec!["2016".into(), "2.0".into(), "1.0".into()]], ..body };
    let extents = body_column_extents(&[line(&[("2016", 40.0), ("2.0", 120.0), ("1.0", 180.0)])], &full);
    assert_eq!(extents.map(|e| e.len()), Some(3));
}

#[test]
fn body_columns_that_overlap_from_row_to_row_give_no_extents() {
    let line = |y: f64, xs: [f64; 3]| ["2016", "2.0", "1.0"].iter().zip(xs).map(|(w, x)| sp(w, x, y)).collect::<Vec<_>>();
    let body = TableHit {
        start: 0,
        end: 1,
        rows: vec![vec!["2016".into(), "2.0".into(), "1.0".into()]; 2],
        bbox: BoundingBox::new(40.0, 90.0, 200.0, 100.0),
    };
    // The second row's middle value sits where the first row's last one is.
    let lines = [line(100.0, [40.0, 120.0, 180.0]), line(91.0, [40.0, 178.0, 190.0])];
    assert!(body_column_extents(&lines, &body).is_none());
}
