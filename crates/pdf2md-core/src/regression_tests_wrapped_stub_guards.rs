//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Guards of the wrapped-stub table model: lines near a wrapped-label table
//! that are not part of its header or body (a title, a caption, a unit note
//! over the top rule, a group label, repeated words, trailing empty rows), and
//! regions the model leaves to the other passes. All content is synthetic.

use super::regression_tests_common::*;
use super::regression_tests_wrapped_stubs::{body, Row, Sheet, COLS, LABELS, LINE_PITCH, ROWS, ROW_GAP, SIZE, STUB_X};

/// Baseline of the first row; heads sit [`HEAD_GAP`] above it.
const TOP: f64 = 700.0;
const HEAD_GAP: f64 = 20.0;
/// Header labels sit this far right of the values' left edge.
const INSET: f64 = 2.8;
const RULE_X0: f64 = 48.0;
const RULE_X1: f64 = 560.0;
const YEARS: [&str; 7] = ["2021", "2022", "2023", "2024", "2025", "2026", "2027"];

fn tables(md: &str) -> Vec<Vec<Vec<String>>> {
    parse_gfm_tables(md).iter().map(|t| t.iter().map(|r| r.iter().map(|c| strip_emphasis(c)).collect()).collect()).collect()
}

/// The year heads over every column at `y`.
fn heads(s: &mut Sheet, y: f64) {
    for (c, h) in YEARS.iter().enumerate() {
        s.text(SIZE, COLS[c] + INSET, y, h);
    }
}

/// [`ROWS`] under the year heads, with `above` drawn over the heads.
fn headed(above: impl FnOnce(&mut Sheet)) -> String {
    let mut s = Sheet::default();
    above(&mut s);
    heads(&mut s, TOP + HEAD_GAP);
    body(&mut s, TOP, &ROWS, 0);
    s.text(8.0, 49.0, 300.0, "Sources: synthetic statistics office.");
    s.convert()
}

/// The one table of `md` has the year heads as its header and every wrapped
/// label joined to its row.
fn assert_year_headed(md: &str) {
    let t = tables(md);
    assert_eq!(t.len(), 1, "one table:\n{md}");
    let mut head = vec![String::new()];
    head.extend(YEARS.iter().map(|y| y.to_string()));
    assert_eq!(t[0][0], head, "header row is the year heads only:\n{md}");
    for (row, joined) in t[0][1..].iter().zip(LABELS) {
        assert_eq!(row[0], joined, "label:\n{md}");
    }
}

/// A larger title right above the heads, set over the value columns, is
/// not a header line.
#[test]
fn a_larger_title_over_the_heads_is_not_a_head() {
    let md = headed(|s| s.text(12.0, COLS[3] + INSET, TOP + HEAD_GAP + 14.0, "Synthetic"));
    assert_year_headed(&md);
    assert!(md.contains("Synthetic"), "title kept:\n{md}");
}

/// A unit note above the table's full-width top rule, over the last column,
/// is not glued into the last head.
#[test]
fn a_unit_note_over_the_top_rule_is_not_a_head() {
    let md = headed(|s| {
        s.text(SIZE, COLS[6] + INSET, TOP + HEAD_GAP + 15.0, "in %");
        s.rule(RULE_X0, RULE_X1, TOP + HEAD_GAP + 10.0);
    });
    assert_year_headed(&md);
}

/// The same top rule drawn in one piece per column still is one rule.
#[test]
fn a_top_rule_drawn_per_column_is_one_rule() {
    let md = headed(|s| {
        s.text(SIZE, COLS[6] + INSET, TOP + HEAD_GAP + 15.0, "in %");
        let mut x = RULE_X0;
        for c in COLS.iter().skip(1).chain([&RULE_X1]) {
            s.rule(x, c - 2.0, TOP + HEAD_GAP + 10.0);
            x = c - 2.0;
        }
    });
    assert_year_headed(&md);
}

/// A caption line starting at the labels' edge and running into the first
/// value column only is not that column's head.
#[test]
fn a_caption_at_the_label_edge_is_not_a_head() {
    let md = headed(|s| s.text(SIZE, STUB_X, TOP + HEAD_GAP + 14.0, "Synthetic outcomes per unit"));
    assert_year_headed(&md);
}

