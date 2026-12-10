// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Values spaced by a cell-pitch `Tc` must stay separate values.
//!
//! A statistics producer (Bank of Japan Tankan) sets the character spacing of
//! a table row to the column pitch (`4.68 Tc` at a 1-unit font, ~35 pt) and
//! draws a run of single-digit values in adjacent narrow columns as one
//! string: `(7981) Tj` puts `7`, `9`, `8` and `1` each in its own ruled cell.
//! Multi-digit values in the same row take the tracking back with a `TJ` kern
//! (`[(1) 4678.6 (1)]`). The whole run used to be one span whose box (the
//! glyph widths, without the tracking) sat in the first column, so the row
//! read `| 7981 | | | | 11 |`. pdfium reads `7 9 8 1 11`. All content is
//! synthetic.

use super::regression_tests_common::*;
use super::*;

/// Body size of the table and of the page text.
const SIZE: f64 = 7.0;
/// Helvetica digit advance, 1/1000 em.
const DIGIT_W: f64 = 556.0;
/// Column pitch of the narrow value columns.
const PITCH: f64 = 35.0;
/// Number of value columns.
const COLS: usize = 8;
/// Left frame edge, label column right edge, and value inset from a column's
/// right rule.
const LEFT: f64 = 60.0;
const LABEL_RIGHT: f64 = 200.0;
const INSET: f64 = 3.0;
/// Baseline of the first row, row pitch, and the rule below a baseline.
const TOP_BASELINE: f64 = 640.0;
const ROW_PITCH: f64 = 12.0;
const RULE_BELOW: f64 = 3.0;

/// Tracking that moves one digit to the same place in the next column, in
/// text space units (the font is drawn at `SIZE` with an identity `Tm`).
fn pitch_tc() -> f64 {
    PITCH - DIGIT_W / 1000.0 * SIZE
}

/// Right edge of value column `c` (where its right-aligned value ends).
fn col_right(c: usize) -> f64 {
    LABEL_RIGHT + PITCH * (c + 1) as f64 - INSET
}

