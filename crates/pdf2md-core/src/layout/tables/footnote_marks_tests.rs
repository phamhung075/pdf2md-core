// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the table footnote-mark pass. Synthetic text only.

use super::*;

fn sp(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = 0.5 * size * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn hit(rows: Vec<Vec<&str>>) -> TableHit {
    TableHit {
        start: 0,
        end: 0,
        rows: rows.into_iter().map(|r| r.into_iter().map(String::from).collect()).collect(),
        bbox: crate::models::BoundingBox::new(0.0, 0.0, 1.0, 1.0),
    }
}

#[test]
fn raised_small_digit_after_a_label_is_a_footnote() {
    let line = vec![sp("Placeholder loan", 100.0, 500.0, 8.0), sp("s", 164.0, 500.0, 8.0), sp("1", 168.0, 503.2, 6.0), sp("1,392", 300.0, 500.0, 8.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Placeholder loans1", "1,392"]])]);
    assert_eq!(out[0].rows[0], vec!["Placeholder loans$^{1}$", "1,392"]);
}

#[test]
fn raised_digits_after_a_year_are_a_footnote() {
    let line = vec![sp("1995", 100.0, 500.0, 7.0), sp("10", 114.2, 502.6, 4.5), sp("16,240", 300.0, 500.0, 7.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["199510", "16,240"]])]);
    assert_eq!(out[0].rows[0], vec!["1995$^{10}$", "16,240"]);
}

#[test]
fn marker_picks_the_row_its_line_reads_not_empty_cells() {
    let line = vec![sp("1999", 100.0, 500.0, 7.0), sp("9", 114.0, 502.6, 4.5), sp("1,000", 200.0, 500.0, 7.0), sp("4.5", 250.0, 500.0, 7.0)];
    let rows = vec![vec!["2021", "19999", "", "", ""], vec!["19999", "1,000", "4.5"]];
    let out = mark_cell_footnotes(&[line], vec![hit(rows)]);
    assert_eq!(out[0].rows[0][1], "19999");
    assert_eq!(out[0].rows[1][0], "1999$^{9}$");
}

#[test]
fn marker_without_row_evidence_rewrites_the_first_occurrence() {
    let line = vec![sp("Placeholder loan", 100.0, 500.0, 8.0), sp("s", 164.0, 500.0, 8.0), sp("1", 168.0, 503.2, 6.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Placeholder loans1", "5"], vec!["Placeholder loans1", "6"]])]);
    assert_eq!(out[0].rows[0][0], "Placeholder loans$^{1}$");
    assert_eq!(out[0].rows[1][0], "Placeholder loans1");
}

#[test]
fn raised_digit_after_a_non_year_number_is_not_a_footnote() {
    for base in ["1234", "2,500", "1799", "2100", "19950", "01995"] {
        let x1 = 100.0 + 3.5 * base.len() as f64;
        let line = vec![sp(base, 100.0, 500.0, 7.0), sp("2", x1, 502.6, 4.5)];
        let glued = format!("{base}2");
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
        assert_eq!(out[0].rows[0][0], glued, "rewrote {base}");
    }
}

#[test]
fn baseline_digit_or_value_is_not_a_footnote() {
    for line in [
        vec![sp("Class", 100.0, 500.0, 8.0), sp("1", 120.0, 500.0, 8.0)],
        vec![sp("10", 100.0, 500.0, 8.0), sp("2", 108.0, 503.2, 6.0)],
        vec![sp("Class", 100.0, 500.0, 8.0), sp("1", 140.0, 503.2, 6.0)],
    ] {
        let glued: String = line.iter().map(|s| s.text.as_str()).collect();
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
        assert_eq!(out[0].rows[0][0], glued, "rewrote a non-marker");
    }
}

/// A release's revision letters (`r` revised, `p` preliminary) set small
/// and raised on a month label, as on a statistical release's header row
/// (label 8.97pt, letter 4.98pt, raised 3.81pt).
fn month_with_letter(month: &str, letter: &str) -> Vec<Span> {
    let x1 = 100.0 + 4.485 * month.chars().count() as f64;
    vec![sp(month, 100.0, 500.0, 8.97), sp(letter, x1, 503.81, 4.98), sp("103.4", 200.0, 500.0, 8.97)]
}

#[test]
fn raised_small_letter_after_a_label_is_a_mark() {
    for (month, letter) in [("May", "r"), ("June", "r"), ("Sept.", "r"), ("Oct.", "p")] {
        let glued = format!("{month}{letter}");
        let out = mark_cell_footnotes(&[month_with_letter(month, letter)], vec![hit(vec![vec![glued.as_str(), "103.4"]])]);
        assert_eq!(out[0].rows[0][0], format!("{month}$^{{{letter}}}$"), "{glued}");
    }
}

#[test]
fn raised_small_letter_after_a_quarter_label_is_a_mark() {
    let out = mark_cell_footnotes(&[month_with_letter("Q2", "r")], vec![hit(vec![vec!["Q2r", "103.4"]])]);
    assert_eq!(out[0].rows[0][0], "Q2$^{r}$");
    // A raised digit on a label ending in a digit stays an exponent.
    let line = vec![sp("CO2", 100.0, 500.0, 8.0), sp("1", 112.0, 503.2, 6.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["CO21", "5"]])]);
    assert_eq!(out[0].rows[0][0], "CO21");
}

#[test]
fn raised_small_letter_in_a_header_cell_is_a_mark() {
    let base = PlacedWord { text: "Aug.", x0: 100.0, x1: 117.9, y: 500.0, size: 8.97 };
    let mark = PlacedWord { text: "r", x0: 117.9, x1: 119.6, y: 503.81, size: 4.98 };
    assert!(is_raised_mark(&mark, &base));
    let upper = PlacedWord { text: "R", ..mark };
    assert!(!is_raised_mark(&upper, &base), "an upper-case letter is a word, not a mark");
}

#[test]
fn letter_on_the_baseline_or_a_raised_letter_group_is_not_a_mark() {
    for line in [
        // Same size, same baseline: part of the word.
        vec![sp("Total", 100.0, 500.0, 8.0), sp("s", 120.0, 500.0, 8.0)],
        // A raised group of letters (an abbreviation's superscript tail).
        vec![sp("M", 100.0, 500.0, 8.0), sp("me", 104.0, 503.2, 5.0)],
        // An ordinal suffix on a number.
        vec![sp("1", 100.0, 500.0, 8.0), sp("st", 104.0, 503.2, 5.0)],
        vec![sp("21", 100.0, 500.0, 8.0), sp("r", 108.0, 503.2, 5.0)],
    ] {
        let glued: String = line.iter().map(|s| s.text.as_str()).collect();
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5"]])]);
        assert_eq!(out[0].rows[0][0], glued, "rewrote a non-marker");
    }
}

#[test]
fn raised_digit_after_a_letter_abbreviation_is_a_footnote() {
    let line = vec![sp("Sept.", 100.0, 500.0, 8.0), sp("2", 120.0, 503.2, 6.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Sept.2", "5"]])]);
    assert_eq!(out[0].rows[0][0], "Sept.$^{2}$");
    let line = vec![sp("2.", 100.0, 500.0, 8.0), sp("5", 108.0, 503.2, 6.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["2.5", "5"]])]);
    assert_eq!(out[0].rows[0][0], "2.5", "a decimal is not a marked abbreviation");
}

/// A statistical release that sets its footnote marks at the label's own
/// size and raises them (9.84pt label and mark; a digit on a stub label
/// raised 2.64pt, a revision letter on a header label raised 6pt).
const FULL_SIZE: f64 = 9.84;
const FULL_SIZE_DIGIT_RISE: f64 = 2.64;
const FULL_SIZE_LETTER_RISE: f64 = 6.0;

/// `label` then `mark` raised by `rise` at its end, both at `size`, then a
/// value.
fn label_with_mark(label: &str, mark: &str, rise: f64, size: f64) -> Vec<Span> {
    let x1 = 26.0 + 0.5 * FULL_SIZE * label.chars().count() as f64;
    vec![sp(label, 26.0, 500.0, FULL_SIZE), sp(mark, x1, 500.0 + rise, size), sp("5.4", 300.0, 500.0, FULL_SIZE)]
}

#[test]
fn raised_full_size_digit_after_a_label_is_a_footnote() {
    let line = label_with_mark("       Nonrevolving", "3", FULL_SIZE_DIGIT_RISE, FULL_SIZE);
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Nonrevolving3", "5.4"]])]);
    assert_eq!(out[0].rows[0], vec!["Nonrevolving$^{3}$", "5.4"]);
}

#[test]
fn raised_full_size_letter_in_a_header_cell_is_a_mark() {
    let base = PlacedWord { text: "Q2", x0: 560.76, x1: 573.89, y: 396.72, size: FULL_SIZE };
    let mark = PlacedWord { text: "r", x0: 573.89, x1: 577.17, y: 396.72 + FULL_SIZE_LETTER_RISE, size: FULL_SIZE };
    assert!(is_raised_mark(&mark, &base));
}

/// Guard: a full-size digit only slightly off the label's baseline (a
/// baseline jitter, not a superscript) stays glued, as does a larger one.
#[test]
fn full_size_digit_barely_raised_or_larger_is_not_a_footnote() {
    for (rise, size) in [(0.15 * FULL_SIZE, FULL_SIZE), (FULL_SIZE_DIGIT_RISE, 1.1 * FULL_SIZE)] {
        let line = label_with_mark("Nonrevolving", "3", rise, size);
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Nonrevolving3", "5.4"]])]);
        assert_eq!(out[0].rows[0][0], "Nonrevolving3", "rise {rise} size {size}");
    }
}

/// A list of notes on one label ("2,4") is one mark.
#[test]
fn raised_mark_list_after_a_label_is_one_footnote() {
    for (rise, size) in [(FULL_SIZE_DIGIT_RISE, FULL_SIZE), (3.2, 6.0)] {
        let line = label_with_mark("Total flow (annual rate)", "2,4", rise, size);
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Total flow (annual rate)2,4", "5.4"]])]);
        assert_eq!(out[0].rows[0][0], "Total flow (annual rate)$^{2,4}$", "size {size}");
    }
}

/// Guard: a comma that does not separate two note numbers is not a list.
#[test]
fn malformed_mark_list_is_not_a_footnote() {
    for mark in [",4", "2,", "2,,", "a,b"] {
        let line = label_with_mark("Total flow", mark, 3.2, 6.0);
        let glued = format!("Total flow{mark}");
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5.4"]])]);
        assert_eq!(out[0].rows[0][0], glued, "{mark:?}");
    }
}

/// Guard: a raised comma group longer than a list of notes (a figure such
/// as `12,345` set above a label) is not a mark; it stays glued.
#[test]
fn long_comma_group_raised_on_a_label_is_not_a_footnote() {
    for mark in ["12,345", "1,2,3,4"] {
        let line = label_with_mark("Total flow", mark, 3.2, 6.0);
        let glued = format!("Total flow{mark}");
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![glued.as_str(), "5.4"]])]);
        assert_eq!(out[0].rows[0][0], glued, "{mark:?}");
    }
}

