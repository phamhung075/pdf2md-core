// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A statistical table split into blocks by centred band labels
//! ("Outstanding amounts", "Transactions", "Growth rates"): each block's rows
//! hold right-aligned values in the same columns, and the later blocks carry
//! signed values ("-38.7") and lone "-" no-data placeholders whose ragged left
//! edges seed spurious start rulers. Synthetic geometry only.

use super::tests_common::*;
use super::*;

/// Font size of every synthetic line.
const SIZE: f64 = 7.0;
/// Helvetica advances in em.
const DIGIT_EM: f64 = 0.556;
const PERIOD_EM: f64 = 0.278;
const HYPHEN_EM: f64 = 0.333;
const LETTER_EM: f64 = 0.5;
/// Value-column right edges (ten right-aligned columns).
const RIGHTS: [f64; 10] = [149.8, 190.3, 230.7, 278.4, 318.9, 359.4, 407.1, 447.6, 488.0, 528.5];
/// Row stub: the year at the left margin, the period code a word space right.
const STUB_X: f64 = 62.5;
const PERIOD_X: f64 = 80.2;
/// Baseline step between body rows, and between a band label and its rows.
const ROW_PITCH: f64 = 9.0;
const BAND_PITCH: f64 = 15.0;
const TOP_Y: f64 = 600.0;
/// The provisional-data superscript "(p)": its size, advance, rise and the gap
/// after the period label it marks.
const MARK: &str = "(p)";
const MARK_SIZE: f64 = 2.8;
const MARK_ADVANCE: f64 = 3.2;
const MARK_RISE: f64 = 2.5;
const MARK_GAP: f64 = 2.9;

fn advance(text: &str) -> f64 {
    text.chars()
        .map(|c| match c {
            '.' | ',' => PERIOD_EM,
            '-' => HYPHEN_EM,
            c if c.is_ascii_digit() => DIGIT_EM,
            _ => LETTER_EM,
        })
        .sum::<f64>()
        * SIZE
}

fn word(text: &str, x: f64, y: f64) -> Span {
    sz(text, x, y, advance(text), SIZE)
}

/// One body row: the stub ("2023 Q3" is two words a word space apart, "Q4"
/// sits alone at the period position) and ten right-aligned values.
fn body_row(stub: &str, values: [&str; 10], y: f64) -> Vec<Span> {
    let mut line = Vec::new();
    if let Some(period) = stub.strip_suffix(MARK) {
        // A provisional mark set as a small superscript run a hair after the
        // period label ("Aug.⁽ᵖ⁾").
        line.push(word(period, PERIOD_X, y));
        let x = PERIOD_X + advance(period) + MARK_GAP;
        line.push(sz(MARK, x, y + MARK_RISE, MARK_ADVANCE, MARK_SIZE));
    } else {
        match stub.split_once(' ') {
        Some((year, period)) => {
            line.push(word(year, STUB_X, y));
            line.push(word(period, PERIOD_X, y));
        }
        None if stub.starts_with(|c: char| c.is_ascii_digit()) => line.push(word(stub, STUB_X, y)),
        None => line.push(word(stub, PERIOD_X, y)),
        }
    }
    for (c, v) in values.iter().enumerate() {
        line.push(word(v, RIGHTS[c] - advance(v), y));
    }
    line
}

/// A band label centred over the value area: it starts on one column's right
/// edge and ends just short of the next one, as the real labels do.
fn band_label(text: &str, y: f64) -> Vec<Span> {
    let w = advance(text);
    vec![sz(text, RIGHTS[3] + 0.1, y, w.min(RIGHTS[4] - RIGHTS[3] - 1.6), SIZE)]
}

type Block = Vec<(&'static str, [&'static str; 10])>;

fn outstanding() -> Block {
    vec![
        ("2021", ["736.1", "6,884.3", "1,838.9", "37.1", "1,999.0", "3,009.3", "1,376.4", "410.6", "128.5", "136.8"]),
        ("2022", ["648.6", "6,744.4", "1,783.1", "45.9", "2,110.6", "2,804.8", "1,333.6", "375.4", "137.2", "147.2"]),
        ("2023", ["461.3", "7,319.8", "1,826.4", "90.5", "2,416.6", "2,986.2", "1,859.3", "246.0", "155.0", "152.6"]),
        ("2023 Q3", ["455.9", "7,123.0", "1,824.6", "72.9", "2,355.9", "2,869.6", "1,633.6", "291.6", "153.8", "163.3"]),
        ("Q4", ["461.3", "7,319.8", "1,826.4", "90.5", "2,416.6", "2,986.2", "1,859.3", "246.0", "155.0", "152.6"]),
    ]
}

