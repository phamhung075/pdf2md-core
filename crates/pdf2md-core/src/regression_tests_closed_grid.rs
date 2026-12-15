//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Closed grids: tables whose every cell is bounded by drawn rules, read from
//! the grid alone. The cells hold words only, wrap, span or outnumber the
//! columns other passes accept; one page fails on any of those without it.
//! What must stay no table is in `regression_tests_closed_grid_guards`. All
//! content is synthetic.

use super::regression_tests_charts::{convert, flat, Page, PARAS};
use super::regression_tests_common::*;

pub(crate) const SIZE: f64 = 9.0;
const LEAD: f64 = 11.0;
const PAD: f64 = 5.0;

/// Draw every row rule and every column rule of a grid in full.
pub(crate) fn rules(p: &mut Page, xs: &[f64], ys: &[f64]) {
    for &y in ys {
        p.line(xs[0], y, xs[xs.len() - 1], y);
    }
    for &x in xs {
        p.line(x, ys[ys.len() - 1], x, ys[0]);
    }
}

/// Set `text` (its lines split at `\n`) in the top left corner of a cell.
pub(crate) fn cell(p: &mut Page, x: f64, top: f64, text: &str) {
    for (k, line) in text.split('\n').enumerate().filter(|(_, l)| !l.is_empty()) {
        p.text(false, SIZE, x + PAD, top - LEAD - k as f64 * LEAD, line);
    }
}

pub(crate) fn fill(p: &mut Page, xs: &[f64], ys: &[f64], rows: &[&[&str]]) {
    for (row, &top) in rows.iter().zip(ys) {
        for (text, &x) in row.iter().zip(xs) {
            cell(p, x, top, text);
        }
    }
}

/// The page's tables with cell line breaks read as spaces.
pub(crate) fn tables(p: &Page) -> Vec<Vec<Vec<String>>> {
    let plain = |c: String| strip_emphasis(&c).replace("<br>", " ").trim().to_string();
    let rows = |t: Vec<Vec<String>>| t.into_iter().map(|r| r.into_iter().map(plain).collect()).collect();
    parse_gfm_tables(&convert(p)).into_iter().map(rows).collect()
}

pub(crate) fn steps(top: f64, pitch: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|k| top - k as f64 * pitch).collect()
}

