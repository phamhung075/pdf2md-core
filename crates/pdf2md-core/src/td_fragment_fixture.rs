// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic fixture for pages whose every text fragment is its own clipped
//! text object placed by an absolute `Td`: `q 0 0 W H re W* n BT /F1 10 Tf x y
//! Td (…) Tj ET Q`. No `cm`, `Tm` or `TD` occur. The producer cuts a line
//! wherever a field, a non-breaking space or a kerning run starts, so a
//! fragment can be a lone space (`Figure` + ` ` + `1.1.`) or end in a space
//! (`Note: ` + `In Panel A`). A table-of-contents row places its page number
//! as one more fragment far to the right on the same baseline. All text here
//! is synthetic.

/// Font size of every fragment, in points (no CTM scale).
const FONT_SIZE: f64 = 10.0;
/// Every glyph of the fixture font advances half an em (see
/// `cm_fragment_fixture::cm_fragment_pdf`, whose font this page reuses).
const GLYPH_EM: f64 = 0.5;
/// Left margin and first baseline, in points.
const LEFT: f64 = 72.0;
const TOP: f64 = 700.0;
/// Distance between the fixture's visual lines, in points.
const LINE_PITCH: f64 = 20.0;
/// Left edge of a right-aligned table-of-contents page number.
pub(crate) const TOC_NUMBER_X: f64 = 500.0;
/// Left edges of the two value cells of the table row guard.
const CELL_XS: [f64; 2] = [300.0, 400.0];

fn advance(text: &str) -> f64 {
    text.chars().count() as f64 * GLYPH_EM * FONT_SIZE
}

/// One clipped text object; every third one is written as a `TJ` array the
/// way the producer kerns longer runs.
fn fragment(x: f64, y: f64, text: &str, as_array: bool) -> String {
    let show = if as_array { format!("[({text})] TJ") } else { format!("({text}) Tj") };
    format!("q 0 0 612 792 re W* n BT /F1 {FONT_SIZE} Tf {x:.3} {y:.3} Td {show} ET Q\n")
}

/// Fragments laid end to end from `x` on baseline `y`; returns the content
/// and the pen position after the last fragment.
fn run(x: f64, y: f64, parts: &[&str]) -> (String, f64) {
    let mut out = String::new();
    let mut pen = x;
    for (i, p) in parts.iter().enumerate() {
        out.push_str(&fragment(pen, y, p, i % 3 == 2));
        pen += advance(p);
    }
    (out, pen)
}

fn baseline(line: usize) -> f64 {
    TOP - LINE_PITCH * line as f64
}

/// Caption, prose and note lines cut at lone-space and trailing-space
/// fragments.
pub(crate) fn inline_content() -> String {
    let lines: [&[&str]; 3] = [
        &["consumer demand remains ", "soft", " ", "and the correction continues", ".", " ", "Domestic demand held."],
        &["Note: ", "In Panel A, annual growth is shown."],
        &["Figure", " ", "1", ".", "1", ". Global growth has been stable"],
    ];
    lines.iter().enumerate().map(|(i, parts)| run(LEFT, baseline(i), parts).0).collect()
}

/// Two table-of-contents rows: title fragments, a trailing space fragment,
/// the page number far right, and a trailing space after it.
pub(crate) fn toc_content() -> String {
    let rows: [(&[&str], &str); 3] = [
        (&["Foreword", " "], "3"),
        (&["Figure", " ", "1.13. Still-high shipping costs", " "], "25"),
        (&["Figure", " ", "1.14. Financial conditions remain accommodative", " "], "27"),
    ];
    let mut c = String::new();
    for (i, (title, page)) in rows.iter().enumerate() {
        let y = baseline(i);
        c.push_str(&run(LEFT, y, title).0);
        c.push_str(&run(TOC_NUMBER_X, y, &[page, " "]).0);
    }
    c
}

/// Two-cell rows whose right cell is no page number of an entry.
pub(crate) const VALUE_ROWS: [(&str, &str); 3] =
    [("Region", "North America"), ("Growth in 2024", "15"), ("Employees", "12345")];

/// A table row: a label and two year cells on one baseline, each a wide gap
/// apart, then the [`VALUE_ROWS`], their right cell far right.
pub(crate) fn table_row_content() -> String {
    let mut c = run(LEFT, baseline(0), &["Service"]).0;
    for (x, v) in CELL_XS.iter().zip(["2024", "2023"]) {
        c.push_str(&run(*x, baseline(0), &[v]).0);
    }
    for (i, (label, value)) in VALUE_ROWS.iter().enumerate() {
        c.push_str(&run(LEFT, baseline(i + 1), &[label]).0);
        c.push_str(&run(TOC_NUMBER_X, baseline(i + 1), &[value]).0);
    }
    c
}

