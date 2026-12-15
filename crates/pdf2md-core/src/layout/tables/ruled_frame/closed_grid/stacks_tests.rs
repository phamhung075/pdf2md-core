// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::super::blocks::cells_are_blocks;
use super::*;

const SIZE: f64 = 10.0;
const CHAR: f64 = 5.0;

/// `text` in column `col` (100 pt wide, 5 pt of padding) on baseline `y`.
fn piece(col: usize, y: f64, text: &str) -> Piece {
    let (left, n) = (100.0 * col as f64, text.chars().count() as f64);
    Piece {
        line: 0,
        last_line: 0,
        row: 0,
        col,
        cell: col,
        text: text.to_string(),
        x0: left + 5.0,
        x1: left + 5.0 + CHAR * n,
        left,
        right: left + 100.0,
        size: SIZE,
        bold: false,
        y,
        gap: false,
    }
}

/// The pieces of one drawn row, its cells given as lines split at `\n`.
fn row(cells: &[&str]) -> Vec<Piece> {
    cells
        .iter()
        .enumerate()
        .flat_map(|(c, text)| text.split('\n').enumerate().filter(|(_, l)| !l.is_empty()).map(move |(k, l)| piece(c, -12.0 * k as f64, l)))
        .collect()
}

/// How many records the drawn row holds.
fn count(cells: &[&str], header: bool, among_records: bool) -> usize {
    let own = row(cells);
    records(&own.iter().collect::<Vec<_>>(), header, among_records).map_or(1, |r| r.into_iter().max().unwrap_or(0) + 1)
}

#[test]
fn a_figure_is_a_number_with_its_sign_currency_and_unit() {
    for text in ["12", "-3.5", "12 pcs", "EUR 3.20", "\u{20ac} 4", "(0.12)", "< 2.2e-16", "2.5 % v/v", "-", "\u{2013}"] {
        assert!(is_figure(text), "{text}");
    }
    for text in ["", "Pier 4", "12 of the boats", "3 Brass hinges", "12 Low Lane", "1. 12", "for 12", "Oak", "kg"] {
        assert!(!is_figure(text), "{text}");
    }
}

#[test]
fn a_list_item_has_a_mark_and_a_text() {
    for text in ["- Oak", "\u{2022} Oak", "1. Oak", "iv) Oak", "(a) Oak"] {
        assert!(is_list_item(text), "{text}");
    }
    for text in ["Oak", "-", "1.", "$ 12", "A 12", "< 0.05", "\u{2265} 3 kg", "\u{b1} 0.4", "Dept. of trees"] {
        assert!(!is_list_item(text), "{text}");
    }
}

#[test]
fn a_line_runs_on_when_the_break_was_needed_or_it_is_unfinished() {
    let read = |text: &str| starts(&row(&[text]).iter().collect::<Vec<_>>())[1..].to_vec();
    assert_eq!(read("Oak board\nGlue"), [Start::Entry]);
    // 18 characters fit into the cell.
    assert_eq!(read("Boards of oak\nGlue"), [Start::Entry]);
    assert_eq!(read("Boards of old oak\nGlue"), [Start::Forced]);
    assert_eq!(read("Boards of old oak\nglued"), [Start::Runs]);
    assert_eq!(read("Boards\nof oak"), [Start::Lower]);
    assert_eq!(read("Boards,\nGlue"), [Start::Runs]);
    assert_eq!(read("Boards\n(Glued)"), [Start::Runs]);
    assert_eq!(read("Boards\n(a) Glued"), [Start::Entry]);
    assert_eq!(read("-\nGlue"), [Start::Entry]);
    assert_eq!(read("12.5\nref"), [Start::Entry]);
    // A column of single words is a list of them.
    assert_eq!(read("awl\nplane\nsaw"), [Start::Entry, Start::Entry]);
    assert_eq!(read("awl\nplane"), [Start::Lower]);
}