#[test]
fn a_grid_of_words_is_a_table() {
    let (xs, ys) = ([60.0, 190.0, 330.0, 450.0, 540.0], steps(700.0, 18.0, 6));
    let rows: [&[&str]; 6] = [
        &["Station", "Keeper", "Duty", "Boat"],
        &["North pier", "Anna Field", "Lamp and fog horn", ""],
        &["Harbour side", "", "", ""],
        &["Old quay", "", "Tide gauge", "Skiff"],
        &["Gull rock", "Cora Lind and Finn", "", "Tender"],
        &["West mole", "Dan Holt", "", ""],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    // Centred: no two cells of a column start together.
    for (row, top) in rows.iter().zip(&ys) {
        for (text, x) in row.iter().zip(xs.windows(2)).filter(|(t, _)| !t.is_empty()) {
            p.centred(SIZE, 0.5 * (x[0] + x[1]), top - LEAD, text);
        }
    }
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn wrapped_cells_of_two_columns_stay_whole() {
    let (xs, ys) = ([60.0, 200.0, 540.0], [700.0, 682.0, 640.0, 598.0, 567.0]);
    let rows: [&[&str]; 4] = [
        &["Finding", "What it may mean"],
        &["Loose strap on\nthe left side", "The buckle was closed before the pad was set\nand has to be opened again by two people\nwho hold the frame"],
        &["Dull edge", "The stone was dry, or the blade was held\ntoo flat against it"],
        &["Noise", "A bearing without grease"],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn a_grid_of_fourteen_columns_keeps_them_all() {
    let xs: Vec<f64> = std::iter::once(30.0).chain((0..14).map(|k| 90.0 + 36.0 * k as f64)).collect();
    let ys = steps(700.0, 40.0, 4);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    let mut want = Vec::new();
    for (r, label) in ["", "Outlays", "Visits", "Calls\nreturned by\nthe desk"].into_iter().enumerate() {
        let mut row = vec![label.to_string()];
        row.extend((0..13).map(|c| if r == 0 { format!("M{:02}", c + 1) } else { format!("{}", r * 100 + c * 7) }));
        fill(&mut p, &xs, &ys[r..], &[&row.iter().map(String::as_str).collect::<Vec<_>>()]);
        row[0] = label.replace('\n', " ");
        want.push(row);
    }
    assert_eq!(tables(&p), [want]);
}

#[test]
fn sides_without_a_stroke_are_stated_by_the_rules_ending_there() {
    // No left border, and no rule above the header.
    let (xs, ys) = ([60.0, 300.0, 540.0], steps(700.0, 20.0, 4));
    let rows: [&[&str]; 4] =
        [&["Step", "Winter course"], &["Last day to apply", "Ninth of January"], &["Late entry ends", "Tenth of March"], &["Bills are sent", "Within the week"]];
    let mut p = Page::default();
    for &y in &ys[1..] {
        p.line(xs[0], y, xs[2], y);
    }
    for &x in &xs[1..] {
        p.line(x, ys[4], x, ys[0]);
    }
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn spanning_cells_keep_their_text_in_the_first_row_and_column() {
    let (xs, ys) = ([60.0, 180.0, 300.0, 420.0], steps(700.0, 18.0, 5));
    let mut p = Page::default();
    for (k, &y) in ys.iter().enumerate() {
        // Rows 3 and 4 share one label cell.
        p.line(if k == 4 { xs[1] } else { xs[0] }, y, xs[3], y);
    }
    for (k, &x) in xs.iter().enumerate() {
        // The title spans every column.
        p.line(x, ys[5], x, if k == 0 || k == 3 { ys[0] } else { ys[1] });
    }
    let rows: [&[&str]; 5] = [
        &["Courses of the first year and their teachers", "", ""],
        &["Course", "Teacher", "Room"],
        &["Weaving", "Ida Brook", "Loft"],
        &["Pottery", "Jon Vale", "Cellar"],
        &["", "Kim Ash", "Yard"],
    ];
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn row_numbers_beside_the_tables_own_rules_are_no_chart_axis() {
    let (xs, ys) = ([60.0, 110.0, 290.0, 400.0, 540.0], steps(700.0, 19.0, 11));
    let names = ["Amber Works", "Birch House", "Cedar Arts", "Dune Studio", "Elm Press", "Fern Glass", "Grove Maps", "Hazel Ink", "Iris Lamps", "Juniper Co"];
    let mut p = Page::default();
    // The rules are painted bars, which a chart's plot area has too.
    for &y in &ys {
        p.bar(xs[0], y, xs[4] - xs[0], 0.5, 0.0);
    }
    for &x in &xs {
        p.bar(x, ys[11], 0.5, ys[0] - ys[11], 0.0);
    }
    fill(&mut p, &xs, &ys, &[&["Booth", "Company", "Contact", "Site"]]);
    let mut want = vec![vec!["Booth".to_string(), "Company".into(), "Contact".into(), "Site".into()]];
    for (k, name) in names.into_iter().enumerate() {
        // Only the first booths are taken.
        let taken = |text: String| if k < 3 { text } else { String::new() };
        let initial = (b'A' + k as u8) as char;
        let row = [format!("{}", 100 + k), taken(name.to_string()), taken(format!("Person {initial}")), taken(format!("site{initial}.example"))];
        fill(&mut p, &xs, &ys[k + 1..], &[&row.each_ref().map(String::as_str)]);
        want.push(row.to_vec());
    }
    assert_eq!(tables(&p), [want]);
}

#[test]
fn no_column_gutter_runs_through_a_closed_grid() {
    let mut p = Page::default();
    let mut y = p.para(60.0, 740.0, 480.0, PARAS[0]);
    let (xs, ys) = ([60.0, 180.0, 300.0, 420.0, 540.0], steps(y, 40.0, 5));
    rules(&mut p, &xs, &ys);
    let rows: [&[&str]; 5] = [
        &["Goal", "Action", "Owner", "When"],
        &["More shade\nin the yard", "Plant six young\ntrees by the wall", "Garden group\nand school", "Early spring"],
        &["Safer paths", "Lay new stones\nand fill holes", "Road crew", "Summer"],
        &["Less noise", "Move the bins\naway from rooms", "House team", "At once"],
        &["Clean water", "Change the filter\nin each tap", "Plumber", "Each month"],
    ];
    fill(&mut p, &xs, &ys, &rows);
    y = ys[5] - 24.0;
    p.para(60.0, y, 480.0, PARAS[1]);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn painted_cells_parted_by_white_seams_are_a_grid() {
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], steps(700.0, 22.0, 4));
    let mut p = Page::default();
    for r in ys.windows(2) {
        for c in xs.windows(2) {
            let (x0, x1, y0, y1) = (c[0], c[1] - 3.0, r[1], r[0] - 3.0);
            p.fill_path(x0, y0, x1, y1, 0.85);
        }
    }
    let rows: [&[&str]; 4] = [&["Aim", "Measure", "State"], &["Open data", "Sets on the portal", "Done"], &["Short forms", "Questions dropped", "Under way"], &["One login", "Services joined", "Planned"]];
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn a_tall_label_cell_labels_each_row_beside_it() {
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], steps(700.0, 18.0, 5));
    let mut p = Page::default();
    for (k, &y) in ys.iter().enumerate() {
        p.line(if (2..5).contains(&k) { xs[1] } else { xs[0] }, y, xs[3], y);
    }
    for &x in &xs {
        p.line(x, ys[5], x, ys[0]);
    }
    let rows: [&[&str]; 5] =
        [&["Craft", "Hall", "Guide"], &["Basket making", "East", "Lea"], &["Bookbinding", "West", "Max"], &["Candle dipping", "North", "Nia"], &["Dyeing", "South", "Otto"]];
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn a_number_off_the_baseline_stays_off_the_value() {
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], steps(700.0, 20.0, 4));
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Event", "Planned", "Held"], &["Meetings", "4", ""], &["Open days", "6", ""], &["Talks", "9", "12"]]);
    p.runs(xs[2] + PAD, ys[1] - LEAD, &[(SIZE, 0.0, "4"), (5.5, 3.5, "13")]);
    p.runs(xs[2] + PAD, ys[2] - LEAD, &[(SIZE, 0.0, "7"), (SIZE, -2.5, "15")]);
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0][1], ["Meetings", "4", "4^13"]);
    assert_eq!(t[0][2], ["Open days", "6", "7 15"]);
    assert!(flat(&convert(&p)).contains("Talks"));
}

#[test]
fn cells_drawn_as_frames_are_a_grid() {
    // Every cell is a stroked `re`.
    let (xs, ys) = ([60.0, 180.0, 300.0, 420.0], [700.0, 683.0, 644.0, 616.0, 599.0]);
    let rows: [&[&str]; 4] = [
        &["Fabric", "Colour", "Shelf"],
        &["Cotton and\nflax in one\nweave", "Sand", "Top, beside\nthe window"],
        &["Linen", "Moss, or the\npaler green", "Low"],
        &["Wool", "Rust", "Middle"],
    ];
    let mut p = Page::default();
    for (x, y) in xs.windows(2).flat_map(|x| ys.windows(2).map(move |y| (x, y))) {
        p.frame(x[0], y[1], x[1] - x[0], y[0] - y[1]);
    }
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn a_shaded_header_above_the_rules_stays_the_header() {
    let (xs, ys) = ([60.0, 180.0, 300.0, 420.0], steps(700.0, 17.0, 6));
    let rows: [&[&str]; 6] =
        [&["Fabric", "Rolls", "Metres"], &["Cotton", "12", "340"], &["Linen", "7", "215"], &["Wool", "9", "188"], &["Silk", "3", "64"], &["Hemp", "5", "120"]];
    let mut p = Page::default();
    p.bar(xs[0], ys[1], xs[3] - xs[0], ys[0] - ys[1], 0.8);
    rules(&mut p, &xs, &ys[1..]);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn a_value_and_its_unit_on_uneven_baselines_are_one_line() {
    // The unit is drawn first, a little above the value before it.
    let (xs, ys) = ([60.0, 220.0, 380.0, 540.0], steps(700.0, 20.0, 4));
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    for (k, value) in ["3.33", "0.24", "1.07"].into_iter().enumerate() {
        let y = ys[k + 1] - LEAD;
        p.text(false, SIZE, xs[2] + PAD + 21.0, y + 2.0, ["kg", "m", "s"][k]);
        p.text(false, SIZE, xs[2] + PAD, y - 2.0, value);
    }
    fill(&mut p, &xs, &ys, &[&["Quantity", "Symbol", "Value"], &["Modal mass", "mB", ""], &["Length", "LB", ""], &["Period", "TB", ""]]);
    let t = tables(&p);
    assert_eq!(t, [[["Quantity", "Symbol", "Value"], ["Modal mass", "mB", "3.33 kg"], ["Length", "LB", "0.24 m"], ["Period", "TB", "1.07 s"]]]);
}

/// The advance of `text` in the tests' body face at `size`.
fn advance(text: &str, size: f64) -> f64 {
    text.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

#[test]
fn a_note_mark_is_set_as_a_mark_whatever_line_it_is_read_on() {
    let (xs, ys) = ([60.0, 260.0, 400.0, 540.0], steps(700.0, 24.0, 4));
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Variable", "Small", "Large"], &["", "0.9", "1.4"], &["", "", ""], &["Length", "1.0 m", "1.7 m"]]);
    // A blank lies under the mark.
    let (x, y, label) = (xs[0] + PAD, ys[1] - LEAD, "Change in real GDP");
    p.runs(x, y, &[(SIZE, 0.0, label), (5.3, 3.4, "1")]);
    p.text(false, SIZE, x + advance(label, SIZE) - 0.3, y, " ");
    // The label beside it stands higher: the mark is read on its line.
    let y = ys[2] - LEAD;
    p.text(false, SIZE, x, y, "Mass of the table");
    p.runs(xs[1] + PAD, y - 4.7, &[(SIZE, 0.0, "60 g")]);
    p.runs(xs[2] + PAD, y - 4.7, &[(SIZE, 0.0, "76 g"), (5.3, 3.4, "a")]);
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0][1], ["Change in real GDP$^{1}$", "0.9", "1.4"]);
    assert_eq!(t[0][2], ["Mass of the table", "60 g", "76 g$^{a}$"]);
}

#[test]
fn a_blank_set_off_the_line_parts_no_word() {
    // An address drawn in runs; a raised blank lies over the joint.
    let (xs, ys) = ([60.0, 220.0, 540.0], steps(700.0, 20.0, 3));
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Desk", "Address"], &["Courses", ""], &["Grants", "grants.example.org"]]);
    let (x, y) = (xs[1] + PAD, ys[1] - LEAD);
    p.runs(x, y, &[(SIZE, 0.0, "see https://desk.cd"), (SIZE, 0.0, "l.example.org/nine")]);
    let before = advance("see https://desk.cd", SIZE);
    p.text(false, SIZE, x + before - 1.2, y + 2.7, " ");
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(t[0][1][1].contains("desk.cdl.example.org/nine") && !t[0][1][1].contains("cd l"), "{t:?}");
}
