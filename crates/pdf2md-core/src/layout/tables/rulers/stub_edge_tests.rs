// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The stub column's left edge for a hierarchical stub whose labels start at
//! several indents and share no ruler. Synthetic geometry only.

use super::*;

/// Ruler tolerance and column gutter of the synthetic windows.
const TOL: f64 = 1.5;
const GUTTER: f64 = 6.0;
/// The window's rulers: right edges of three value columns.
const RULERS: [f64; 3] = [227.2, 275.6, 323.9];

/// One row: a label starting at `x` with the given width, then values ending
/// on the rulers.
fn row(x: f64, w: f64) -> RowInfo {
    let mut words = vec![WordTok { text: "Label".into(), x0: x, x1: x + w }];
    words.extend(RULERS.iter().map(|&e| WordTok { text: "1 234".into(), x0: e - 14.0, x1: e }));
    RowInfo {
        starts: words.iter().map(|w| w.x0).collect(),
        ends: words.iter().map(|w| w.x1).collect(),
        words,
        size: 6.5,
    }
}

fn stub_edge(label_starts: &[(f64, f64)]) -> Vec<f64> {
    let info: Vec<RowInfo> = label_starts.iter().map(|&(x, w)| row(x, w)).collect();
    let rows: Vec<usize> = (0..info.len()).collect();
    with_stub_edge(&info, &rows, RULERS.to_vec(), GUTTER, TOL)
}

/// Labels at two shared indents (and one outer label) give the stub its edge
/// at the leftmost label start.
#[test]
fn indented_stub_gets_its_left_edge() {
    let out = stub_edge(&[(51.3, 30.0), (57.0, 40.0), (57.1, 25.0), (62.7, 44.0), (62.5, 31.0), (62.6, 50.0)]);
    assert_eq!(out[0], 51.3, "{out:?}");
    assert_eq!(out[1..], RULERS[..]);
}

/// Labels ending together (right-aligned chart labels) start each at its own
/// place and share no indent; a flush stub at one indent is no hierarchy.
/// Neither gains a ruler.
#[test]
fn right_aligned_or_flush_labels_gain_no_stub_edge() {
    let right_aligned = [(120.0, 60.0), (140.0, 40.0), (100.0, 80.0), (152.0, 28.0)];
    assert_eq!(stub_edge(&right_aligned), RULERS.to_vec(), "right-aligned labels");
    let flush = [(40.0, 30.0), (40.1, 50.0), (39.9, 20.0), (40.0, 44.0)];
    assert_eq!(stub_edge(&flush), RULERS.to_vec(), "flush stub");
}

/// UNCTAD WIR 2024 p176: a block of economies flush at one indent under a
/// single, less indented subregion label ("Central America") that crosses the
/// economies' edge and vetoes it. The flush indent, shared by most rows, and
/// the parent label left of it are a two-level stub: its edge is the parent's
/// start, so the labels are not bucketed with the first value column.
#[test]
fn flush_economies_under_one_parent_label_get_the_stub_edge() {
    let out = stub_edge(&[(62.4, 40.0), (62.4, 25.0), (62.4, 30.0), (56.7, 44.0), (62.4, 20.0), (62.5, 28.0)]);
    assert_eq!(out[0], 56.7, "{out:?}");
    assert_eq!(out[1..], RULERS[..]);
}

/// A shared start held by a minority of the rows, beside labels starting each
/// at its own place, is no stub level: no edge is added.
#[test]
fn minority_shared_start_with_scattered_labels_gains_no_stub_edge() {
    let scattered = [(120.0, 60.0), (120.1, 60.0), (100.0, 80.0), (152.0, 28.0), (90.0, 30.0)];
    assert_eq!(stub_edge(&scattered), RULERS.to_vec());
}
