// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic fixture for pages whose text is placed by the CTM, not the text
//! matrix: the whole page runs under a `0.1 0 0 0.1 0 0 cm` unit scale and
//! every text fragment is its own `q 1 0 0 1 x y cm BT /F 100 Tf 0 0 Td (…) Tj
//! ET Q`. The producer splits a line into fragments wherever it applied a
//! kerning pair, so a fragment boundary can fall inside a word ("Reser" +
//! "ve") with the next fragment placed a fraction of a point after the
//! previous one's advance. No `Tm`/`TD` and only `0 0 Td` occur. All text and
//! numbers here are synthetic.

use lopdf::{dictionary, Dictionary, Document, Object, Stream};

/// Font size in text space; under the page's `0.1` CTM scale it renders at
/// 10 pt.
const FONT_SIZE: f64 = 100.0;
/// The page-wide user-space unit scale (`0.1 0 0 0.1 0 0 cm`).
const PAGE_UNIT_SCALE: f64 = 0.1;
/// Every glyph in the fixture font advances half an em.
const GLYPH_WIDTH: i64 = 500;
/// Glyph-space units per em.
const GLYPH_UNITS_PER_EM: f64 = 1000.0;
/// First and last WinAnsi codes covered by the fixture font's `/Widths`.
const FIRST_CHAR: i64 = 32;
const LAST_CHAR: i64 = 126;
/// Line pitch in scaled units (14 pt).
const LINE_PITCH: f64 = 140.0;
/// Left margin and top baseline in scaled units (72 pt, 760 pt).
const LEFT: f64 = 720.0;
const TOP: f64 = 7600.0;

/// Advance of `text` in scaled (pre-CTM) units.
fn advance(text: &str) -> f64 {
    text.chars().count() as f64 * GLYPH_WIDTH as f64 * FONT_SIZE / GLYPH_UNITS_PER_EM
}

/// One fragment as the producer writes it.
fn fragment(x: f64, y: f64, text: &str) -> String {
    format!("q 1 0 0 1 {x:.2} {y:.2} cm BT /F1 {FONT_SIZE} Tf 0 0 Td ({text}) Tj ET Q\n")
}

/// A line of fragments starting at `x`: each fragment is placed at the end of
/// the previous one's advance plus its `kern` (scaled units; a few tenths of a
/// point either way, as a kerning pair would leave).
pub(crate) fn fragmented_line(x: f64, y: f64, parts: &[(&str, f64)]) -> String {
    let mut out = String::new();
    let mut pen = x;
    for (text, kern) in parts {
        pen += kern;
        out.push_str(&fragment(pen, y, text));
        pen += advance(text);
    }
    out
}

/// Two prose lines split mid-word at kerning pairs, mirroring the defect
/// shape: "Reser|ve", "reco|vered", "111.|7" (an overlapping kern) and
/// "commercial A|CH".
pub(crate) fn prose_content() -> String {
    let mut c = String::new();
    c.push_str(&fragmented_line(
        LEFT,
        TOP,
        &[
            ("In 2024, the Reser", 0.0),
            ("ve Banks reco", 5.0),
            ("vered 111.", -1.5),
            ("7 percent of the costs of their commercial A", -10.0),
            ("CH", -1.5),
        ],
    ));
    c.push_str(&fragmented_line(
        LEFT,
        TOP - LINE_PITCH,
        &[("ser", 0.0), ("vices, including the related fees.", 5.0)],
    ));
    c
}

/// Column left edges (scaled units) of the boxed table.
const COLS: [f64; 4] = [720.0, 2320.0, 3320.0, 4320.0];
/// Right edge of the table box.
const TABLE_RIGHT: f64 = 5320.0;
/// Inset of a cell's text from its left rule.
const CELL_INSET: f64 = 40.0;
/// Baseline offset of a cell's text above its bottom rule.
const CELL_BASELINE: f64 = 50.0;

