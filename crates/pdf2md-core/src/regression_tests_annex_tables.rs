//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Borderless statistical annex tables: an indented region/economy stub, two
//! groups of four year columns, right-aligned values with thin-space digit
//! groups ("1 028 356"), raised footnote letters hanging past the value's
//! last digit, and ".." no-data marks. The table must come out as one grid
//! with the years as its header and every value whole. All content is
//! synthetic.

use super::regression_tests_charts::*;
use super::regression_tests_common::*;

/// Body size of the annex values and labels.
const SIZE: f64 = 6.5;
/// Size of a raised footnote letter.
const MARK: f64 = 3.0;
/// Baseline rise of a footnote letter.
const RISE: f64 = 2.1;
/// Row pitch of the annex body.
const PITCH: f64 = 10.3;
/// Gap from the year header's baseline to the first row's, in row pitches.
const HEAD_GAP: f64 = 1.55;
/// Left edge of the stub head; the stub labels sit at three indents right of it.
const STUB_X: f64 = 40.0;
const INDENTS: [f64; 3] = [51.3, 57.0, 62.7];
/// Right edges of the eight value columns: two groups of four years.
const EDGES: [f64; 8] = [227.2, 275.6, 323.9, 372.3, 426.3, 474.7, 523.0, 571.4];
/// A year is centred this far left of its column's right edge.
const YEAR_INSET: f64 = 19.5;
const YEARS: [&str; 4] = ["2000", "2010", "2022", "2023"];

/// Real Helvetica advance of `s` at `size`.
fn advance(s: &str, size: f64) -> f64 {
    s.bytes().map(|b| crate::glyph_data::HELVETICA_WIDTHS[b as usize]).sum::<f64>() * size / 1000.0
}

/// A value right-aligned on `edge`; a footnote letter hangs past the edge.
fn value(p: &mut Page, edge: f64, y: f64, cell: &str) {
    let (v, mark) = match cell.split_once('^') {
        Some((v, m)) => (v, Some(m)),
        None => (cell, None),
    };
    let x = edge - advance(v, SIZE);
    match mark {
        Some(m) => p.runs(x, y, &[(SIZE, 0.0, v), (MARK, RISE, m)]),
        None => p.text(false, SIZE, x, y, v),
    }
}

/// `(indent level, label, eight cells)`.
type Row = (usize, &'static str, [&'static str; 8]);

const ROWS: [Row; 16] = [
    (2, "Dominica Republic", ["1 573", "1 693", "51 882", "56 272^b", "..", "643", "81^b", "1 177^b"]),
    (2, "Grenadina", ["..", "..", "1 990^b", "2 153^b", "..", "..", "99^b", "112^b"]),
    (2, "Hallon", ["95", "625", "2 031", "2 063^c", "..", "..", "..", ".."]),
    (2, "Jamaika", ["3 317", "10 855", "18 332", "18 763^c", "709", "176", "1 136", "1 131^c"]),
    (2, "Saint Kitto", ["..", "..", "1 676^b", "1 709^b", "..", "..", "102^b", "100^b"]),
    (2, "Saint Lucca", ["..", "..", "1 865^b", "2 004^b", "..", "..", "638^b", "635^b"]),
    (2, "Anguila Cay", ["..", "..", "1 382^b", "1 528^b", "..", "..", "94^b", "96^b"]),
    (2, "Arubo", ["1 161", "4 567", "4 686", "4 508^c", "675", "682", "760", "852^c"]),
    (2, "Virgin Isles", ["30 289^c", "265 783^c", "1 028 356^c", "1 068 246^c", "69 041^c", "376 866^c", "128 306^c", "172 465^c"]),
    (2, "Montserra", ["..", "..", "42^b", "49^b", "..", "..", "..", ".."]),
    (0, "Oceanica", ["1 854", "14 694", "31 593", "32 060", "56", "614", "6 055", "5 067"]),
    (1, "Cook Isles", ["..", "..", "181^c", "187^c", "..", "..", "14^c", "14^c"]),
    (1, "Fidji", ["356", "2 963", "5 755", "5 855", "39", "47", "125", "163"]),
    (1, "Kiribato", ["..", "5", "11", "13^c", "..", "2", "1", "1^c"]),
    (1, "Tuvala", ["..", "5", "9^c", "9^c", "..", "..", "..", ".."]),
    (1, "Vanuata", ["61^c", "454", "636", "647^c", "..", "23", "29", "28^c"]),
];

/// The annex page: a bold title, the bold "Region/economy" stub head set left
/// of the indented labels, the year runs centred over their columns in the
/// body face, then the rows.
fn annex_page() -> Page {
    let mut p = Page::default();
    p.text(true, 11.0, STUB_X, 790.0, "Annex table 2 FDI stock, by region and economy, 2000-2023");
    p.text(true, SIZE, 258.3, 772.0, "FDI inward stock");
    p.text(true, SIZE, 455.6, 772.0, "FDI outward stock");
    let head_y = 750.4;
    p.text(true, SIZE, STUB_X, head_y, "Region/economy");
    for (k, edge) in EDGES.iter().enumerate() {
        let year = YEARS[k % YEARS.len()];
        p.text(false, SIZE, edge - YEAR_INSET - advance(year, SIZE) / 2.0, head_y, year);
    }
    let mut y = head_y - HEAD_GAP * PITCH;
    for (level, label, cells) in ROWS {
        p.text(false, SIZE, INDENTS[level], y, label);
        for (edge, cell) in EDGES.iter().zip(cells) {
            value(&mut p, *edge, y, cell);
        }
        y -= PITCH;
    }
    p
}

fn annex_table() -> (String, Vec<Vec<String>>) {
    let md = convert(&annex_page());
    let tables = parse_gfm_tables(&md);
    assert_eq!(tables.len(), 1, "annex rows must form one table:\n{md}");
    (md, tables[0].clone())
}

/// Every annex row keeps its stub label and its eight values in nine cells.
#[test]
fn annex_rows_form_one_nine_column_table() {
    let (md, t) = annex_table();
    assert!(t.iter().all(|r| r.len() == 9), "not nine columns:\n{md}");
    let row = |label: &str| t.iter().find(|r| r[0] == label).unwrap_or_else(|| panic!("{label} row lost:\n{md}")).clone();
    for (_, label, cells) in ROWS {
        assert_eq!(row(label)[1..], cells.map(str::to_string)[..], "{label} values split:\n{md}");
    }
}

/// A raised footnote letter is a plain marker on its value, never a math
/// wrapper and never a value of its own.
#[test]
fn annex_value_marks_are_plain_markers() {
    let (md, t) = annex_table();
    assert!(!md.contains('$'), "math wrapper on a value mark:\n{md}");
    let row = |label: &str| t.iter().find(|r| r[0] == label).unwrap_or_else(|| panic!("{label} row lost:\n{md}")).clone();
    assert_eq!(row("Virgin Isles")[3], "1 028 356^c", "{md}");
    assert_eq!(row("Grenadina")[1..5], ["..", "..", "1 990^b", "2 153^b"].map(str::to_string)[..], "{md}");
}

/// The year runs above the body are the table's header row, under the stub
/// head, though they are set in the body face.
#[test]
fn annex_year_run_is_the_header_row() {
    let (md, t) = annex_table();
    let head: Vec<&str> = t[0].iter().map(|c| c.trim_matches('*')).collect();
    assert_eq!(head[0], "Region/economy", "{md}");
    assert_eq!(head[1..], ["2000", "2010", "2022", "2023", "2000", "2010", "2022", "2023"][..], "{md}");
}