/// Column labels with their raised marks put on a visual line of their own
/// above them (`r` / `p` on `Q2`, `Aug`, `Oct`), at full size or smaller.
fn marks_over_labels(mark_size: f64, rise: f64) -> Vec<Vec<Span>> {
    let y = 500.0;
    let labels = [("2025", 100.0), ("Q2", 150.0), ("Aug", 200.0), ("Oct", 250.0)];
    let label_line: Vec<Span> = labels.iter().map(|&(t, x)| sp(t, x, y, FULL_SIZE)).collect();
    let end = |k: usize| label_line[k].x + label_line[k].advance;
    let marks = vec![sp("r", end(1), y + rise, mark_size), sp("r", end(2), y + rise, mark_size), sp("p", end(3), y + rise, mark_size)];
    let data = ["1.0", "2.0", "3.0", "4.0"].iter().enumerate().map(|(k, t)| sp(t, 100.0 + 50.0 * k as f64, y - 20.0, FULL_SIZE)).collect();
    vec![marks, label_line, data]
}

fn lines_hit(rows: Vec<Vec<&str>>, end: usize) -> TableHit {
    TableHit { end, ..hit(rows) }
}

#[test]
fn marks_on_a_line_of_their_own_over_column_labels_are_footnotes() {
    for (size, rise) in [(FULL_SIZE, FULL_SIZE_LETTER_RISE), (5.0, 4.0)] {
        let rows = vec![vec!["", "2025", "Q2r", "Augr", "Octp"], vec!["Alpha", "1.0", "2.0", "3.0", "4.0"]];
        let out = mark_cell_footnotes(&marks_over_labels(size, rise), vec![lines_hit(rows, 2)]);
        assert_eq!(out[0].rows[0], vec!["", "2025", "Q2$^{r}$", "Aug$^{r}$", "Oct$^{p}$"], "size {size}");
    }
}