/// One row: its label and its values, column by column.
struct Row {
    label: &'static str,
    values: [&'static str; COLS],
}

const ROWS: [Row; 4] = [
    Row { label: "Textiles", values: ["23", "15", "23", "10", "23", "40", "19", "12"] },
    Row { label: "Motor vehicles", values: ["7", "9", "8", "1", "11", "3", "11", "17"] },
    Row { label: "Basic materials", values: ["13", "13", "16", "3", "2", "5", "7", "5"] },
    Row { label: "Retailing", values: ["28", "21", "13", "15", "18", "26", "22", "21"] },
];

/// The row's values as the producer draws them under the cell-pitch `Tc`:
/// each run of single-digit values in adjacent columns is one string; a
/// multi-digit value is a `TJ` whose kerns take the tracking back.
fn row_values_ops(values: &[&str; COLS], baseline: f64) -> String {
    let tc = pitch_tc();
    let take_back = tc / SIZE * 1000.0;
    let mut ops = format!("BT /F1 {SIZE} Tf {tc:.4} Tc ");
    let mut c = 0;
    while c < COLS {
        let v = values[c];
        let digits = v.chars().count() as f64;
        let x = col_right(c) - digits * DIGIT_W / 1000.0 * SIZE;
        if digits == 1.0 {
            let mut run = String::from(v);
            while c + 1 < COLS && values[c + 1].chars().count() == 1 {
                c += 1;
                run.push_str(values[c]);
            }
            ops += &format!("1 0 0 1 {x:.3} {baseline:.2} Tm ({run}) Tj ");
        } else {
            let parts: Vec<String> = v.chars().map(|d| format!("({d})")).collect();
            ops += &format!("1 0 0 1 {x:.3} {baseline:.2} Tm [{}] TJ ", parts.join(&format!(" {take_back:.1} ")));
        }
        c += 1;
    }
    ops + "0 Tc ET"
}

/// The ruled table page: a heading, a header row, the rows above, and every
/// column and row rule drawn.
fn table_page() -> String {
    let mut ops = vec![tm_text(LEFT, 720.0, "Synthetic business conditions by industry, percentage points.")];
    let header_baseline = TOP_BASELINE + ROW_PITCH;
    ops.push(format!("BT /F1 {SIZE} Tf 1 0 0 1 {:.2} {header_baseline:.2} Tm (Industry) Tj ET", LEFT + 4.0));
    for c in 0..COLS {
        let label = format!("Q{}", c + 1);
        let x = col_right(c) - 2.0 * DIGIT_W / 1000.0 * SIZE;
        ops.push(format!("BT /F1 {SIZE} Tf 1 0 0 1 {x:.3} {header_baseline:.2} Tm ({label}) Tj ET"));
    }
    for (r, row) in ROWS.iter().enumerate() {
        let baseline = TOP_BASELINE - ROW_PITCH * r as f64;
        ops.push(format!("BT /F1 {SIZE} Tf 1 0 0 1 {:.2} {baseline:.2} Tm ({}) Tj ET", LEFT + 4.0, row.label));
        ops.push(row_values_ops(&row.values, baseline));
    }
    let right = LABEL_RIGHT + PITCH * COLS as f64;
    let top = header_baseline + ROW_PITCH - RULE_BELOW;
    let bottom = TOP_BASELINE - ROW_PITCH * (ROWS.len() - 1) as f64 - RULE_BELOW;
    for r in 0..=ROWS.len() + 1 {
        let y = top - ROW_PITCH * r as f64;
        ops.push(format!("0.5 w {LEFT:.2} {y:.2} m {right:.2} {y:.2} l S"));
    }
    for x in std::iter::once(LEFT).chain((0..=COLS).map(|c| LABEL_RIGHT + PITCH * c as f64)) {
        ops.push(format!("0.5 w {x:.2} {bottom:.2} m {x:.2} {top:.2} l S"));
    }
    ops.push(tm_text(LEFT, 560.0, "Values are the share of favorable answers less unfavorable answers."));
    ops.join("\n")
}

fn convert_page(content: &str) -> String {
    convert_pdf_bytes_to_markdown(&synth_pages_pdf(&[content.to_string()]), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// The table row of `label`, as its cells.
fn row_cells(md: &str, label: &str) -> Vec<String> {
    let line = md
        .lines()
        .find(|l| l.starts_with('|') && l.contains(label))
        .unwrap_or_else(|| panic!("no table row for {label}:\n{md}"));
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}

#[test]
fn cell_pitch_tracked_digit_runs_fill_their_own_columns() {
    let md = convert_page(&table_page());
    for row in &ROWS {
        let mut want = vec![row.label.to_string()];
        want.extend(row.values.iter().map(|v| v.to_string()));
        assert_eq!(row_cells(&md, row.label), want, "row {}:\n{md}", row.label);
    }
}

/// Outside a table the same run is still four values, as pdfium reads it:
/// glyphs a column pitch apart are not one word.
#[test]
fn cell_pitch_tracked_digit_run_outside_a_table_reads_as_separate_values() {
    let tc = pitch_tc();
    let content = format!(
        "{}\nBT /F1 {SIZE} Tf {tc:.4} Tc 1 0 0 1 200 700 Tm (7981) Tj 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic prose line above the tracked figures."),
        tm_text(72.0, 660.0, "Synthetic prose line below the tracked figures."),
    );
    let md = convert_page(&content);
    assert!(!md.contains("7981"), "cell-pitch run fused into one value:\n{md}");
    let flat = md.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("7 9 8 1"), "cell-pitch run lost its order:\n{md}");
}

/// Guard: letter spacing of half an em (a tracked display heading) is far
/// below a cell pitch and keeps the word whole.
#[test]
fn half_em_letter_spacing_keeps_a_digit_run_whole() {
    let tc = 0.5 * SIZE;
    let content = format!(
        "{}\nBT /F1 {SIZE} Tf {tc:.4} Tc 1 0 0 1 200 700 Tm (2024) Tj 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic prose line above the tracked year."),
        tm_text(72.0, 660.0, "Synthetic prose line below the tracked year."),
    );
    let md = convert_page(&content);
    assert!(md.contains("2024"), "letter-spaced year split:\n{md}");
}


/// A single digit tracked to the column pitch, then a two-digit value of the
/// next cell drawn with the same digit and its tracking kerned back: the
/// tracked digit's pitch is blank, not ink, so the value is not an offset
/// copy of it and keeps both digits.
#[test]
fn kerned_back_value_after_a_pitch_tracked_digit_keeps_both_digits() {
    let tc = pitch_tc();
    let take_back = tc / SIZE * 1000.0;
    let w = DIGIT_W / 1000.0 * SIZE;
    let (one_x, eleven_x) = (col_right(0) - w, col_right(1) - 2.0 * w);
    let content = format!(
        "{}\nBT /F1 {SIZE} Tf {tc:.4} Tc 1 0 0 1 {one_x:.3} 700 Tm (1) Tj \
         1 0 0 1 {eleven_x:.3} 700 Tm [(1) {take_back:.1} (1)] TJ 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic prose line above the tracked figures."),
        tm_text(72.0, 660.0, "Synthetic prose line below the tracked figures."),
    );
    let md = convert_page(&content);
    let flat = md.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("1 11"), "kerned-back value lost a digit:\n{md}");
}