#[test]
fn a_row_is_records_by_names_or_labelled_values() {
    assert_eq!(count(&["Oak\nAsh\nElm", "Ann\nBo\nCy"], false, false), 3);
    assert_eq!(count(&["Oak\nAsh", "Ann\nBo"], false, false), 1);
    assert_eq!(count(&["Oak\nAsh", "Ann\nBo"], false, true), 2);
    assert_eq!(count(&["Oak\nAsh", "Ann\nBo"], true, true), 1);
    assert_eq!(count(&["Oak\nAsh", "12\n15"], false, false), 2);
    // An error in brackets, or a dash, under a value is no second value.
    assert_eq!(count(&["Oak\nAsh", "12\n(0.3)"], false, false), 1);
    assert_eq!(count(&["Oak\nAsh", "-\n15"], false, false), 1);
    assert_eq!(count(&["Test\nW\nP value", "\n0.46\n< 2e-16", "\n0.15\n< 2e-16"], false, false), 3);
    // Values of one label.
    assert_eq!(count(&["Oak", "12\n15\n18", "1\n2\n3"], false, false), 1);
    assert_eq!(count(&["", "Ann\nBo\nCy", "1\n2\n3"], false, false), 3);
    assert_eq!(count(&["2021", "Ann\nBo\nCy", "1\n2\n3"], false, false), 3);
    // Wrapped beside a stack of figures, the text is one label.
    assert_eq!(count(&["Boards of old oak\nplaned and sanded\nin the old mill", "12\n15\n18"], false, false), 1);
    // One value set a little off its line.
    let mut own = row(&["Oak\nAsh\nElm", "12\n15\n18"]);
    own[4].y -= 3.0;
    assert_eq!(baselines(&own.iter().collect::<Vec<_>>()).0, 3);
    // More lines run on together than start together.
    assert_eq!(count(&["Oak\nAsh\nElm\nof old\nand new\nand dry\nand wet", "Ann\nBo\nCy\nof old\nand new\nand dry\nand wet"], false, false), 1);
}

#[test]
fn a_header_is_records_only_with_figures_or_labels() {
    let header = ["", "Net\nSales\nTotal", "Gross\nSales\nTotal"];
    assert_eq!((count(&header, true, false), count(&header, false, false)), (1, 3));
    assert_eq!(count(&["Oak\nAsh\nElm", "Ann\nBo\nCy"], true, false), 3);
    assert_eq!(count(&["", "Ann\nBo\nCy", "1\n2\n3"], true, false), 3);
}

#[test]
fn a_line_of_text_alone_is_an_item_unless_it_runs_on() {
    let items = |line: &str| count(&[&format!("Oak\nAsh\nElm\n{line}"), "12\n15\n18"], false, false);
    assert_eq!(items("Delivery"), 4);
    assert_eq!(items("and dry"), 3);
    // Broken off a full line, a number is the line's.
    assert_eq!(count(&["Oak\nAsh\nBoards of old oak\n40 mm", "12\n15\n18"], false, false), 3);
}

#[test]
fn equal_stacks_set_off_each_other_are_read_in_step() {
    let shifted = |by: f64, extra: Option<Piece>| {
        let mut own = row(&["Oak\nAsh\nElm", "12\n15\n18"]);
        own.iter_mut().filter(|p| p.col == 1).for_each(|p| p.y += by);
        own.extend(extra);
        stacks_in_step(&own.iter().collect::<Vec<_>>())
    };
    assert_eq!(shifted(-6.0, None), Some((3, vec![0, 1, 2, 0, 1, 2])));
    assert_eq!(shifted(0.0, None), None);
    // A line alone in its cell stands by the nearest name.
    assert_eq!(shifted(-6.0, Some(piece(2, -23.0, "new"))), Some((3, vec![0, 1, 2, 0, 1, 2, 2])));
    let longer = Some(piece(1, -42.0, "21"));
    assert_eq!(shifted(-6.0, longer), None);
    // Two lines are no stack.
    let mut pair = row(&["Oak\nAsh", "12\n15"]);
    pair.iter_mut().filter(|p| p.col == 1).for_each(|p| p.y -= 6.0);
    assert_eq!(stacks_in_step(&pair.iter().collect::<Vec<_>>()), None);
}

