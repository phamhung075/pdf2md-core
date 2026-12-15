//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Closed grids whose drawn cells hold more than one cell's text: a tall row
//! around a stack of item lines (an invoice's body), and a drawn column around
//! columns set without rules. Each item is a row of its own, while the lines
//! of wrapped text stay in their cell. See `regression_tests_closed_grid`. All
//! content is synthetic.

use super::regression_tests_charts::{convert, flat, Page, PARAS};
use super::regression_tests_closed_grid::{fill, rules, steps, tables, SIZE};

const PITCH: f64 = 12.0;

/// Set each of `rows` on a baseline of its own from `top` down, its cells at
/// `xs`.
fn stack(p: &mut Page, xs: &[f64], top: f64, rows: &[&[&str]]) {
    for (k, row) in rows.iter().enumerate() {
        for (text, &x) in row.iter().zip(xs).filter(|(t, _)| !t.is_empty()) {
            p.text(false, SIZE, x + 5.0, top - 11.0 - PITCH * k as f64, text);
        }
    }
}

/// An invoice: a header, one tall drawn row around all `items`, two rows of
/// totals. Returns the rows of its table.
fn invoice(xs: &[f64; 5], header: &[&str], items: &[&[&str]]) -> Vec<Vec<String>> {
    let bottom = 684.0 - PITCH * items.len() as f64 - 20.0;
    let ys = [700.0, 684.0, bottom, bottom - 16.0, bottom - 32.0];
    let mut p = Page::default();
    rules(&mut p, xs, &ys);
    fill(&mut p, xs, &ys, &[header]);
    stack(&mut p, xs, ys[1], items);
    fill(&mut p, xs, &ys[2..], &[&["Subtotal", "", "", "157.70"], &["Total", "", "", "189.24"]]);
    let mut t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    t.remove(0)
}

const COLS: [f64; 5] = [50.0, 290.0, 370.0, 450.0, 550.0];
const HEADER: [&str; 4] = ["Description", "Qty", "Price", "Amount"];

fn check_invoice(xs: &[f64; 5], items: &[&[&str]]) {
    let mut want = vec![HEADER.to_vec()];
    want.extend(items.iter().map(|i| i.to_vec()));
    want.extend([vec!["Subtotal", "", "", "157.70"], vec!["Total", "", "", "189.24"]]);
    assert_eq!(invoice(xs, &HEADER, items), want);
}

#[test]
fn an_invoice_body_in_one_drawn_row_has_a_row_per_item() {
    check_invoice(
        &COLS,
        &[
            &["Brass hinge 40 mm", "12", "3.20", "38.40"],
            &["Oak board", "4", "18.50", "74.00"],
            &["Wood glue 500 ml", "2", "7.90", "15.80"],
            &["Sand paper set", "10", "1.15", "11.50"],
            &["Screws box", "3", "6.00", "18.00"],
        ],
    );
}

#[test]
fn item_lines_with_units_and_currency_codes_are_rows() {
    check_invoice(
        &COLS,
        &[
            &["Brass hinge 40 mm", "12 pcs", "EUR 3.20", "EUR 38.40"],
            &["Oak board", "4 pcs", "EUR 18.50", "EUR 74.00"],
            &["Wood glue 500 ml", "2 btl", "EUR 7.90", "EUR 15.80"],
            &["Sand paper set", "10 pcs", "EUR 1.15", "EUR 11.50"],
            &["Site work", "3 hrs", "EUR 6.00", "EUR 18.00"],
        ],
    );
}

#[test]
fn an_item_without_a_quantity_keeps_the_others_on_their_lines() {
    check_invoice(
        &COLS,
        &[
            &["Brass hinge 40 mm", "12 pcs", "EUR 3.20", "EUR 38.40"],
            &["Oak board", "4 pcs", "EUR 18.50", "EUR 74.00"],
            &["Delivery", "", "", "EUR 15.80"],
            &["Discount for members", "", "", ""],
            &["Screws box", "3 box", "EUR 6.00", "EUR 18.00"],
        ],
    );
}

#[test]
fn a_long_description_stays_with_its_item() {
    let items: [&[&str]; 5] = [
        &["Brass hinge, polished on both sides, for doors", "12 pcs", "EUR 3.20", "EUR 38.40"],
        &["that open to the left", "", "", ""],
        &["Oak board", "4 pcs", "EUR 18.50", "EUR 74.00"],
        &["Glue", "2 btl", "EUR 7.90", "EUR 15.80"],
        &["Screws", "3 box", "EUR 6.00", "EUR 18.00"],
    ];
    let t = invoice(&COLS, &HEADER, &items);
    assert_eq!(t.len(), 7, "{t:?}");
    assert_eq!(t[1], ["Brass hinge, polished on both sides, for doors that open to the left", "12 pcs", "EUR 3.20", "EUR 38.40"]);
    assert_eq!(t[2..5], items[2..]);
}