fn transactions() -> Block {
    vec![
        ("2021", ["25.4", "-38.7", "-74.9", "-5.0", "-39.7", "81.0", "-112.2", "-121.7", "-8.3", "-4.3"]),
        ("2022", ["-83.4", "46.8", "-89.0", "-4.4", "0.5", "139.8", "-68.3", "-190.1", "10.4", "18.0"]),
        ("2023", ["-193.6", "323.1", "24.7", "40.1", "231.1", "27.1", "459.2", "-201.8", "19.7", "9.0"]),
        ("2023 Q3", ["-29.1", "91.4", "16.9", "11.4", "44.5", "18.7", "130.5", "-64.9", "-13.3", "-6.0"]),
        ("Q4", ["5.4", "62.5", "-11.3", "17.6", "65.7", "-9.4", "176.2", "-6.5", "1.2", "-10.7"]),
        ("2024 May", ["6.8", "11.4", "-1.1", "1.2", "3.2", "8.1", "61.6", "21.1", "-4.5", "-12.4"]),
        ("June", ["-31.5", "26.8", "5.2", "0.8", "1.6", "19.2", "-20.8", "78.9", "23.5", "11.4"]),
        ("Aug.(p)", ["32.3", "21.8", "0.5", "0.0", "20.7", "0.6", "44.4", "35.8", "26.4", "15.8"]),
    ]
}

/// Growth rates: signed values and lone "-" no-data placeholders.
fn growth() -> Block {
    vec![
        ("2021", ["3.6", "-0.6", "-3.9", "-11.9", "-2.0", "2.7", "-", "-", "-6.0", "-3.0"]),
        ("2022", ["-11.4", "0.7", "-4.8", "-13.0", "-0.1", "4.9", "-", "-", "7.8", "12.7"]),
        ("2023 Q3", ["-30.2", "4.7", "1.4", "48.8", "10.5", "1.9", "-", "-", "5.6", "14.2"]),
        ("Q4", ["-29.7", "4.7", "1.4", "80.2", "10.8", "0.9", "-", "-", "14.3", "6.0"]),
        ("2024 May", ["-10.4", "4.7", "0.6", "85.0", "11.2", "0.5", "-", "-", "-6.1", "-8.6"]),
        ("June", ["-14.5", "4.6", "0.7", "78.4", "10.1", "1.1", "-", "-", "11.1", "4.3"]),
        ("Aug.(p)", ["-2.8", "4.1", "0.2", "63.2", "9.5", "0.8", "-", "-", "19.5", "7.6"]),
    ]
}

/// Visual lines top to bottom: each block's rows under its band label (the
/// first block has none); returns the lines and each band label's index.
fn page(blocks: &[(&str, Block)]) -> (Vec<Vec<Span>>, Vec<usize>) {
    let mut lines = Vec::new();
    let mut labels = Vec::new();
    let mut y = TOP_Y;
    for (label, rows) in blocks {
        if !label.is_empty() {
            y += ROW_PITCH - BAND_PITCH;
            labels.push(lines.len());
            lines.push(band_label(label, y));
            y -= BAND_PITCH;
        }
        for (stub, vals) in rows {
            lines.push(body_row(stub, *vals, y));
            y -= ROW_PITCH;
        }
    }
    (lines, labels)
}

fn two_block_page() -> (Vec<Vec<Span>>, usize) {
    let (lines, labels) = page(&[("", outstanding()), ("Transactions", transactions())]);
    (lines, labels[0])
}