/// Guard: a line of short tokens set apart from the labels below (a row of
/// its own, not marks abutting them) is not read as their marks.
#[test]
fn a_line_of_tokens_not_abutting_the_labels_below_is_not_marks() {
    let mut lines = marks_over_labels(FULL_SIZE, FULL_SIZE_LETTER_RISE);
    for s in lines[0].iter_mut() {
        s.x += 2.0 * FULL_SIZE;
    }
    let rows = vec![vec!["", "2025", "Q2r", "Augr", "Octp"]];
    let out = mark_cell_footnotes(&lines, vec![lines_hit(rows, 2)]);
    assert_eq!(out[0].rows[0], vec!["", "2025", "Q2r", "Augr", "Octp"]);
}

/// A mark-only line whose marks follow a blank run (a word space set before
/// each raised letter) reads the same.
#[test]
fn marks_after_blank_runs_on_their_own_line_are_footnotes() {
    let mut lines = marks_over_labels(5.0, 4.0);
    let blanks: Vec<Span> = lines[0].iter().map(|m| sp(" ", m.x - 1.0, m.y, m.size)).collect();
    lines[0].extend(blanks);
    lines[0].sort_by(|a, b| a.x.total_cmp(&b.x));
    let rows = vec![vec!["", "2025", "Q2r", "Augr", "Octp"]];
    let out = mark_cell_footnotes(&lines, vec![lines_hit(rows, 2)]);
    assert_eq!(out[0].rows[0], vec!["", "2025", "Q2$^{r}$", "Aug$^{r}$", "Oct$^{p}$"]);
}