/// Left edge of a third cell, right of [`TOC_NUMBER_X`].
const THIRD_CELL_X: f64 = 540.0;

/// One row: label fragments from the left margin, then each further cell
/// (its own fragments) at its left edge.
fn row(line: usize, label: &[&str], cells: &[(f64, &[&str])]) -> String {
    let y = baseline(line);
    let mut c = run(LEFT, y, label).0;
    for (x, parts) in cells {
        c.push_str(&run(*x, y, parts).0);
    }
    c
}

/// A table-of-contents page (rising, once repeated page numbers) with rows
/// that must not join though their numbers fit the sequence: a label ending
/// in a number, a letterless label, a number followed by a narrow space
/// fragment and then a third cell, a three-cell row whose number would break
/// the sequence, and a five-digit value.
pub(crate) fn toc_with_intruders_content() -> String {
    let rows: [(&[&str], &[(f64, &[&str])]); 9] = [
        (&["Foreword", " "], &[(TOC_NUMBER_X, &["3"])]),
        (&["Executive summary", " "], &[(TOC_NUMBER_X, &["5"])]),
        (&["Summary table", " "], &[(TOC_NUMBER_X, &["5"])]),
        (&["Growth in 2024"], &[(TOC_NUMBER_X, &["7"])]),
        (&["%%"], &[(TOC_NUMBER_X, &["9"])]),
        (&["Delta"], &[(TOC_NUMBER_X, &["11", " "]), (THIRD_CELL_X, &["13"])]),
        (&["Service"], &[(TOC_NUMBER_X, &["2024"]), (THIRD_CELL_X, &["2023"])]),
        (&["Annex", " "], &[(TOC_NUMBER_X, &["15"])]),
        (&["Employees"], &[(TOC_NUMBER_X, &["12345"])]),
    ];
    rows.iter().enumerate().map(|(i, (label, cells))| row(i, label, cells)).collect()
}

/// Two-cell rows whose small right-hand values do not rise down the page
/// (a count table), then, apart, two rows whose values rise but are too few
/// to make a table of contents.
pub(crate) const COUNT_ROWS: [(&str, &str); 3] =
    [("Deposit/bank products", "57"), ("Restricted/blocked accounts", "25"), ("Credit cards", "12")];
pub(crate) const SHORT_RISING_ROWS: [(&str, &str); 2] = [("Gross sales", "12"), ("Item", "40")];

/// The rows of `rows` from line 0, each value far right.
pub(crate) fn two_cell_content(rows: &[(&str, &str)]) -> String {
    rows.iter()
        .enumerate()
        .map(|(i, (label, value))| row(i, &[label], &[(TOC_NUMBER_X, &[value])]))
        .collect()
}

/// Zero values down a right-hand column (no page is numbered 0).
pub(crate) const ZERO_ROWS: [(&str, &str); 3] = [("n/a", "0"), ("n/a", "0"), ("n/a", "0")];

/// A list of figures, then a list of tables whose page numbers start over
/// lower; the second list alone is too short to read as a table of contents.
pub(crate) const TWO_LISTS: [(&str, &str); 5] = [
    ("Figure 1.1. Global growth", "15"),
    ("Figure 1.2. Job vacancy rates", "16"),
    ("Figure 1.3. Household income", "20"),
    ("Table 1.1. Global GDP growth", "14"),
    ("Table 2.1. Policy options", "81"),
];

/// Three-cell rows whose first value cells rise, then one two-cell row: the
/// restored rows must not lend the two-cell row a page-number sequence.
pub(crate) fn restored_rows_then_pair_content() -> String {
    let rows: [(&str, &str); 3] = [("Service", "1"), ("Retail", "2"), ("Industry", "3")];
    let mut c: String = rows
        .iter()
        .enumerate()
        .map(|(i, (label, v))| row(i, &[label], &[(TOC_NUMBER_X, &[v]), (THIRD_CELL_X, &["99"])]))
        .collect();
    c.push_str(&row(rows.len(), &["Notes"], &[(TOC_NUMBER_X, &["4"])]));
    c
}

/// Scores down a right-hand column that mostly rise but fall back twice in
/// seven steps: more often than lists restarting on a contents page.
pub(crate) const SCORE_ROWS: [(&str, &str); 8] = [
    ("Score", "40"),
    ("Score", "50"),
    ("Score", "75"),
    ("Score", "60"),
    ("Score", "70"),
    ("Score", "80"),
    ("Score", "50"),
    ("Score", "60"),
];