/// The block under a band label is its own grid: no window opened on it may
/// reach back over the band label into rows an earlier table already emitted
/// (the overlapping hit is dropped downstream and the block falls to one value
/// per line).
#[test]
fn block_under_band_label_does_not_reannex_the_block_above() {
    let (lines, label) = two_block_page();
    let hits = find_tables(&lines);
    for (i, a) in hits.iter().enumerate() {
        for b in &hits[i + 1..] {
            assert!(
                a.end < b.start || b.end < a.start,
                "hits {}-{} and {}-{} overlap",
                a.start, a.end, b.start, b.end
            );
        }
    }
    let last = lines.len() - 1;
    assert!(
        hits.iter().any(|h| h.start > label - 1 && h.start <= label + 1 && h.end == last),
        "block 2 is not one table: {:?}",
        hits.iter().map(|h| (h.start, h.end)).collect::<Vec<_>>()
    );
}

/// Every block keeps the stub column plus the ten value columns: a stub
/// split over two positions ("2023" + "Q3", "Q4" alone) and a right edge two
/// equal stubs happen to share ("June" twice) are not columns of their own.
#[test]
fn signed_blocks_under_band_labels_keep_eleven_columns() {
    let (lines, _) = page(&[
        ("", outstanding()),
        ("Transactions", transactions()),
        ("Growth rates", growth()),
    ]);
    let hits = find_tables(&lines);
    let body: Vec<&Vec<String>> = hits.iter().flat_map(|h| h.rows.iter()).filter(|r| r.iter().filter(|c| !c.is_empty()).count() > 1).collect();
    let stubs: Vec<&str> = body.iter().map(|r| r[0].as_str()).collect();
    for r in &body {
        assert_eq!(r.len(), 11, "row {r:?} has {} cells; hits {:?}", r.len(), hits.iter().map(|h| (h.start, h.end, h.rows.first().map_or(0, |r| r.len()))).collect::<Vec<_>>());
    }
    for (stub, blocks) in [("2023 Q3", 3), ("Q4", 3), ("2024 May", 2), ("June", 2), ("Aug. (p)", 2)] {
        let n = stubs.iter().filter(|s| **s == stub).count();
        assert_eq!(n, blocks, "stub {stub:?} not a whole first cell in each block: {stubs:?}");
    }
    assert_eq!(body.len(), outstanding().len() + transactions().len() + growth().len());
}

/// Font size of the key/value statement below.
const KV_SIZE: f64 = 7.0;

/// A key/value statement (label run, right-aligned amount run) whose
/// sub-section labels ("Cases closed:") sit between amount rows: `(baseline,
/// runs as (text, x, advance))`, as a real report draws them.
fn key_value_statement() -> Vec<Vec<Span>> {
    let rows: Vec<(f64, Vec<(&str, f64, f64)>)> = vec![
        (624.4, vec![("Cases received:", 43.0, 50.18)]),
        (613.6, vec![("Number", 50.0, 24.89), ("22,211", 523.4, 21.41)]),
        (602.8, vec![("Amount of tax and penalty in dispute [2]", 50.0, 122.96), ("8,570,513", 513.7, 31.14)]),
        (592.0, vec![("Cases closed:", 43.0, 43.96)]),
        (581.1, vec![("Number", 50.0, 24.89), ("34,907", 523.4, 21.41)]),
        (570.3, vec![("Amount of tax and penalty in dispute [2]", 50.0, 122.96), ("5,523,672", 513.7, 31.14)]),
        (559.5, vec![("Amount of tax and penalty on decision [3]:", 50.0, 130.35)]),
        (548.7, vec![("Total ", 57.0, 17.51), ("1,834,693", 513.7, 31.14)]),
        (537.9, vec![("Default or dismissed", 57.0, 63.41), ("438,408", 519.5, 25.3)]),
        (527.1, vec![("Settled ", 57.0, 23.74), ("1,279,211", 513.7, 31.14)]),
        (516.3, vec![("Tried and decided ", 57.0, 57.97), ("117,074", 519.5, 25.3)]),
        (505.5, vec![("Cases (excluding appeals) pending September 30, 2023:", 43.0, 176.65)]),
        (494.7, vec![("Number", 50.0, 24.89), ("25,653", 523.4, 21.41)]),
        (483.9, vec![("Amount of tax and penalty in dispute [2]", 50.0, 122.96), ("44,625,168", 509.8, 35.03)]),
        (473.0, vec![("Cases on appeal pending September 30, 2023:", 43.0, 146.7)]),
        (462.2, vec![("Number pending September 30, 2023", 50.0, 117.12), ("303", 533.1, 11.68)]),
        (451.4, vec![("Amount of tax and penalty pending September 30, 2023 [2]", 50.0, 183.28), ("2,463,279", 513.7, 31.14)]),
    ];
    rows.into_iter()
        .map(|(y, runs)| runs.into_iter().map(|(t, x, adv)| sz(t, x, y, adv, KV_SIZE)).collect())
        .collect()
}