/// Letter spacing, in ems of the glyph, that a producer may still give one
/// value or word in a table cell: up to two and a half ems of blank beside
/// every glyph is wide tracking, not a column pitch (the Tankan pitch is
/// 4.4-4.7 em). Each row of the guard tables below uses one of these.
const WIDE_TRACKING_EMS: [f64; 4] = [1.0, 1.5, 2.0, 2.5];
/// Font size of the guard tables.
const GUARD_SIZE: f64 = 8.0;
/// Guard table: left frame edge, label column right edge, value column width
/// (wide enough for a five-glyph value at the widest tracking), row pitch.
const GUARD_LEFT: f64 = 60.0;
const GUARD_LABEL_RIGHT: f64 = 200.0;
const GUARD_COL_W: f64 = 160.0;
const GUARD_ROW_PITCH: f64 = 14.0;
const GUARD_TOP_BASELINE: f64 = 690.0;
/// Inset of a value from its column's left rule.
const GUARD_INSET: f64 = 6.0;

/// Guard rows: a label and two values or words, each drawn as one string at
/// the row's tracking.
const GUARD_ROWS: [(&str, [&str; 2]); 4] = [
    ("Alpha", ["1,234", "Total"]),
    ("Beta", ["-5.6", "(3)"]),
    ("Gamma", ["12*", "N/A"]),
    ("Delta", ["2024", "Net"]),
];

/// The guard rows, each value tracked at its row's `WIDE_TRACKING_EMS`;
/// `ruled` adds every row and column rule.
fn wide_tracking_page(ruled: bool) -> String {
    let mut ops = vec![tm_text(72.0, 760.0, "Synthetic prose line above the tracked values.")];
    for (r, ((label, values), em)) in GUARD_ROWS.iter().zip(WIDE_TRACKING_EMS).enumerate() {
        let baseline = GUARD_TOP_BASELINE - GUARD_ROW_PITCH * r as f64;
        let tc = em * GUARD_SIZE;
        ops.push(format!("BT /F1 {GUARD_SIZE} Tf 1 0 0 1 {:.2} {baseline:.2} Tm ({label}) Tj ET", GUARD_LEFT + 4.0));
        for (c, v) in values.iter().enumerate() {
            let x = GUARD_LABEL_RIGHT + GUARD_COL_W * c as f64 + GUARD_INSET;
            ops.push(format!("BT /F1 {GUARD_SIZE} Tf {tc:.3} Tc 1 0 0 1 {x:.2} {baseline:.2} Tm ({v}) Tj 0 Tc ET"));
        }
    }
    if ruled {
        let right = GUARD_LABEL_RIGHT + GUARD_COL_W * 2.0;
        let top = GUARD_TOP_BASELINE + GUARD_ROW_PITCH - RULE_BELOW;
        let bottom = top - GUARD_ROW_PITCH * GUARD_ROWS.len() as f64;
        for r in 0..=GUARD_ROWS.len() {
            let y = top - GUARD_ROW_PITCH * r as f64;
            ops.push(format!("0.5 w {GUARD_LEFT:.2} {y:.2} m {right:.2} {y:.2} l S"));
        }
        for x in [GUARD_LEFT, GUARD_LABEL_RIGHT, GUARD_LABEL_RIGHT + GUARD_COL_W, right] {
            ops.push(format!("0.5 w {x:.2} {bottom:.2} m {x:.2} {top:.2} l S"));
        }
    }
    ops.push(tm_text(72.0, 560.0, "Synthetic prose line below the tracked values."));
    ops.join("\n")
}

/// Guard: in a ruled table, a value or word tracked up to two and a half ems
/// per glyph is one cell's content and stays whole.
#[test]
fn wide_tracked_values_in_a_ruled_table_stay_whole() {
    let md = convert_page(&wide_tracking_page(true));
    for (label, values) in GUARD_ROWS {
        let want: Vec<String> = std::iter::once(label).chain(values).map(String::from).collect();
        assert_eq!(row_cells(&md, label), want, "row {label}:\n{md}");
    }
}