/// A boxed 4-column table; every cell is a separate fragment and the label
/// cells are themselves split at kerning pairs ("Commer|cial check").
pub(crate) fn table_content(top: f64) -> String {
    let rows: [[&[(&str, f64)]; 4]; 4] = [
        [&[("Ser", 0.0), ("vice", 5.0)], &[("2024", 0.0)], &[("2023", 0.0)], &[("Change", 0.0)]],
        [
            &[("Commer", 0.0), ("cial check", 5.0)],
            &[("2,977,825", 0.0)],
            &[("3,146,474", 0.0)],
            &[("-5.4", 0.0)],
        ],
        [
            &[("Commercial A", 0.0), ("CH", -1.5)],
            &[("20,109,461", 0.0)],
            &[("18,858,315", 0.0)],
            &[("6.6", 0.0)],
        ],
        [
            &[("Fed", 0.0), ("wir", 5.0), ("e funds", 5.0)],
            &[("209,917", 0.0)],
            &[("193,317", 0.0)],
            &[("8.6", 0.0)],
        ],
    ];
    let mut c = String::from("q 10 w\n");
    let bottom = top - LINE_PITCH * rows.len() as f64;
    for r in 0..=rows.len() {
        let y = top - LINE_PITCH * r as f64;
        c.push_str(&format!("{} {y} m {TABLE_RIGHT} {y} l S\n", COLS[0]));
    }
    for x in COLS.iter().copied().chain(std::iter::once(TABLE_RIGHT)) {
        c.push_str(&format!("{x} {top} m {x} {bottom} l S\n"));
    }
    c.push_str("Q\n");
    for (r, row) in rows.iter().enumerate() {
        let y = top - LINE_PITCH * (r as f64 + 1.0) + CELL_BASELINE;
        for (col, parts) in row.iter().enumerate() {
            c.push_str(&fragmented_line(COLS[col] + CELL_INSET, y, parts));
        }
    }
    c
}

/// The whole page: prose above a boxed table.
pub(crate) fn page_content() -> String {
    format!(
        "{PAGE_UNIT_SCALE} 0 0 {PAGE_UNIT_SCALE} 0 0 cm\n{}{}",
        prose_content(),
        table_content(TOP - 4.0 * LINE_PITCH)
    )
}

/// The same prose, one text object per line placed by `cm` at the left margin
/// (an ordinary per-line producer): no line is fragmented.
pub(crate) fn per_line_content() -> String {
    let lines = ["In 2024, the Reserve Banks recovered", "services, including the related fees."];
    let mut c = format!("{PAGE_UNIT_SCALE} 0 0 {PAGE_UNIT_SCALE} 0 0 cm\n");
    for (i, line) in lines.iter().enumerate() {
        c.push_str(&fragment(LEFT, TOP - LINE_PITCH * i as f64, line));
    }
    c
}

/// Chart value-axis ticks drawn bottom-up in one text object inside a Form
/// XObject, each a vertical `Td` above the last (form units are points).
pub(crate) const AXIS_TICKS: [&str; 5] = ["0", "50", "100", "150", "200"];
/// `TJ` kerning after each tick label, in thousandths of an em.
const TICK_KERN: i64 = 511;
/// Vertical pitch of the axis ticks, in points.
const AXIS_PITCH: f64 = 30.0;

/// Content of the chart Form XObject: an axis line and its tick labels.
fn chart_form_content() -> String {
    let mut c = String::from("1 w 40 10 m 40 140 l S\nBT /F1 8 Tf 1 0 0 1 10 10 Tm\n");
    for (i, tick) in AXIS_TICKS.iter().enumerate() {
        if i > 0 {
            c.push_str(&format!("0 {AXIS_PITCH} Td\n"));
        }
        // The producer kerns some labels with a `TJ` array; together with the
        // `Tm` that puts the walker in coordinate mode, where a `Td` move
        // starts no new line, so the ticks fuse into one digit run.
        c.push_str(&format!("[({tick}) {TICK_KERN}] TJ\n"));
    }
    c.push_str("ET\n");
    c
}

/// The defect page plus a chart drawn by a Form XObject below the table.
pub(crate) fn page_with_chart_content() -> String {
    format!("{}q 1 0 0 1 72 200 cm /Ch1 Do Q\n", page_content())
}

/// One-page PDF over `content` with `F1` = a WinAnsi Type1 font carrying an
/// explicit uniform `/Widths` table, and `/Ch1` = a chart Form XObject.
pub(crate) fn cm_fragment_pdf(content: &str) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let widths: Vec<Object> = (FIRST_CHAR..=LAST_CHAR).map(|_| GLYPH_WIDTH.into()).collect();
    let desc = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "SyntheticGothic", "Flags" => 32,
        "Ascent" => 700, "Descent" => -200, "CapHeight" => 700, "ItalicAngle" => 0,
        "StemV" => 80, "MissingWidth" => GLYPH_WIDTH,
        "FontBBox" => vec![0.into(), (-200).into(), 1000.into(), 900.into()],
    });
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "SyntheticGothic",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => FIRST_CHAR, "LastChar" => LAST_CHAR,
        "Widths" => widths, "FontDescriptor" => desc,
    });
    let form = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 300.into(), 150.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        },
        chart_form_content().into_bytes(),
    ));
    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
    let pages_id = doc.new_object_id();
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font },
            "XObject" => dictionary! { "Ch1" => form },
        },
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).expect("save synthetic pdf");
    bytes
}