/// A window seeded on the row right below the table above (no band label
/// between) still reaches back over that table's last row: the overlap is
/// the continuation the render merges into one table, not a second table.
#[test]
fn seed_right_below_a_table_still_continues_it() {
    let lines = key_value_statement();
    let hits = find_tables(&lines);
    let md = crate::layout::tables::render_with_tables(&lines, &hits, 792.0, None);
    let tables = md.lines().filter(|l| l.starts_with("| ---")).count();
    let spans: Vec<(usize, usize)> = hits.iter().map(|h| (h.start, h.end)).collect();
    assert!(md.contains("44,625,168") && md.contains("25,653"), "{md}");
    assert_eq!(tables, 1, "statement split into {tables} tables {spans:?}:\n{md}");
}

/// Value-column right edges of a ten-country fiscal table (43.4pt pitch).
const FISCAL_RIGHTS: [f64; 10] = [141.6, 184.9, 228.3, 271.7, 315.0, 358.4, 401.8, 445.1, 488.4, 531.8];
/// Its row stub: the year, then the quarter a word space right.
const FISCAL_STUB_X: f64 = 59.1;
const FISCAL_PERIOD_X: f64 = 76.8;
/// Column labels right-aligned on the value edges; the long ones nearly fill
/// their column, so a few neighbours stand closer than a gutter.
const COUNTRIES: [&str; 10] = ["Latvia", "Lithuania", "Luxembourg", "Malta", "Netherlands", "Austria", "Portugal", "Slovenia", "Slovakia", "Finland"];
/// The band label's words `(text, x0, x1)`, centred over the value area.
const FISCAL_BAND_LABEL: [(&str, f64, f64); 4] =
    [("Government", 247.2, 284.8), ("deficit", 287.1, 304.9), ("(-)/surplus", 307.5, 338.2), ("(+)", 340.9, 348.6)];
/// The column-number row under them, right-aligned on the same edges.
const COLUMN_NUMBERS: [&str; 10] = ["11", "12", "13", "14", "15", "16", "17", "18", "19", "20"];

fn fiscal_body() -> Vec<(&'static str, [&'static str; 10])> {
    vec![
        ("2020", ["-4.4", "-6.5", "-3.4", "-9.4", "-3.7", "-8.0", "-5.8", "-7.6", "-5.3", "-5.6"]),
        ("2021", ["-7.2", "-1.1", "0.5", "-7.6", "-2.2", "-5.8", "-2.9", "-4.6", "-5.2", "-2.8"]),
        ("2022", ["-4.6", "-0.6", "-0.3", "-5.5", "-0.1", "-3.3", "-0.3", "-3.0", "-1.7", "-0.4"]),
        ("2023", ["-2.2", "-0.8", "-1.3", "-4.9", "-0.3", "-2.7", "1.2", "-2.5", "-4.9", "-2.7"]),
        ("2023 Q2", ["-3.0", "-1.1", "-1.1", "-4.3", "-0.7", "-3.3", "0.0", "-2.8", "-2.8", "-1.4"]),
        ("Q3", ["-3.3", "-0.9", "-1.2", "-3.7", "-0.6", "-3.1", "0.4", "-2.8", "-3.4", "-2.1"]),
        ("Q4", ["-2.2", "-0.8", "-1.2", "-4.9", "-0.4", "-2.6", "1.2", "-2.5", "-4.9", "-2.9"]),
        ("2024 Q1", ["-1.9", "-0.6", "-0.9", "-3.9", "-0.3", "-2.9", "0.9", "-2.2", "-5.0", "-3.4"]),
    ]
}

