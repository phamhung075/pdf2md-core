// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header-row separation: one rule, shared by the ruler-grid consolidation and
//! the drawn-rule frame model, for whether the visual line under a header line
//! is that header's wrapped second line or a table row of its own.
//!
//! Both passes used to treat any label-like line within a row step of the
//! header as a header continuation, so a bold header row was fused with the
//! first body row (`Fabric Cotton<br>Garden`) and a colspan group header with
//! its sub-labels (`Relay 2024<br>Palace`).

use super::rulers::{line_words, min_gutter_for, row_cells};
use crate::layout::glyph_stream::Span;
use crate::models::CELL_LINE_BREAK_PENDING;

/// A wrapped line inside one cell is set at the font's own leading, which
/// stays below this many em; a baseline gap wider than that is row spacing.
const WRAPPED_LINE_MAX_LEADING_EM: f64 = 1.45;
/// A gap at least this fraction of the table's natural row pitch is a full
/// row step, not an in-cell wrap.
const ROW_PITCH_FRACTION: f64 = 0.9;
/// Baseline gaps counted towards the natural pitch lie strictly between these
/// multiples of the pair's font size (smaller is overprint, larger is a block
/// break).
const PITCH_MIN_EM: f64 = 0.4;
const PITCH_MAX_EM: f64 = 2.2;
/// A regular-weight line under a bold header reads as the first body row only
/// when it fills at least this many gutter-separated cells; a single cell is a
/// header label's qualifier ("Item subtotal" over "(excl. VAT)").
const MIN_WEIGHT_SPLIT_CELLS: usize = 2;
/// Bracket pairs that enclose a header qualifier ("(EUR)", "[kg]").
const QUALIFIER_BRACKETS: [(char, char); 2] = [('(', ')'), ('[', ']')];

/// Largest span font size on a line (at least 1pt).
pub(crate) fn line_font_size(line: &[Span]) -> f64 {
    line.iter().map(|s| s.size).fold(0.0, f64::max).max(1.0)
}

/// Font weight of a visual line: `Some(true)` when every non-blank span is
/// bold, `Some(false)` when none is, `None` for a mixed or empty line.
pub(crate) fn line_weight(line: &[Span]) -> Option<bool> {
    let mut spans = line.iter().filter(|s| !s.text.trim().is_empty());
    let first = spans.next()?.is_bold;
    spans.all(|s| s.is_bold == first).then_some(first)
}

/// Median baseline gap between consecutive `(baseline_y, font_size)` lines
/// (top to bottom), counting only gaps that read as a line or row step.
/// `None` when no pair qualifies.
pub(crate) fn natural_line_pitch(lines: &[(f64, f64)]) -> Option<f64> {
    let mut gaps: Vec<f64> = lines
        .windows(2)
        .filter_map(|w| {
            let gap = w[0].0 - w[1].0;
            let scale = w[0].1.max(w[1].1);
            (gap > PITCH_MIN_EM * scale && gap < PITCH_MAX_EM * scale).then_some(gap)
        })
        .collect();
    if gaps.is_empty() {
        return None;
    }
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(gaps[gaps.len() / 2])
}

/// A header qualifier cell: text wholly enclosed in brackets ("(EUR)").
fn is_qualifier(text: &str) -> bool {
    let t = text.trim();
    QUALIFIER_BRACKETS.iter().any(|&(open, close)| t.starts_with(open) && t.ends_with(close))
}

/// Does `line` read as a data row rather than a header's qualifier line: at
/// least [`MIN_WEIGHT_SPLIT_CELLS`] cells, not all of them bracketed
/// qualifiers?
fn reads_as_data_row(line: &[Span]) -> bool {
    let cells = row_cells(&line_words(line), min_gutter_for(line_font_size(line)));
    cells.len() >= MIN_WEIGHT_SPLIT_CELLS && !cells.iter().all(|(_, _, text)| is_qualifier(text))
}

/// Whether `next`, the visual line right under the header line `header`, is a
/// row of its own rather than the header's wrapped second line. Either signal
/// suffices:
/// - weight: a bold header over a regular line that reads as a data row (see
///   [`reads_as_data_row`]) — a wrapped label keeps its label's weight, so the
///   regular row is the first body row; a regular single cell or a line of
///   bracketed qualifiers is the label's own second line and gives no signal;
/// - pitch: `next` sits a full row step below (at least
///   [`ROW_PITCH_FRACTION`] of the table's `natural_pitch` *and* wider than an
///   in-cell leading of [`WRAPPED_LINE_MAX_LEADING_EM`]) — a second header
///   row such as a colspan group's sub-labels, or the first body row.
pub(crate) fn is_own_header_row(header: &[Span], next: &[Span], natural_pitch: f64) -> bool {
    let (Some(h), Some(n)) = (header.first(), next.first()) else {
        return false;
    };
    let gap = h.y - n.y;
    let scale = line_font_size(header).max(line_font_size(next));
    let full_row_step = gap >= ROW_PITCH_FRACTION * natural_pitch && gap > WRAPPED_LINE_MAX_LEADING_EM * scale;
    let weight_drop = line_weight(header) == Some(true) && line_weight(next) == Some(false) && reads_as_data_row(next);
    weight_drop || full_row_step
}