/// A group label spanning two heads below it neither joins one of them nor
/// lets the heads under it pass as the whole header.
#[test]
fn a_group_label_over_two_heads_keeps_the_header_whole() {
    let md = headed(|s| s.text(SIZE, COLS[3] + INSET, TOP + HEAD_GAP + 14.0, "Projection years ahead"));
    let t = tables(&md);
    assert!(
        !t.iter().flatten().flatten().any(|c| c.starts_with("Projection years") && c.len() > "Projection years ahead".len()),
        "group label glued into a head:\n{md}"
    );
    assert!(!t.iter().any(|t| t[0][1..] == YEARS), "years taken as the whole header under a group label:\n{md}");
}

/// A line repeating one word over the columns is not a header.
#[test]
fn a_repeated_word_over_the_columns_is_not_a_header() {
    let mut s = Sheet::default();
    for c in COLS {
        s.text(SIZE, c + INSET, TOP + HEAD_GAP, "surveyed");
    }
    body(&mut s, TOP, &ROWS, 0);
    let md = s.convert();
    assert!(!tables(&md).iter().any(|t| t[0][1] == "surveyed" && t[0][2] == "surveyed"), "repeated word read as heads:\n{md}");
}

/// A head with a raised note mark that no pass sets (`19/20¹`) is not
/// read as another number (`19/201`).
#[test]
fn a_head_with_an_unset_note_mark_is_not_another_number() {
    let md = headed(|s| {
        s.text(SIZE, COLS[6] + INSET, TOP + HEAD_GAP + 12.0, "19/20");
        s.text(5.5, COLS[6] + INSET + 22.0, TOP + HEAD_GAP + 15.5, "1");
    });
    assert!(!md.contains("19/201"), "note mark read as a digit:\n{md}");
}

/// Wrapped labels at a tight pitch, rows a little further apart, and a
/// source note under the last (one-line) row at the rows' own spacing: the
/// note is not that row's wrapped line.
#[test]
fn a_note_under_the_last_row_is_not_a_wrapped_label() {
    let (wrap, row_gap) = (10.0, 16.0);
    let mut s = Sheet::default();
    heads(&mut s, TOP + HEAD_GAP);
    let mut y = TOP;
    for (label, values) in &ROWS[..4] {
        for (c, v) in values.iter().enumerate() {
            s.text(SIZE, COLS[c], y, v);
        }
        for (l, piece) in label.iter().enumerate() {
            s.text(SIZE, STUB_X, y - l as f64 * wrap, piece);
        }
        y -= (label.len() - 1) as f64 * wrap + row_gap;
    }
    s.text(SIZE, STUB_X, y, "Source: Z.");
    let md = s.convert();
    assert!(!tables(&md).iter().flatten().any(|r| r[0].contains("Source")), "note joined to the last row:\n{md}");
    assert!(tables(&md).iter().flatten().any(|r| r[0] == LABELS[3]), "last row:\n{md}");
}

/// A row with a text cell (`n.a.`) under its values is one the model does
/// not read: it leaves the whole region to the other passes rather than end
/// a table right above that row.
#[test]
fn a_row_with_a_text_cell_does_not_cut_the_table() {
    let md = with_middle_row("n.a.");
    let t = tables(&md);
    let with = |label: &str| t.iter().position(|t| t.iter().any(|r| r[0].starts_with(label)));
    assert_eq!(with("Area B"), with("Area N"), "table cut above the text-cell row:\n{md}");
}

/// A no-data mark (`...`) under a value column is a value: the table runs
/// on through that row, headed and with every label joined.
#[test]
fn a_no_data_mark_is_a_value_cell() {
    let md = with_middle_row("...");
    let t = tables(&md);
    assert_eq!(t.len(), 1, "one table:\n{md}");
    assert!(t[0].iter().any(|r| r[0] == "Area N" && r[3] == "..."), "no-data row:\n{md}");
    assert!(t[0].iter().any(|r| r[0] == LABELS[4]), "rows after it joined:\n{md}");
}

/// [`ROWS`] under the year heads with an "Area N" row in the middle whose
/// third value is `cell`.
fn with_middle_row(cell: &str) -> String {
    let mut s = Sheet::default();
    heads(&mut s, TOP + HEAD_GAP);
    let mut y = body(&mut s, TOP, &ROWS[..3], 0) - ROW_GAP;
    s.text(SIZE, STUB_X, y, "Area N");
    for (c, x) in COLS.iter().enumerate() {
        s.text(SIZE, *x, y, if c == 2 { cell } else { "1½" });
    }
    y -= ROW_GAP;
    body(&mut s, y, &ROWS[3..], 0);
    s.convert()
}

