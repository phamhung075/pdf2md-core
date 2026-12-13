// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The asterisk-note pass wired into page rendering: a synthetic page after
//! the Federal Reserve Supervision and Regulation Report (Nov 2024) table 2,
//! a table that stars a value and explains the mark in a note under it.

use super::tests_common::*;
use super::*;

/// One text line: each `(x, text)` run shown at baseline `y`.
fn line_ops(y: f64, runs: &[(f64, &str)]) -> Vec<Operation> {
    runs.iter().flat_map(|&(x, t)| show_at(x, y, t)).collect()
}

/// The note's `*` is a run of its own, set apart from the note's text: on its
/// own it reads as a list bullet, so the rendered page must keep it escaped.
#[test]
fn star_note_under_a_starred_table_value_renders_escaped() {
    let mut ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(10.0)]),
    ];
    let rows: [[&str; 3]; 4] = [
        ["Portfolio", "Number", "Assets"],
        ["LISCC", "8", "12,900"],
        ["Regional", "105*", "4,300"],
        ["Community", "3,430", "2,100"],
    ];
    for (ri, row) in rows.iter().enumerate() {
        let y = 700.0 - ri as f64 * 20.0;
        let runs: Vec<(f64, &str)> = row.iter().enumerate().map(|(ci, c)| (50.0 + ci as f64 * 150.0, *c)).collect();
        ops.extend(line_ops(y, &runs));
    }
    ops.extend(line_ops(600.0, &[(50.0, "*"), (62.0, "Includes 104 holding companies.")]));
    ops.push(Operation::new("ET", vec![]));
    let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 595.0, 842.0]);
    let pt = extract_page_glyphs(&doc, page_id, true, true, false).expect("page text");
    assert!(pt.tables >= 1, "the grid must be recovered as a table:\n{}", pt.text);
    assert!(pt.text.contains("105*"), "starred value missing:\n{}", pt.text);
    assert!(pt.text.contains("\\* Includes 104"), "star note lost its mark:\n{}", pt.text);
}
