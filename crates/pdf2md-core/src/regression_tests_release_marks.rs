// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A statistical release that sets its footnote marks at the labels' own
//! size and only raises them (revision letters on column labels raised far
//! enough to form a visual line of their own, note numbers on stub labels,
//! a note list `2,4`), under year spanners that cover some of the columns,
//! each over a rule of its own. The marks render as superscripts on their
//! labels and each spanner sits in the first column under its rule. All
//! content is synthetic.

use super::regression_tests_charts::{convert, Page};
use super::regression_tests_common::*;

const SIZE: f64 = 9.84;
/// Rise of a revision letter on a column label, and of a note number on a
/// stub label.
const LETTER_RISE: f64 = 6.0;
const NOTE_RISE: f64 = 2.64;
const STUB_X: f64 = 40.0;
/// Right edge of the first value column, and the column pitch.
const FIRST_RIGHT: f64 = 250.0;
const PITCH: f64 = 45.6;
const COLUMN_LABELS: [(&str, &str); 8] = [("2021", ""), ("2022", ""), ("2023", ""), ("Q3", ""), ("Q4", ""), ("Q1", ""), ("Q2", "r"), ("Oct", "p")];
/// Year spanners: label, first and last column under its rule.
const SPANNERS: [(&str, usize, usize); 2] = [("2025", 3, 4), ("2026", 5, 7)];
const ROW_PITCH: f64 = 9.84;
const SPANNER_Y: f64 = 690.0;
const LABEL_Y: f64 = 670.0;

fn right_edge(k: usize) -> f64 {
    FIRST_RIGHT + PITCH * k as f64
}

fn helvetica_width(s: &str) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * SIZE / 1000.0
}

fn release_page() -> Page {
    let mut p = Page::default();
    p.text(false, SIZE, STUB_X, 730.0, "Placeholder Credit Outstanding");
    p.text(false, SIZE, STUB_X, 718.0, "Seasonally adjusted. Billions of placeholder units.");
    p.line(STUB_X, 704.0, right_edge(7), 704.0);
    for (label, a, b) in SPANNERS {
        let (x0, x1) = (right_edge(a) - 0.8 * PITCH, right_edge(b));
        p.centred(SIZE, 0.5 * (x0 + x1), SPANNER_Y, label);
        p.line(x0, SPANNER_Y - 1.2, x1, SPANNER_Y - 1.2);
    }
    for (k, (label, mark)) in COLUMN_LABELS.iter().enumerate() {
        p.runs(right_edge(k) - helvetica_width(label), LABEL_Y, &[(SIZE, 0.0, label), (SIZE, LETTER_RISE, mark)]);
    }
    p.line(STUB_X, LABEL_Y - 9.0, right_edge(7), LABEL_Y - 9.0);
    let stubs: [(&str, &str); 6] =
        [("Total change (annual rate)", "2"), ("Revolving", ""), ("Lending", "3"), ("Total flow (annual rate)", "2,4"), ("Revolving", ""), ("Lending", "3")];
    let mut y = LABEL_Y - 30.0;
    for (r, (stub, mark)) in stubs.iter().enumerate() {
        p.runs(STUB_X, y, &[(SIZE, 0.0, stub), (SIZE, NOTE_RISE, mark)]);
        for k in 0..COLUMN_LABELS.len() {
            p.right(SIZE, right_edge(k), y, &format!("{},{}{}.{}", 1 + r, k, r, k));
        }
        y -= ROW_PITCH;
    }
    p
}

#[test]
fn full_size_raised_marks_and_ruled_spanners_read_as_in_print() {
    let md = convert(&release_page());
    let tables = parse_gfm_tables(&md);
    let table = tables.iter().find(|t| t.iter().flatten().any(|c| c.starts_with("Oct"))).unwrap_or_else(|| panic!("no table:\n{md}"));
    let labels = table.iter().find(|r| r.iter().any(|c| c.starts_with("Oct"))).expect("column label row");
    assert_eq!(labels[1..], ["2021", "2022", "2023", "Q3", "Q4", "Q1", "Q2$^{r}$", "Oct$^{p}$"], "{md}");
    let spanners = table.iter().find(|r| r.iter().any(|c| c == "2026")).expect("spanner row");
    assert_eq!(spanners[1..], ["", "", "", "2025", "", "2026", "", ""], "{md}");
    let stubs: Vec<&str> = table.iter().map(|r| r[0].as_str()).collect();
    for want in ["Total change (annual rate)$^{2}$", "Lending$^{3}$", "Total flow (annual rate)$^{2,4}$"] {
        assert!(stubs.contains(&want), "{want} missing in {stubs:?}\n{md}");
    }
    assert!(!table.iter().any(|r| r.iter().skip(1).all(|c| c.is_empty() || c.len() == 1)), "marks left as a row:\n{md}");
}