/// Group totals set out left of their member rows, and further down a row
/// whose two last figures run together (`8 0.0`, not a figure the model
/// reads): the region is not the model's, and no table is carved out under
/// a total.
#[test]
fn rows_under_an_outdented_total_are_not_carved_out() {
    let mut s = Sheet::default();
    heads(&mut s, TOP + HEAD_GAP);
    let mut y = TOP;
    let mut row = |s: &mut Sheet, x: f64, label: &str, values: [&str; 4]| {
        s.text(SIZE, x, y, label);
        for (c, v) in values.iter().enumerate() {
            s.text(SIZE, COLS[c], y, v);
        }
        y -= 12.0;
    };
    for group in ["North", "South", "East"] {
        row(&mut s, STUB_X - 8.0, group, ["875", "19.8", "31", "13.7"]);
        row(&mut s, STUB_X, "Member one", ["186", "4.2", "22", "10.0"]);
        row(&mut s, STUB_X, "Member two", ["689", "15.6", "8", "3.7"]);
    }
    s.text(SIZE, STUB_X, y, "Member three");
    for (c, v) in ["1", "0.0"].iter().enumerate() {
        s.text(SIZE, COLS[c], y, v);
    }
    s.text(SIZE, COLS[2] + 8.0, y, "8 0.0");
    let md = s.convert();
    let total = |r: &Vec<String>| ["North", "South", "East"].contains(&r[0].as_str());
    for t in tables(&md) {
        assert!(!t.iter().any(|r| r[0] == "Member one") || t.iter().any(total),
            "rows carved out under a total:\n{md}");
    }
}

/// Single-line labels run out in dot leaders: nothing to join, so the table
/// the leader pass reads (labels without their leaders) is kept.
#[test]
fn a_table_with_nothing_to_join_is_kept() {
    let mut s = Sheet::default();
    heads(&mut s, TOP + HEAD_GAP);
    for (k, m) in ["Jan", "Feb", "Mar", "Apr", "May"].iter().enumerate() {
        let y = TOP - k as f64 * LINE_PITCH;
        s.text(SIZE, STUB_X, y, &format!("{m} . . . . . ."));
        for (c, x) in COLS.iter().enumerate() {
            s.text(SIZE, *x, y, &format!("{}.{}", 10 + k, c));
        }
    }
    let md = s.convert();
    let t = tables(&md);
    assert!(t.iter().flatten().any(|r| r[0] == "Mar"), "leader row:\n{md}");
    assert!(!t.iter().flatten().any(|r| r[0].contains(". . .")), "leaders kept in labels:\n{md}");
}

/// A label-only line set closer to the row below than to the row above
/// leads that row (bottom-aligned): the model does not end a table above it.
#[test]
fn a_label_leading_the_row_below_does_not_cut_the_table() {
    let mut s = Sheet::default();
    heads(&mut s, TOP + HEAD_GAP);
    let y = body(&mut s, TOP, &ROWS[..3], 0) - ROW_GAP;
    s.text(SIZE, STUB_X, y, "Area N leads");
    let y = y - LINE_PITCH;
    s.text(SIZE, STUB_X, y, "its row");
    for x in COLS {
        s.text(SIZE, x, y, "1½");
    }
    body(&mut s, y - ROW_GAP, &ROWS[3..], 0);
    let md = s.convert();
    let t = tables(&md);
    let with = |label: &str| t.iter().position(|t| t.iter().any(|r| r[0].starts_with(label)));
    assert_eq!(with("Area B"), with("its row").or(with("Area N")), "table cut above the leading label:\n{md}");
}

/// Heads wider than their one-digit values, and a group label over two of
/// them that overlaps only one value column: still a group label, not
/// that column's head.
#[test]
fn a_group_label_over_two_wide_heads_is_not_a_head() {
    let narrow: Vec<Row> = ROWS.iter().map(|(l, _)| (*l, ["3"; 7])).collect();
    let mut s = Sheet::default();
    s.text(SIZE, COLS[3] + 2.0, TOP + HEAD_GAP + 14.0, "Projections");
    for x in COLS {
        s.text(SIZE, x - 16.0, TOP + HEAD_GAP, "Changes");
    }
    body(&mut s, TOP, &narrow, 0);
    let md = s.convert();
    assert!(!tables(&md).iter().flatten().flatten().any(|c| c.contains("Projections Changes")), "group label glued into a head:\n{md}");
}