/// Guard: label/value lines without rules keep each tracked value whole.
#[test]
fn wide_tracked_values_beside_labels_stay_whole() {
    let md = convert_page(&wide_tracking_page(false));
    for (label, values) in GUARD_ROWS {
        for v in values {
            let whole = md.split(|c: char| c.is_whitespace() || c == '|').any(|w| w == v);
            assert!(whole, "{label}: tracked value {v} split:\n{md}");
        }
    }
}

/// Chart axis size and the axis pitch's `Tc` in ems: a producer (BoJ Financial
/// System Report) sets `Tc` to the tick pitch, draws the single-digit labels
/// as one string and kerns the tracking out of the two-digit ones.
const AXIS_SIZE: f64 = 8.0;
const AXIS_TC_EM: f64 = 1.6;

/// Axis labels `0`..`11` drawn that way, with the kern that cancels `Tc`
/// inside `10` and `11`.
fn kerned_axis_page() -> String {
    let tc = AXIS_TC_EM * AXIS_SIZE;
    let back = tc / AXIS_SIZE * 1000.0;
    // Like the producer, step back one digit after `10`: the two-digit labels
    // sit a digit nearer than the pitch.
    let next = DIGIT_W;
    format!(
        "{}\nBT /F1 {AXIS_SIZE} Tf {tc:.3} Tc 1 0 0 1 150 700 Tm \
         [(0123456789) 0 (1) {back:.1} (0) {next:.1} (1) {back:.1} (1)] TJ 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic chart title above the tracked axis labels."),
        tm_text(72.0, 660.0, "Synthetic note below the tracked axis labels."),
    )
}

/// An axis tracked a pitch of 1.6 em, whose `TJ` kerns the tracking back
/// inside its two-digit labels, reads as its labels: the kern shows the
/// tracking is the spacing between values, not letter spacing.
#[test]
fn kerned_back_axis_labels_at_a_narrow_pitch_read_as_separate_labels() {
    let md = convert_page(&kerned_axis_page());
    let flat = md.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("0 1 2 3 4 5 6 7 8 9 10 11"), "axis labels fused:\n{md}");
}

/// Letter spacing of a tracked heading, in ems, and the pair kern (1/1000 em)
/// that tightens one pair of it by most of that spacing.
const HEADING_SIZE: f64 = 16.0;
const HEADING_TC_EM: f64 = 0.6;
const PAIR_KERN: f64 = 520.0;

/// Guard: a heading letter-spaced under an em keeps its word whole even when
/// a pair kern takes most of the spacing back: below an em the kern is
/// kerning, not a cancelled column pitch.
#[test]
fn letter_spaced_heading_with_a_tight_pair_kern_stays_whole() {
    let tc = HEADING_TC_EM * HEADING_SIZE;
    let content = format!(
        "{}\nBT /F1 {HEADING_SIZE} Tf {tc:.3} Tc 1 0 0 1 72 700 Tm [(W) {PAIR_KERN} (AVES)] TJ 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic prose line above the tracked heading."),
        tm_text(72.0, 660.0, "Synthetic prose line below the tracked heading."),
    );
    let md = convert_page(&content);
    assert!(md.contains("WAVES"), "letter-spaced heading split:\n{md}");
}

/// An ordinary pair kern (1/1000 em): a tenth of an em, far short of an em's
/// tracking.
const ORDINARY_KERN: f64 = 120.0;

/// Guard: a word tracked an em and a half whose `TJ` carries only an ordinary
/// pair kern stays whole: the kern does not take the tracking back.
#[test]
fn wide_tracked_word_with_an_ordinary_pair_kern_stays_whole() {
    let tc = WIDE_TRACKING_EMS[1] * GUARD_SIZE;
    let content = format!(
        "{}\nBT /F1 {GUARD_SIZE} Tf {tc:.3} Tc 1 0 0 1 72 700 Tm [(T) {ORDINARY_KERN} (otal)] TJ 0 Tc ET\n{}",
        tm_text(72.0, 740.0, "Synthetic prose line above the tracked word."),
        tm_text(72.0, 660.0, "Synthetic prose line below the tracked word."),
    );
    let md = convert_page(&content);
    assert!(md.contains("Total"), "tracked word with a pair kern split:\n{md}");
}