/// A line of words right-aligned on [`FISCAL_RIGHTS`], led by `stub`.
fn fiscal_line(stub: &str, cells: &[&str], y: f64) -> Vec<Span> {
    let mut line = Vec::new();
    match stub.split_once(' ') {
        Some((year, period)) => {
            line.push(word(year, FISCAL_STUB_X, y));
            line.push(word(period, FISCAL_PERIOD_X, y));
        }
        None if stub.starts_with('Q') => line.push(word(stub, FISCAL_PERIOD_X, y)),
        None if !stub.is_empty() => line.push(word(stub, FISCAL_STUB_X, y)),
        None => {}
    }
    for (c, v) in cells.iter().enumerate() {
        line.push(word(v, FISCAL_RIGHTS[c] - advance(v), y));
    }
    line
}

/// Column labels and column numbers set over the value columns only (no stub
/// cell), a band label, then the body: returns the lines and the number
/// row's index.
fn headed_block() -> (Vec<Vec<Span>>, usize) {
    let mut y = TOP_Y;
    let mut lines = vec![fiscal_line("", &COUNTRIES, y)];
    y -= BAND_PITCH;
    lines.push(fiscal_line("", &COLUMN_NUMBERS, y));
    y -= BAND_PITCH;
    lines.push(FISCAL_BAND_LABEL.iter().map(|&(t, x0, x1)| sz(t, x0, y, x1 - x0, SIZE)).collect());
    y -= BAND_PITCH;
    for (stub, vals) in fiscal_body() {
        lines.push(fiscal_line(stub, &vals, y));
        y -= ROW_PITCH;
    }
    (lines, 1)
}

/// The header above a band label belongs to the body below it: a header-only
/// grid (labels + column numbers, no stub) is not a table whose rows the
/// body may not reach back into, so the number row stays the body table's
/// header rather than heading a separate pseudo-table with fewer columns.
#[test]
fn header_above_band_label_stays_with_the_body_below() {
    let (lines, numbers) = headed_block();
    let hits = find_tables(&lines);
    let last = lines.len() - 1;
    let spans: Vec<(usize, usize)> = hits.iter().map(|h| (h.start, h.end)).collect();
    let body = hits.iter().find(|h| h.end == last).unwrap_or_else(|| panic!("no body table: {spans:?}"));
    assert!(body.start <= numbers, "number row cut off the body table: {spans:?}");
}

/// Rulers of a stub, two tight sparse columns and a total column.
const SPARSE_RULERS: [f64; 4] = [10.0, 100.0, 112.0, 200.0];

/// A row's words `(text, x0, x1)` as the scan sees them.
fn row_info(words: &[(&str, f64, f64)]) -> RowInfo {
    let words: Vec<WordTok> = words.iter().map(|&(t, x0, x1)| wt(t, x0, x1)).collect();
    let mut starts: Vec<f64> = words.iter().map(|w| w.x0).collect();
    starts.sort_by(f64::total_cmp);
    let mut ends: Vec<f64> = words.iter().map(|w| w.x1).collect();
    ends.sort_by(f64::total_cmp);
    RowInfo { words, starts, ends, size: SIZE }
}

/// Two tight columns whose values never share a row are still two columns
/// when each has its own header cell: the tight-pair merge carries no header
/// test of its own (a band label or empty first row says nothing about the
/// pair), `never_cooccur` (the header row fills both) is what keeps them apart.
#[test]
fn tight_sparse_columns_with_their_own_headers_stay_apart() {
    let info = vec![
        row_info(&[("Item", 10.0, 30.0), ("A", 100.0, 106.0), ("B", 112.0, 118.0), ("Total", 200.0, 220.0)]),
        row_info(&[("one", 10.0, 25.0), ("5", 100.0, 105.0), ("5", 200.0, 205.0)]),
        row_info(&[("two", 10.0, 25.0), ("7", 112.0, 117.0), ("7", 200.0, 205.0)]),
    ];
    let cells = |r: [&str; 4]| r.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    let rows = vec![cells(["Item", "A", "B", "Total"]), cells(["one", "5", "", "5"]), cells(["two", "", "7", "7"])];
    let (out, rulers) = merge_complementary_columns(rows, &[0, 1, 2], &info, &SPARSE_RULERS, 1.0);
    assert_eq!(rulers.len(), 4, "headed sparse columns were merged: {out:?}");
    assert_eq!(out[0], cells(["Item", "A", "B", "Total"]));
}