#[test]
fn stacks_of_names_are_rows_and_a_blank_stays_on_its_line() {
    let (xs, ys) = ([50.0, 200.0, 350.0, 500.0], [700.0, 684.0, 600.0, 584.0]);
    let rows: [&[&str]; 7] = [
        &["Keeper", "Post", "Shift"],
        &["Nils Berg", "Pier A", "Morning"],
        &["Ida Lund", "Pier B", "Evening"],
        &["Ove Dahl", "Pier C", ""],
        &["Siv Holm", "Pier D", "Night"],
        &["Kai Moe", "Pier E", "Morning"],
        &["Issued by", "Harbour office", ""],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows[..1]);
    stack(&mut p, &xs, ys[1], &rows[1..6]);
    fill(&mut p, &xs, &ys[2..], &rows[6..]);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn columns_without_rules_in_a_drawn_cell_are_columns() {
    // Each plot's drawn cell lists its products with rate, unit and timing.
    let (xs, ys) = ([50.0, 290.0, 350.0, 410.0, 470.0], [700.0, 684.0, 630.0, 576.0, 522.0]);
    let inner = [65.0, 160.0, 195.0, 255.0];
    let products: [&[&str]; 4] = [&["ALPHA MIX", "6.4", "oz/a", "A"], &["BORA 280", "32", "fl oz/a", "C"], &["CALDO AMS", "2.5", "% v/v", "A"], &["DELTA", "0.5", "pt/a", "D"]];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Plot  Product", "Jun", "Jul", "Aug"]]);
    let mut want = vec![vec!["Plot Product".to_string(), String::new(), String::new(), String::new(), "Jun".into(), "Jul".into(), "Aug".into()]];
    for (k, &top) in ys[1..4].iter().enumerate() {
        let own: Vec<&[&str]> = (0..4).map(|i| products[(i + k) % 4]).collect();
        stack(&mut p, &inner, top, &own);
        let values = [0, 1, 2].map(|j| format!("{}", 20 + 7 * k + j));
        let plot = format!("{}", k + 1);
        fill(&mut p, &xs, &[top], &[&[&plot, &values[0], &values[1], &values[2]]]);
        for (i, product) in own.into_iter().enumerate() {
            let mut row: Vec<String> = product.iter().map(|c| c.to_string()).collect();
            if i == 0 {
                row[0] = format!("{plot} {}", row[0]);
            }
            row.extend(values.iter().map(|v| if i == 0 { v.clone() } else { String::new() }));
            want.push(row);
        }
    }
    assert_eq!(tables(&p), [want]);
}

#[test]
fn item_columns_without_rules_stay_apart() {
    // Quantity and price stand in the description's drawn column.
    let (xs, ys) = ([50.0, 450.0, 550.0], [700.0, 684.0, 600.0, 584.0, 568.0]);
    let items: [&[&str]; 5] =
        [&["Brass hinge 40 mm", "12", "3.20"], &["Oak board", "4", "18.50"], &["Wood glue 500 ml", "2", "7.90"], &["Sand paper set", "10", "1.15"], &["Screws box", "3", "6.00"]];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Parts in the set", "Amount"], &["", "157.70"], &["Subtotal", "157.70"], &["Total", "189.24"]]);
    stack(&mut p, &[50.0, 270.0, 350.0], ys[1], &items);
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0][0], ["Parts in the set", "", "", "Amount"]);
    for (k, item) in items.iter().enumerate() {
        assert_eq!(t[0][k + 1][..3], **item, "{t:?}");
        assert_eq!(t[0][k + 1][3], if k == 0 { "157.70" } else { "" });
    }
    assert_eq!(t[0][6..], [["Subtotal", "", "", "157.70"], ["Total", "", "", "189.24"]]);
}

#[test]
fn a_header_of_several_lines_over_a_stack_stays_one_row() {
    let (xs, ys) = ([50.0, 200.0, 350.0, 500.0], [700.0, 660.0, 590.0, 574.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Type", "Width\nInner\nmm", "Load\nLimit\nkN"]]);
    let items: [&[&str]; 5] = [&["DA-050", "50", ""], &["DA-063", "63", "12"], &["DA-075", "75", "15"], &["DA-100", "100", ""], &["DA-125", "125", "24"]];
    stack(&mut p, &xs, ys[1], &items);
    fill(&mut p, &xs, &ys[2..], &[&["Made of", "steel", ""]]);
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0][0], ["Type", "Width Inner mm", "Load Limit kN"]);
    assert_eq!(t[0][1..6], items);
}