/// Fold a table's header lines (`(line index, cells)`, top to bottom) into
/// logical rows. A line continues the row above (joined with an in-cell break)
/// when it is that row's wrapped line; a line a full row step below, or a
/// regular-weight data row under a bold one, opens a row of its own
/// ([`is_own_header_row`]) — so a colspan group header keeps its sub-labels as
/// the next row instead of fusing `Group<br>Label`.
pub(crate) fn fold_header_lines(lines: &[Vec<Span>], header: &[(usize, Vec<String>)], natural_pitch: f64) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut prev_line: Option<usize> = None;
    for (li, row) in header {
        let own_row = prev_line.is_none_or(|p| is_own_header_row(&lines[p], &lines[*li], natural_pitch));
        if own_row {
            rows.push(vec![String::new(); row.len()]);
        }
        let joined = rows.last_mut().expect("a header row was opened");
        for (c, cell) in row.iter().enumerate() {
            if cell.trim().is_empty() {
                continue;
            }
            if !joined[c].is_empty() {
                joined[c].push(CELL_LINE_BREAK_PENDING);
            }
            joined[c].push_str(cell);
        }
        prev_line = Some(*li);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str, y: f64, size: f64, bold: bool) -> Span {
        Span {
            text: text.to_string(),
            x: 10.0,
            y,
            size,
            advance: 20.0,
            word_advance: 20.0,
            is_bold: bold,
            is_italic: false,
            is_underline: false,
            is_vertical: false,
        }
    }

    #[test]
    fn wrapped_header_line_at_font_leading_is_a_continuation() {
        for (size, pitch) in [(10.0, 17.0), (12.0, 21.0), (8.0, 13.0)] {
            let header = vec![span("Item", 100.0, size, true)];
            let wrapped = vec![span("subtotal", 100.0 - 1.2 * size, size, true)];
            assert!(!is_own_header_row(&header, &wrapped, pitch));
        }
    }

    #[test]
    fn line_a_full_row_step_below_is_its_own_row() {
        for (size, pitch) in [(10.0, 17.0), (12.0, 21.0), (9.0, 15.0)] {
            let header = vec![span("Group", 100.0, size, true)];
            let sub = vec![span("Label", 100.0 - pitch, size, true)];
            assert!(is_own_header_row(&header, &sub, pitch));
        }
    }

    #[test]
    fn bold_header_over_regular_line_is_its_own_row_even_when_tight() {
        let header = vec![at("Name", 10.0, 100.0, 10.0, true), at("Team", 120.0, 100.0, 10.0, true)];
        let body = vec![at("Garden", 10.0, 88.0, 10.0, false), at("Ada", 120.0, 88.0, 10.0, false)];
        assert!(is_own_header_row(&header, &body, 12.0));
    }

    fn at(text: &str, x: f64, y: f64, size: f64, bold: bool) -> Span {
        let advance = 0.5 * size * text.chars().count() as f64;
        Span { x, advance, word_advance: advance, ..span(text, y, size, bold) }
    }

    /// A bold label whose qualifier line ("(excl. VAT)", "(EUR)") is set in
    /// regular weight right under it is one two-line header cell: the weight
    /// change alone must not open a row, at any font size or column count.
    #[test]
    fn bold_label_over_regular_qualifier_line_is_a_continuation() {
        for (size, quals) in [(10.0, vec!["(excl. VAT)"]), (9.0, vec!["(EUR)", "(USD)"]), (12.0, vec!["[kg]"])] {
            let header: Vec<Span> = (0..3).map(|c| at("Amount", 100.0 + 90.0 * c as f64, 100.0, size, true)).collect();
            let qualifier: Vec<Span> = quals
                .iter()
                .enumerate()
                .map(|(c, q)| at(q, 190.0 + 90.0 * c as f64, 100.0 - 1.4 * size, size, false))
                .collect();
            assert!(!is_own_header_row(&header, &qualifier, 1.7 * size), "{quals:?} split from its label");
            let folded = fold_header_lines(&[header.clone(), qualifier], &[(0, vec!["Amount".into(); 3]), (1, vec!["x".into(); 3])], 1.7 * size);
            assert_eq!(folded.len(), 1, "qualifier line opened a header row of its own");
        }
    }

    #[test]
    fn natural_pitch_is_the_median_row_step() {
        let lines = [(100.0, 10.0), (83.0, 10.0), (66.0, 10.0), (54.0, 10.0), (37.0, 10.0)];
        assert_eq!(natural_line_pitch(&lines), Some(17.0));
        assert_eq!(natural_line_pitch(&[(100.0, 10.0), (20.0, 10.0)]), None);
    }
}
