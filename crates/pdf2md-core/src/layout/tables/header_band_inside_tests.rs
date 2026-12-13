// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A leveled band the ruler scan already read (part of) into the table. Synthetic
//! page: a band between rules at 700 and 670 over a frame 50..400, a group
//! rule at 684 under a spanner over value columns 1-2, a stub column at 52
//! and three value columns, four body rows from 660 down.

use super::*;

const SIZE: f64 = 7.0;
const FRAME: (f64, f64) = (50.0, 400.0);
const BODY_Y: f64 = 660.0;
const PITCH: f64 = 10.0;
/// Left edge of the values of the three value columns.
const VALUE_X: [f64; 3] = [150.0, 220.0, 290.0];

fn span(text: &str, x: f64, y: f64) -> Span {
    let advance = 0.5 * SIZE * text.chars().count() as f64;
    Span { text: text.into(), x, y, size: SIZE, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

/// Frame rules, the group rule under `Group` (columns 1-2) and a closing
/// rule under the body.
fn rules() -> Vec<(f64, f64, f64)> {
    vec![(700.0, FRAME.0, FRAME.1), (684.0, 140.0, 240.0), (670.0, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)]
}

/// The spanner line, then the leaf labels over two lines (`Al` / `pha`, ...),
/// the stub label on the lower one.
fn band() -> Vec<Vec<Span>> {
    vec![
        vec![span("Group", 185.0, 690.0)],
        vec![span("Al", 150.0, 680.0), span("Be", 220.0, 680.0), span("Ga", 290.0, 680.0)],
        vec![span("Item", 52.0, 673.0), span("pha", 150.0, 673.0), span("ta", 220.0, 673.0), span("mma", 290.0, 673.0)],
    ]
}

fn body_row(k: usize) -> Vec<String> {
    std::iter::once(format!("Row{k}")).chain((0..3).map(|_| "1,234".to_string())).collect()
}

fn page() -> Vec<Vec<Span>> {
    let mut lines = band();
    for k in 0..4 {
        let y = BODY_Y - PITCH * k as f64;
        let mut line = vec![span(&format!("Row{k}"), 52.0, y)];
        line.extend(VALUE_X.iter().map(|&x| span("1,234", x, y)));
        lines.push(line);
    }
    lines
}

fn seed(start: usize, head: Vec<Vec<String>>) -> TableHit {
    let mut rows = head;
    rows.extend((0..4).map(body_row));
    TableHit { start, end: 6, rows, bbox: BoundingBox::new(52.0, 620.0, 310.0, 700.0) }
}

fn leveled_header() -> [Vec<&'static str>; 2] {
    [vec!["", "Group", "", ""], vec!["Item", "Al pha", "Be ta", "Ga mma"]]
}

fn strs(row: &[String]) -> Vec<&str> {
    row.iter().map(String::as_str).collect()
}

/// The census A-1 defect: the scan seeded the table on the band's top line,
/// one row per line, so no band line was left outside it and the band pass
/// kept the scan's rows (the spanner over the first column it touched, the
/// stacked leaf labels split over rows and fused across columns). A band
/// with group rules states levels the scan cannot read: it is rebuilt even
/// when the table already holds it.
#[test]
fn leveled_band_wholly_inside_the_table_is_rebuilt() {
    let head = vec![
        vec!["Group".into(), String::new(), String::new(), String::new()],
        vec![String::new(), "Al".into(), "Be Ga".into(), String::new()],
        vec!["Item".into(), "pha".into(), "ta mma".into(), String::new()],
    ];
    let out = attach_rule_framed_header_bands(&page(), vec![seed(0, head)], &rules());
    assert_eq!((out[0].start, out[0].end), (0, 6));
    let header = leveled_header();
    assert_eq!(strs(&out[0].rows[0]), header[0], "spanner row");
    assert_eq!(strs(&out[0].rows[1]), header[1], "leaf row");
    assert_eq!(out[0].rows[2..], (0..4).map(body_row).collect::<Vec<_>>()[..], "body rows kept");
}

/// The census B-2 defect: the scan seeded the table on a band line below
/// the spanner and merged two band lines into one row (`Al<br>pha`), so its
/// rows no longer count its lines. Its body rows still read their lines one
/// for one: the rows before them are the band's and are rebuilt.
#[test]
fn band_lines_merged_into_one_row_are_rebuilt_when_the_body_rows_match_their_lines() {
    let head = vec![vec!["Item".into(), "Al<br>pha".into(), "Be<br>ta".into(), "Ga<br>mma".into()]];
    let out = attach_rule_framed_header_bands(&page(), vec![seed(1, head)], &rules());
    assert_eq!((out[0].start, out[0].end), (0, 6));
    let header = leveled_header();
    assert_eq!(strs(&out[0].rows[0]), header[0], "spanner row");
    assert_eq!(strs(&out[0].rows[1]), header[1], "leaf row");
    assert_eq!(out[0].rows.len(), 2 + 4);
}

/// The scan merged two body lines into one row and kept both band lines it
/// holds as rows: as many rows as band-free lines, but they do not read the
/// body lines one for one, so the table is left alone.
#[test]
fn rows_that_do_not_read_the_body_lines_are_left_alone() {
    let mut rows = vec![vec!["Item".into(), "pha".into(), "ta".into(), "mma".into()], body_row(0)];
    let mut merged = body_row(1);
    merged[0] = "Row1 Row2".into();
    rows.extend([merged, body_row(3)]);
    let seed = TableHit { start: 2, end: 6, rows, bbox: BoundingBox::new(52.0, 620.0, 310.0, 700.0) };
    let out = attach_rule_framed_header_bands(&page(), vec![seed.clone()], &rules());
    assert_eq!((out[0].start, &out[0].rows), (2, &seed.rows));
}

/// Without a group rule the band holds no levels to read: a table that
/// already merged its band lines into a row keeps its own header, even when
/// its body rows read their lines one for one.
#[test]
fn band_without_group_rules_merged_into_a_row_is_left_alone() {
    let head = vec![vec!["Item".into(), "Al<br>pha".into(), "Be<br>ta".into(), "Ga<br>mma".into()]];
    let seed = seed(1, head);
    let rules: Vec<_> = rules().into_iter().filter(|r| r.0 != 684.0).collect();
    let out = attach_rule_framed_header_bands(&page(), vec![seed.clone()], &rules);
    assert_eq!((out[0].start, &out[0].rows), (1, &seed.rows));
}
