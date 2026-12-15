//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! What drawn strokes do not make a table: the gridlines of a chart, frames
//! around prose, a page laid out in boxes, and grids that hold only part of
//! the table around them. See `regression_tests_closed_grid`. All content is
//! synthetic.

use super::regression_tests_charts::{chart_beside_prose, convert, flat, Page, PARAS};
use super::regression_tests_closed_grid::{cell, fill, rules, steps, tables, SIZE};

/// A plot area ruled in both directions, the axis labels outside it and value
/// labels on the curve inside.
fn ruled_plot(p: &mut Page, xs: &[f64], ys: &[f64]) {
    rules(p, xs, ys);
    for (k, &y) in ys.iter().enumerate() {
        p.right(7.0, xs[0] - 4.0, y - 2.5, &format!("{}", 50 - 10 * k));
    }
    for (k, &x) in xs.iter().enumerate() {
        p.centred(7.0, x, ys[ys.len() - 1] - 10.0, &format!("{}", 2 * k));
    }
    for (k, label) in ["Alpha", "Beta", "Gamma", "Delta"].into_iter().enumerate() {
        // Each label starts inside a square and runs across the next gridline.
        p.text(false, 7.0, xs[k] + 25.0, ys[k + 1] + 6.0, &format!("{label} curve {k}"));
    }
}

#[test]
fn chart_gridlines_are_no_table() {
    let mut p = Page::default();
    let y = p.para(60.0, 740.0, 480.0, PARAS[0]);
    ruled_plot(&mut p, &steps(100.0, -40.0, 8), &steps(y - 10.0, 30.0, 5));
    p.para(60.0, y - 200.0, 480.0, PARAS[1]);
    assert!(tables(&p).is_empty(), "{}", convert(&p));
    assert!(tables(&chart_beside_prose()).is_empty());
}

#[test]
fn boxed_prose_is_no_table() {
    // Two boxes side by side and one below them, each a wrapped paragraph.
    let mut p = Page::default();
    for (x0, x1) in [(50.0, 295.0), (305.0, 550.0)] {
        rules(&mut p, &[x0, x1], &[740.0, 600.0]);
        p.para(x0 + 8.0, 722.0, 225.0, PARAS[0]);
    }
    rules(&mut p, &[50.0, 550.0], &[590.0, 520.0]);
    p.para(58.0, 572.0, 470.0, PARAS[1]);
    let md = convert(&p);
    assert!(tables(&p).is_empty(), "{md}");
    assert!(flat(&md).contains(PARAS[1].split_once("while").unwrap().0.trim()), "{md}");
}

#[test]
fn a_single_framed_paragraph_is_no_table() {
    let mut p = Page::default();
    rules(&mut p, &[50.0, 550.0], &[740.0, 690.0]);
    p.para(58.0, 722.0, 470.0, PARAS[0]);
    p.para(50.0, 660.0, 490.0, PARAS[1]);
    let md = convert(&p);
    assert!(tables(&p).is_empty(), "{md}");
    assert_eq!(flat(&md), format!("{} {}", PARAS[0], PARAS[1]));
}

#[test]
fn a_page_of_framed_reading_columns_is_no_table() {
    let (xs, ys) = ([50.0, 300.0, 550.0], [760.0, 735.0, 420.0, 100.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    cell(&mut p, xs[0], ys[0], "Town news");
    cell(&mut p, xs[1], ys[0], "Harbour news");
    for (k, x) in [(0, xs[0]), (1, xs[1])] {
        let mut y = p.para(x + 6.0, 720.0, 235.0, &[PARAS[k], PARAS[2], PARAS[1]].join(" "));
        p.para(x + 6.0, 405.0, 235.0, &[PARAS[2], PARAS[k], PARAS[0]].join(" "));
        y = p.para(x + 6.0, y, 235.0, PARAS[k]);
        assert!(y > 420.0);
    }
    assert!(tables(&p).is_empty(), "{}", convert(&p));
}

#[test]
fn a_boxed_header_over_an_open_body_keeps_its_body() {
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], steps(700.0, 16.0, 3));
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["", "Men", "Women"], &["Region", "Count", "Count"], &["", "of 100", "of 100"]]);
    for (k, label) in ["North", "South", "East", "West"].into_iter().enumerate() {
        fill(&mut p, &xs, &[ys[3] - 14.0 * k as f64], &[&[label, &format!("{}", 31 + k), &format!("{}", 52 + k)]]);
    }
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    for (label, men, women) in [("North", "31", "52"), ("West", "34", "55")] {
        assert!(t[0].iter().any(|r| r[..] == [label, men, women]), "{t:?}");
    }
}