/// Small marks of a release's spaced note list (H.8 "loans^15, 16"): the
/// label, then `parts` each at `(text, rise)`, abutting left to right.
fn label_with_spaced_list(label: &str, parts: &[(&str, f64)]) -> Vec<Span> {
    let mut x = 26.0 + 0.5 * FULL_SIZE * label.chars().count() as f64;
    let mut line = vec![sp(label, 26.0, 500.0, FULL_SIZE)];
    for (text, rise) in parts {
        let s = sp(text, x, 500.0 + rise, 6.0);
        x += s.advance;
        line.push(s);
    }
    line.push(sp("289.6", 300.0, 500.0, FULL_SIZE));
    line
}

/// A note list set as separate raised runs with spaced separators ("15 ",
/// ", ", "16"), all at the same mark size and rise, is one mark, rendered as
/// the engine's compact list (`$^{15,16}$`) whatever spacing the cell kept.
#[test]
fn raised_spaced_mark_list_runs_are_one_footnote() {
    for (parts, cell) in [
        (vec![("15 ", 3.2), (", ", 3.2), ("16", 3.2)], "All other consumer loans15 , 16"),
        (vec![("15", 3.2), (", ", 3.2), ("16", 3.2)], "All other consumer loans15, 16"),
        (vec![("15, 16", 3.2)], "All other consumer loans15, 16"),
    ] {
        let line = label_with_spaced_list("All other consumer loans", &parts);
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![cell, "289.6"]])]);
        assert_eq!(out[0].rows[0][0], "All other consumer loans$^{15,16}$", "{parts:?}");
    }
}