#[test]
fn cells_wrapped_into_equally_many_lines_stay_whole() {
    let rows: [&[&str]; 4] = [
        &["Hazard", "Effect", "Control"],
        &["Wet floor\nnear the\nback door", "Someone\ncan slip\nand fall", "Put mats\ndown and\nset signs"],
        &["Loose\nwires in\nthe hall", "A shock\nor a fire\ncan start", "Call the\nfitter at\nonce"],
        &["Noise", "Hearing", "Plugs"],
    ];
    let (xs, ys) = ([50.0, 170.0, 290.0, 410.0], [700.0, 684.0, 640.0, 596.0, 580.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn lists_side_by_side_stay_in_their_cells() {
    let (xs, ys) = ([50.0, 290.0, 530.0], [700.0, 684.0, 640.0, 596.0]);
    let rows: [&[&str]; 3] = [
        &["For", "Against"],
        &["- Short way to school\n- Quiet street\n- Large garden", "- Old roof\n- Narrow stairs\n- Far from work"],
        &["- Low rent\n- New windows\n- Kind neighbours", "- No lift\n- Damp cellar\n- Small kitchen"],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn values_under_one_label_stay_in_its_row() {
    // Every estimate has its error and its test under it.
    let (xs, ys) = ([50.0, 200.0, 350.0, 500.0], steps(700.0, 40.0, 4));
    let rows: [&[&str]; 4] = [
        &["Term", "Model one", "Model two"],
        &["Income", "0.45\n(0.12)\n[0.30]", "0.41\n(0.10)\n[0.20]"],
        &["Size of the farm", "1.45\n(0.32)\n[0.35]", "1.41\n(0.30)\n[0.25]"],
        &["Age", "2.45\n(0.42)\n[0.45]", "2.41\n(0.40)\n[0.35]"],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}

#[test]
fn values_set_off_the_baselines_of_their_names_stay_beside_them() {
    // The numbers stand half a line below the items they belong to.
    let (xs, ys) = ([50.0, 250.0, 350.0, 450.0], [700.0, 684.0, 610.0, 594.0]);
    let items: [&[&str]; 5] = [&["Brass hinge", "12", "38.40"], &["Oak board", "4", "74.00"], &["Wood glue", "2", "15.80"], &["Sand paper", "10", "11.50"], &["Screws", "3", "18.00"]];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Item", "Qty", "Amount"]]);
    stack(&mut p, &xs, ys[1], &items.map(|i| &i[..1]));
    stack(&mut p, &xs[1..], ys[1] - 0.5 * PITCH, &items.map(|i| &i[1..]));
    fill(&mut p, &xs, &ys[2..], &[&["Total", "", "157.70"]]);
    let t = tables(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0][1..6], items);
}

#[test]
fn a_shorter_stack_among_stacks_is_rows_too() {
    let (xs, ys) = ([50.0, 250.0, 450.0], [700.0, 684.0, 640.0, 610.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Tool", "Owner"], &["Rake\nSpade\nHoe", "Ann Lee\nBo Ray\nCy Dunn"], &["Rope\nTar", "Di Fox\nEd Gray"]]);
    let want = [["Tool", "Owner"], ["Rake", "Ann Lee"], ["Spade", "Bo Ray"], ["Hoe", "Cy Dunn"], ["Rope", "Di Fox"], ["Tar", "Ed Gray"]];
    assert_eq!(tables(&p), [want]);
}

#[test]
fn a_text_boxed_under_a_form_is_no_row_of_it() {
    let (xs, ys) = ([50.0, 170.0, 300.0, 420.0, 550.0], [700.0, 682.0, 664.0, 646.0, 560.0]);
    let mut p = Page::default();
    for &y in &ys {
        p.line(xs[0], y, xs[4], y);
    }
    for (k, &x) in xs.iter().enumerate() {
        p.line(x, if k == 0 || k == 4 { ys[4] } else { ys[3] }, x, ys[0]);
    }
    let rows: [&[&str]; 3] = [&["Status", "Closed", "Start", "May"], &["Owner", "Nora Ek", "Due", "June"], &["Version", "Three", "Done", "All"]];
    fill(&mut p, &xs, &ys, &rows);
    let text = PARAS[0];
    p.para(xs[0] + 6.0, ys[3] - 14.0, 480.0, &[text, PARAS[1]].join(" "));
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
    assert!(flat(&convert(&p)).contains(text), "{}", convert(&p));
}

#[test]
fn records_with_columns_no_gutter_parts_are_left_to_the_text() {
    // Ratio and p-value share a drawn cell; the interval under the ratio
    // reaches across the space between them.
    let (xs, ys) = ([50.0, 200.0, 310.0, 420.0], [700.0, 684.0, 620.0, 556.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &[&["Group", "Fatigue", "Sleep"]]);
    for (k, &top) in ys[1..3].iter().enumerate() {
        for (line, label) in [(0, "Low dose"), (2, "High dose")] {
            let y = top - 11.0 - PITCH * line as f64;
            p.text(false, SIZE, xs[0] + 5.0, y, label);
            for &x in &xs[1..3] {
                p.text(false, SIZE, x + 5.0, y, &format!("{}.82", k + line));
                p.text(false, SIZE, x + 60.0, y, "0.01");
                p.text(false, SIZE, x + 5.0, y - PITCH, "(1.68, 4.72, 5)");
            }
        }
    }
    assert!(!tables(&p).iter().flatten().flatten().any(|c| c.contains("2.82 0.01 (1.68")), "{:?}", tables(&p));
}

#[test]
fn a_stack_beside_a_column_ruled_in_groups_has_a_row_per_item() {
    // Only the last column is ruled between the groups; two of its boxes are
    // empty.
    let (xs, ys) = ([50.0, 200.0, 350.0, 500.0], [700.0, 684.0, 636.0, 624.0, 606.0]);
    let mut p = Page::default();
    rules(&mut p, &xs, &[ys[0], ys[1], ys[4]]);
    p.line(xs[2], ys[2], xs[3], ys[2]);
    p.line(xs[2], ys[3], xs[3], ys[3]);
    let rows: [&[&str]; 7] = [
        &["Type", "Load", "Travel"],
        &["DA-025", "25", "24"],
        &["DA-050", "50", "24"],
        &["DA-063", "63", "24"],
        &["DA-075", "75", "24"],
        &["DA-100", "100", ""],
        &["DA-125", "125", "24"],
    ];
    fill(&mut p, &xs, &ys, &rows[..1]);
    stack(&mut p, &xs, ys[1], &rows[1..]);
    assert_eq!(tables(&p), [rows.map(|r| r.to_vec())]);
}

#[test]
fn a_wrapped_label_beside_several_rows_stays_whole() {
    let (xs, ys) = ([50.0, 170.0, 350.0, 500.0], steps(700.0, 16.0, 5));
    let mut p = Page::default();
    rules(&mut p, &xs, &[ys[0], ys[1], ys[5]]);
    for &y in &ys[2..5] {
        p.line(xs[1], y, xs[3], y);
    }
    let rows: [&[&str]; 5] = [&["Group", "Keeper", "Boats"], &["", "Nils Berg", "12"], &["", "Ida Lund", "15"], &["", "Ove Dahl", "18"], &["", "Siv Holm", "21"]];
    fill(&mut p, &xs, &ys, &rows);
    // Its lines break on their own pitch, between the rows' baselines.
    for (k, line) in ["Harbour", "North", "Side"].into_iter().enumerate() {
        p.text(false, SIZE, xs[0] + 5.0, ys[1] - 20.0 - 12.5 * k as f64, line);
    }
    let mut want = rows.map(|r| r.to_vec());
    want[1][0] = "Harbour North Side";
    assert_eq!(tables(&p), [want]);
}

#[test]
fn the_lines_of_a_timetables_lessons_stay_together() {
    // Subject, room and teacher under one hour are one lesson.
    let (xs, ys) = ([50.0, 130.0, 260.0, 390.0, 520.0], [700.0, 684.0, 640.0, 596.0]);
    let rows: [&[&str]; 3] = [
        &["Hour", "Monday", "Tuesday", "Friday"],
        &["9:00", "Maths\nRoom 4\nMr Holt", "Music\nHall\nMs Lind", "Art\nRoom 7\nMs Berg"],
        &["10:00", "Sport\nYard\nMr Ray", "Maths\nRoom 4\nMr Holt", "French\nRoom 2\nMr Dunn"],
    ];
    let mut p = Page::default();
    rules(&mut p, &xs, &ys);
    fill(&mut p, &xs, &ys, &rows);
    assert_eq!(tables(&p), [rows.map(|r| r.iter().map(|c| c.replace('\n', " ")).collect::<Vec<_>>())]);
}