#[test]
fn rows_holding_several_records_are_not_folded() {
    // Rules close groups of rows; every line is a record of its own.
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], [700.0, 682.0, 630.0, 578.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(
        &mut p,
        &xs,
        &ys,
        &[&["Port", "Boats", "Crew"], &["Arno\nBrill\nCove", "12\n15\n18", "112\n115\n118"], &["Dorn\nEbb\nFarn", "21\n24\n27", "121\n124\n127"]],
    );
    let t = tables(&p);
    let row = |want: [&str; 3]| t.iter().flatten().any(|r| r[..] == want);
    assert!(row(["Brill", "15", "115"]) && row(["Farn", "27", "127"]), "{t:?}");
}

#[test]
fn a_column_no_rule_closes_stays_in_the_table() {
    // The row rules run on past the last column rule.
    let (xs, ys) = ([60.0, 200.0, 320.0, 440.0], steps(700.0, 18.0, 5));
    let mut p = Page::default();
    for &y in &ys {
        p.line(xs[0], y, 560.0, y);
    }
    for &x in &xs {
        p.line(x, ys[5], x, ys[0]);
    }
    let rows: [&[&str]; 5] =
        [&["Line", "2021", "2022", "2023"], &["Rail", "110", "120", "130"], &["Road", "210", "220", "230"], &["Sea", "310", "320", "330"], &["Air", "410", "420", "430"]];
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn highlighted_words_are_no_cells() {
    // A cell whose second line has two words painted over a highlight box.
    let (xs, ys) = ([60.0, 220.0, 540.0], steps(700.0, 30.0, 3));
    let mut p = Page::default();
    for r in ys.windows(2) {
        for c in xs.windows(2) {
            p.fill_path(c[0], r[1], c[1], r[0], 0.95);
        }
    }
    let x = xs[1] + 60.0;
    for r in 0..2 {
        p.fill_path(x, ys[r] - 13.0, x + 60.0, ys[r] - 2.0, 0.8);
        p.text(false, SIZE, x, ys[r] - 11.0, "red wool");
    }
    fill(&mut p, &xs, &ys, &[&["Scarf", "Use the"], &["Glove", "Or use"], &["Hat", "Any yarn"]]);
    let t = tables(&p);
    assert_eq!(t, [[["Scarf", "Use the red wool"], ["Glove", "Or use red wool"], ["Hat", "Any yarn"]]]);
}

/// Cards in `rows` rows of two, each a paragraph under an optional heading,
/// their boxes `gap` points apart (0: the cards share their rules).
fn cards(rows: usize, headed: bool, gap: f64) -> Page {
    let (w, h) = (245.0, 84.0);
    let mut p = Page::default();
    for r in 0..rows {
        for c in 0..2 {
            let (x, top) = (50.0 + c as f64 * (w + gap), 740.0 - r as f64 * (h + gap));
            p.frame(x, top - h, w, h);
            let body = if headed { top - 32.0 } else { top - 18.0 };
            if headed {
                p.text(true, 12.0, x + 8.0, top - 17.0, &format!("Theme {}", 2 * r + c + 1));
            }
            p.para(x + 8.0, body, 225.0, PARAS[(r + c) % 2]);
        }
    }
    p
}

#[test]
fn cards_with_headings_are_no_table() {
    for gap in [0.0, 3.0] {
        let p = cards(3, true, gap);
        let md = convert(&p);
        assert!(tables(&p).is_empty(), "{gap}: {md}");
        assert_eq!(md.matches("# Theme").count(), 6, "{gap}: {md}");
        assert_eq!(flat(&md).matches(PARAS[0]).count(), 3, "{gap}: {md}");
    }
}

#[test]
fn boxed_paragraphs_in_a_grid_are_no_table() {
    let p = cards(4, false, 0.0);
    assert!(tables(&p).is_empty(), "{}", convert(&p));
    assert_eq!(flat(&convert(&p)).matches(PARAS[1]).count(), 4);
}

#[test]
fn cards_with_one_short_line_each_are_no_table() {
    let (xs, ys) = ([50.0, 300.0, 550.0], steps(700.0, 50.0, 3));
    let texts = [
        ("Plan", "Write the list before the week starts."),
        ("Pack", "Put the heavy things in first."),
        ("Travel", "Leave early and take the coast road."),
        ("Arrive", "Ring the bell at the side door."),
        ("Work", "Share the tools and the long table."),
        ("Rest", "The kitchen is open until nine."),
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    for (k, (title, text)) in texts.into_iter().enumerate() {
        let (x, top) = (xs[k % 2] + 8.0, ys[k / 2]);
        p.text(true, 12.0, x, top - 18.0, title);
        p.text(false, 10.0, x, top - 34.0, text);
    }
    assert!(tables(&p).is_empty(), "{}", convert(&p));
}