/// Guard: a list part off the mark's geometry (a number on the label's
/// baseline, or a run set larger than the mark) is not part of the note list:
/// the number after the separator stays out of the mark.
#[test]
fn a_list_part_off_the_mark_geometry_is_not_a_footnote() {
    for parts in [
        vec![("15", 3.2), (", ", 0.0), ("16", 0.0)],
        vec![("15", 3.2), (", ", 3.2), ("16", 0.0)],
    ] {
        let line = label_with_spaced_list("All other consumer loans", &parts);
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["All other consumer loans15, 16", "289.6"]])]);
        assert_not_listed(&out[0].rows[0][0]);
    }
    let mut line = label_with_spaced_list("All other consumer loans", &[("15", 3.2), (", ", 3.2)]);
    let big = sp("16", line[2].x + line[2].advance, 503.2, FULL_SIZE);
    line.insert(3, big);
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["All other consumer loans15, 16", "289.6"]])]);
    assert_not_listed(&out[0].rows[0][0]);
}

fn assert_not_listed(cell: &str) {
    assert!(!cell.contains("16}$") && cell.ends_with(", 16"), "{cell}");
}

/// Guard: a separator or note number set well right of the run before it
/// (not abutting) is another token, not part of the mark's note list.
#[test]
fn a_list_part_not_abutting_the_run_before_it_is_not_a_footnote() {
    for gap_at in [2, 3] {
        let mut line = label_with_spaced_list("All other consumer loans", &[("15", 3.2), (", ", 3.2), ("16", 3.2)]);
        for s in line[gap_at..4].iter_mut() {
            s.x += 2.0 * FULL_SIZE;
        }
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["All other consumer loans15, 16", "289.6"]])]);
        assert_not_listed(&out[0].rows[0][0]);
    }
}

/// Guard: raised runs listing more notes than a mark list holds (see
/// `MAX_MARK_LIST_CHARS`: "15, 16, 17") are not a note list, nor is any
/// prefix of them: the cell is left as built.
#[test]
fn a_raised_run_list_longer_than_a_mark_list_is_not_a_footnote() {
    let parts = [("15 ", 3.2), (", ", 3.2), ("16 ", 3.2), (", ", 3.2), ("17", 3.2)];
    for cell in ["All other consumer loans15, 16, 17", "All other consumer loans15 , 16 , 17"] {
        let line = label_with_spaced_list("All other consumer loans", &parts);
        let out = mark_cell_footnotes(&[line], vec![hit(vec![vec![cell, "289.6"]])]);
        assert_eq!(out[0].rows[0][0], cell);
    }
}

/// A raised `+` names a variant of the label it follows (Census's
/// `Official+` poverty measure), set as a note mark: prose renders it
/// `Official$^{+}$`, and so does a table cell.
#[test]
fn raised_plus_after_a_label_is_a_mark() {
    let line = vec![sp("Official", 100.0, 500.0, 7.0), sp("+", 128.0, 502.6, 4.5), sp("12.9", 300.0, 500.0, 7.0)];
    let out = mark_cell_footnotes(&[line], vec![hit(vec![vec!["Official+", "12.9"]])]);
    assert_eq!(out[0].rows[0], vec!["Official$^{+}$", "12.9"]);
}

#[test]
fn only_a_blank_under_touching_glyphs_and_off_their_line_is_left_out() {
    let left = |blank_y: f64, next_x: f64| without_covered_blanks(&[sp("loan", 100.0, 500.0, 8.0), sp(" ", 112.0, blank_y, 8.0), sp("book", next_x, 500.0, 8.0)]).len();
    assert_eq!(left(496.0, 116.0), 2);
    // On their own line it is a word space the font's widths hide.
    assert_eq!(left(500.0, 116.0), 3);
    assert_eq!(left(496.0, 119.0), 3);
}