#[test]
fn a_gutter_is_wide_open_on_every_line_and_lines_words_up() {
    let word = |text: &str, x0: f64| WordTok { text: text.to_string(), x0, x1: x0 + CHAR * text.chars().count() as f64 };
    let open = |rows: &[&[(&str, f64)]]| gutters(&rows.iter().map(|r| r.iter().map(|(t, x)| word(t, *x)).collect()).collect::<Vec<_>>(), SIZE);
    // Half an em is a word space's room.
    assert_eq!(open(&[&[("oak", 0.0), ("12", 30.0)], &[("plane", 0.0), ("4", 30.0)], &[("ash", 0.0), ("7", 30.0)]]), []);
    // Starting, ending or centred together.
    assert_eq!(open(&[&[("oak", 0.0), ("12", 30.0)], &[("ash", 0.0), ("4", 30.0)], &[("elm", 0.0), ("7", 30.0)]]), [(15.0, 30.0)]);
    assert_eq!(open(&[&[("oak", 0.0), ("128", 30.0)], &[("ash", 0.0), ("4", 40.0)], &[("elm", 0.0), ("17", 35.0)]]), [(15.0, 30.0)]);
    assert_eq!(open(&[&[("oak", 0.0), ("12345", 30.0)], &[("ash", 0.0), ("4", 40.0)], &[("elm", 0.0), ("175", 35.0)]]), [(15.0, 30.0)]);
    // Words behind a river of white space do not line up.
    assert_eq!(open(&[&[("oak", 0.0), ("1234567", 30.0)], &[("ash", 0.0), ("4", 38.0)], &[("elm", 0.0), ("17", 51.0)]]), []);
    // On two lines only, or after list marks.
    assert_eq!(open(&[&[("oak", 0.0), ("12", 30.0)], &[("ash", 0.0), ("4", 30.0)], &[("elm", 0.0)]]), []);
    assert_eq!(open(&[&[("-", 0.0), ("12", 30.0)], &[("-", 0.0), ("4", 30.0)], &[("-", 0.0), ("7", 30.0)]]), []);
    // On fewer than half of the lines.
    let items: [&[(&str, f64)]; 3] = [&[("oak", 0.0), ("12", 30.0)], &[("ash", 0.0), ("4", 30.0)], &[("elm", 0.0), ("7", 30.0)]];
    let text: [&[(&str, f64)]; 4] = [&[("oak", 0.0)]; 4];
    assert_eq!(open(&[&items[..], &text[..3]].concat()), [(15.0, 30.0)]);
    assert_eq!(open(&[&items[..], &text[..]].concat()), []);
}

#[test]
fn a_block_is_a_headed_text_or_a_paragraph() {
    let grid = |cell: &dyn Fn(usize, usize) -> Vec<Piece>| {
        let at = (0..3).flat_map(|r| (0..2).map(move |c| (r, c)));
        let pieces: Vec<Piece> = at.flat_map(|(r, c)| cell(r, c).into_iter().map(move |p| Piece { row: r, col: c, ..p })).collect();
        cells_are_blocks(&pieces)
    };
    let headed = |size: f64, bold: bool| vec![Piece { size, bold, ..piece(0, 0.0, "Plan") }, piece(0, -12.0, "Write the list")];
    assert!(grid(&|_, _| headed(11.0, false)) && grid(&|_, _| headed(10.0, true)));
    assert!(!grid(&|_, _| headed(10.5, false)));
    let prose = |n: usize, line: &str| (0..n).map(|k| piece(0, -12.0 * k as f64, line)).collect::<Vec<_>>();
    assert!(grid(&|_, _| prose(3, "the pad was set")));
    assert!(!grid(&|_, _| prose(2, "the pad was set")) && !grid(&|_, _| prose(3, "the pad was")));
    assert!(!grid(&|_, _| vec![piece(0, 0.0, "Plan")]));
    // A header row or a label column makes it a table.
    let three: Vec<Piece> = (0..3)
        .flat_map(|r| (0..3).flat_map(move |c| (0..if c == 0 { 1 } else { 3 }).map(move |k| Piece { row: r, col: c, ..piece(0, -12.0 * k as f64, "the pad was set") })))
        .collect();
    assert!(!cells_are_blocks(&three));
    let short = |yes: bool| if yes { vec![piece(0, 0.0, "Plan")] } else { prose(3, "the pad was set") };
    assert!(!grid(&|r, _| short(r == 0)) && !grid(&|_, c| short(c == 0)));
    assert!(!grid(&|_, _| Vec::new()));
}

/// Half of a row's cells are not most of them.
#[test]
fn a_row_half_of_blocks_is_no_row_of_blocks() {
    let cell = |row: usize, col: usize, lines: usize| (0..lines).map(move |k| Piece { row, col, ..piece(0, -12.0 * k as f64, "the pad was set") });
    let grid = |top_left: usize| -> Vec<Piece> {
        (0..3).flat_map(|r| (0..2).flat_map(move |c| cell(r, c, if (r, c) == (0, 0) { top_left } else { 3 }))).collect()
    };
    assert!(cells_are_blocks(&grid(3)));
    assert!(!cells_are_blocks(&grid(1)));
}
