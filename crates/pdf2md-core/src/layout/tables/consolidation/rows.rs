// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Multi-line row consolidation: folds a table window's visual lines into
//! logical rows (header continuation lines, wrapped cells, parenthetical and
//! anchor lines).

use crate::layout::glyph_stream::Span;
use super::assign_columns;
use crate::layout::tables::header_rows::{is_own_header_row, natural_line_pitch};
use crate::layout::tables::rulers::RowInfo;
use crate::layout::tables::validation::has_data_tokens;
use crate::layout::tables::value_marks::VALUE_MARK_JOIN;
use crate::models::{CanvasTable, CELL_LINE_BREAK, NO_DATA_MARKS};

/// Whether a first-column cell is a compact row anchor — a single date/code
/// token such as "28MAR" or "08DEC" — rather than a descriptive label
/// ("Nombre de tests réalisés"). A multi-line record whose first-column anchor
/// sits on its second visual line is joined on this signal; a new logical data
/// row, which carries a fresh and typically multi-word first-column label, is
/// not.
fn is_compact_row_anchor(cell: &str) -> bool {
    let t = cell.trim();
    !t.is_empty()
        && t.split_whitespace().count() == 1
        && t.chars().any(|ch| ch.is_ascii_digit())
}

/// Most letters a value's status flag holds ("(p)" provisional, "(r)"
/// revised, "(e)" estimated).
const MAX_FLAG_LETTERS: usize = 2;

/// Is `cell` a value carrying a status flag ("(p) 18,1", "(r) 72,0")? It
/// opens with a parenthesis but is a row's own value, not a parenthetical
/// line continuing the row above.
fn is_flagged_value(cell: &str) -> bool {
    let Some(rest) = cell.trim().strip_prefix('(') else { return false };
    let Some((flag, value)) = rest.split_once(')') else { return false };
    let flag_ok = (1..=MAX_FLAG_LETTERS).contains(&flag.chars().count()) && flag.chars().all(|c| c.is_ascii_lowercase());
    let value = value.trim();
    flag_ok
        && value.chars().any(|c| c.is_ascii_digit())
        && value.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' ' | '\u{a0}' | '-' | '\u{2212}' | '\u{2013}'))
}

/// A label wrapped over two lines sets them closer than this fraction of the
/// table's row pitch.
const WRAPPED_LABEL_PITCH_FRAC: f64 = 0.75;

/// Is `cell` one footnote letter left on its own, apart from its value?
fn is_lone_mark(cell: &str) -> bool {
    let mut chars = cell.trim().chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_lowercase())
}

/// Do the lines `curr` and `row` split one record's values between them (a
/// wrapped label whose values sit between its two lines): both hold values
/// (figures or no-data marks; the first may hold only a stranded letter),
/// and no value column holds one in both, unless it is a footnote letter
/// left over its value?
fn splits_values(curr: &[String], row: &[String]) -> bool {
    let is_value = |c: &String| c.chars().any(|ch| ch.is_ascii_digit()) || NO_DATA_MARKS.contains(&c.trim());
    let holds_value = |r: &[String]| r.iter().skip(1).any(is_value);
    let apart = curr.iter().zip(row).skip(1).all(|(a, b)| a.trim().is_empty() || b.trim().is_empty() || is_lone_mark(a));
    let marks_value = |r: &[String]| r.iter().skip(1).any(|c| is_lone_mark(c));
    (holds_value(curr) || marks_value(curr)) && holds_value(row) && apart
}

/// Is `row`, `gap` below the open row `curr`, the second line of `curr`'s
/// wrapped label, the two closer than a row pitch and splitting its values?
/// Both lines must start with a text label: figure-first lines (a chart's
/// value labels) are rows of their own.
fn is_split_record(curr: &[String], row: &[String], gap: f64, pitch: f64) -> bool {
    let labelled = |r: &[String]| r.first().is_some_and(|c| is_text_column_cell(c));
    labelled(curr) && labelled(row) && gap < WRAPPED_LABEL_PITCH_FRAC * pitch && splits_values(curr, row)
}

/// A cell of a genuine *text* column: it carries at least one word of three or
/// more letters. Used to tell a wrapped description line (which continues the
/// row above) from a sparse date/code row in a numeric first column (which is
/// its own logical record).
fn is_text_column_cell(cell: &str) -> bool {
    cell.split_whitespace().any(|t| {
        t.trim_matches(|ch: char| !ch.is_alphabetic())
            .chars()
            .count()
            >= 3
    })
}

/// Whether `header` reads as a row of short column labels rather than a data
/// record: every non-empty cell holds at most four words. Used to gate the
/// tall-first-cell continuation join to grids that actually have a header.
fn header_cells_are_short(header: &[String]) -> bool {
    let mut filled = 0usize;
    for c in header.iter() {
        if c.trim().is_empty() {
            continue;
        }
        filled += 1;
        if c.split_whitespace().count() > 4 {
            return false;
        }
    }
    filled >= 2
}

/// How close (in em of the line's font size) a first-column line's right edge
/// must come to the next column's ruler for the cell to read as *wrapped*.
const WRAP_EDGE_EM: f64 = 1.5;

/// Whether the first-column cell of line `ri` ran to the column edge: its last
/// column-0 word ends within [`WRAP_EDGE_EM`] em of the next column's ruler. A
/// short label that stops well short of the edge did not wrap, so a following
/// column-0-only line is a new record, not a continuation. A line whose text
/// runs out in a dot leader (`...` / `…`) only *looks* like it reaches the edge;
/// it is a table-of-contents/notice leader, never a wrapped sentence.
fn col0_reached_the_edge(info: &[RowInfo], ri: usize, rulers: &[f64], spine: bool) -> bool {
    if rulers.len() < 2 {
        return false;
    }
    let mut end = f64::NEG_INFINITY;
    let mut text = String::new();
    for (wi, &col) in assign_columns(info, ri, rulers).iter().enumerate() {
        if col == 0 {
            end = end.max(info[ri].words[wi].x1);
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&info[ri].words[wi].text);
        }
    }
    if !end.is_finite() || ends_in_dot_leader(&text) {
        return false;
    }
    // A header-spine window's rulers are its columns' *centres*, so the first
    // column's edge is the midpoint of the first two centres; every other grid
    // passes column *starts*, where the next start *is* the edge.
    let edge = if spine {
        0.5 * (rulers[0] + rulers[1])
    } else {
        rulers[1]
    };
    end >= edge - WRAP_EDGE_EM * info[ri].size.max(0.1)
}

/// Whether `text` ends in a dot leader: an ellipsis character, or three or more
/// trailing dots (optionally separated by spaces).
fn ends_in_dot_leader(text: &str) -> bool {
    let t = text.trim_end();
    if t.ends_with('…') {
        return true;
    }
    t.chars()
        .rev()
        .take_while(|c| *c == '.' || *c == ' ')
        .filter(|c| *c == '.')
        .count()
        >= 3
}

/// Whether a line opens with a footnote/reference marker — `(*)`, `*`, `(1)`,
/// `1)` or a leading superscript digit. Such a line is never a wrapped
/// continuation of the row above; it stays outside the table.
fn starts_with_footnote_marker(cell: &str) -> bool {
    let t = cell.trim_start();
    if t.starts_with("(*") || t.starts_with('*') {
        return true;
    }
    if let Some(rest) = t.strip_prefix('(') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && rest[digits.len()..].starts_with(')') {
            return true;
        }
    }
    matches!(
        t.chars().next(),
        Some('¹' | '²' | '³' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹' | '⁰')
    )
}

/// Consolidates multi-line table rows and multi-line headers into single logical rows.
/// Uses the table's own natural line pitch (median baseline difference) to cleanly distinguish
/// intra-row continuation lines from inter-row paragraph / row margins.
pub fn consolidate_table_rows(
    table_rows: Vec<Vec<String>>,
    win_rows: &[usize],
    lines: &[Vec<Span>],
    info: &[RowInfo],
    rulers: &[f64],
    spine: bool,
) -> Vec<Vec<String>> {
    if table_rows.len() <= 1 {
        return table_rows;
    }
    let num_cols = table_rows[0].len();

    // 1. Calculate natural intra-line pitch from the table's own baseline differences
    let pitch_lines: Vec<(f64, f64)> = win_rows.iter().map(|&i| (lines[i][0].y, info[i].size)).collect();
    let natural_pitch = natural_line_pitch(&pitch_lines).unwrap_or_else(|| {
        let avg_size = win_rows.iter().map(|&i| info[i].size).sum::<f64>() / win_rows.len() as f64;
        1.2 * avg_size
    });

    let row_break_threshold = 1.5 * natural_pitch;

    // 2. Header rows identification: row 0 is header.
    // In wide grids (>= 3 columns), check if row 1 is a bilingual/unit header continuation:
    //
    // Whether row 0 is a header at all uses the same rule the Markdown renderer
    // uses (`first_row_is_header`), so consolidation and rendering agree: a
    // headerless label/value grid (the billet's
    // `DAI HUNG PHAM - 1989 | 28.00 € | …`) keeps its first row as data and can
    // absorb its own continuation lines.
    let row0_is_header = CanvasTable::first_row_is_header(&table_rows);
    let mut header_rows_count = 1usize;
    if row0_is_header && num_cols >= 3 && table_rows.len() > 2 {
        let prev_line = win_rows[0];
        let curr_line = win_rows[1];
        let gap = lines[prev_line][0].y - lines[curr_line][0].y;
        let candidate_row = &table_rows[1];
        let filled = candidate_row.iter().filter(|c| !c.trim().is_empty()).count();
        // A header split across two visual rows often has only one cell in the
        // second row (e.g. "ELO Rating" under a "Model | MT-Bench" first row).
        // Merge it when the two rows are *complementary* — no column carries a
        // cell in both — so the header reads "Model | ELO Rating | MT-Bench"
        // instead of the lone cell becoming the first data row.
        let complementary = filled >= 1
            && (0..num_cols)
                .all(|c| table_rows[0][c].trim().is_empty() || candidate_row[c].trim().is_empty());
        // A two-line header may instead repeat the *same* column's label
        // vertically ("Item subtotal" over "(excl. VAT)"): the lone cell then
        // sits in a column the first line already fills, which is a vertical
        // continuation of that label, not a one-cell data row. Only a
        // header-spine window may take this path; elsewhere consolidation must
        // behave exactly as before. A footnote/reference line is never a header
        // continuation.
        let vertical_continuation = spine
            && filled >= 1
            && !starts_with_footnote_marker(&candidate_row[0])
            && (0..num_cols)
                .all(|c| candidate_row[c].trim().is_empty() || !table_rows[0][c].trim().is_empty());
        if gap <= row_break_threshold
            && !is_own_header_row(&lines[prev_line], &lines[curr_line], natural_pitch)
            && !has_data_tokens(candidate_row)
            && (filled >= 2 || complementary || vertical_continuation)
        {
            header_rows_count = 2;
        }
    }

    let mut consolidated: Vec<Vec<String>> = Vec::new();
    // The first data row index: past the header when row 0 is one, otherwise 0
    // itself. A headerless first row must stay open (`cur_row`) so its own
    // wrapped continuation lines merge into it instead of becoming blank-keyed
    // rows of their own (the billet's middle column).
    let data_start = if row0_is_header { header_rows_count } else { 0 };
    if header_rows_count > 1 {
        let mut merged_header = table_rows[0].clone();
        for h in 1..header_rows_count {
            for c in 0..num_cols {
                let s_prev = merged_header[c].trim();
                let s_curr = table_rows[h][c].trim();
                if s_prev.is_empty() {
                    merged_header[c] = s_curr.to_string();
                } else if !s_curr.is_empty() && s_curr != s_prev {
                    merged_header[c] = format!("{}{}{}", s_prev, CELL_LINE_BREAK, s_curr);
                }
            }
        }
        consolidated.push(merged_header);
    } else if row0_is_header {
        consolidated.push(table_rows[0].clone());
    }

    // 3. Data rows consolidation
    let mut cur_row: Option<Vec<String>> = if data_start == 0 {
        Some(table_rows[0].clone())
    } else {
        None
    };
    let mut prev_y = if data_start == 0 {
        lines[win_rows[0]][0].y
    } else {
        lines[win_rows[header_rows_count - 1]][0].y
    };

    for r_idx in data_start..table_rows.len() {
        if r_idx == 0 {
            continue; // already seeded as the open row above
        }
        let line_idx = win_rows[r_idx];
        let y = lines[line_idx][0].y;
        let gap = prev_y - y;

        let row_cells = &table_rows[r_idx];
        let filled_count = row_cells.iter().filter(|c| !c.trim().is_empty()).count();
        if filled_count == 0 {
            continue;
        }

        let is_continuation = match &cur_row {
            None => false,
            Some(curr) => {
                if gap > row_break_threshold {
                    false
                } else {
                    let curr_filled = curr.iter().filter(|c| !c.trim().is_empty()).count();
                    let first_col_curr = curr.iter().position(|c| !c.trim().is_empty());
                    let first_col_row = row_cells.iter().position(|c| !c.trim().is_empty());

                    let is_parenthetical = row_cells.iter().any(|c| c.trim().starts_with('(') && !is_flagged_value(c));
                    let curr_has_col0 = !curr[0].trim().is_empty();
                    let row_has_col0 = !row_cells[0].trim().is_empty();

                    if is_parenthetical && !(spine && starts_with_footnote_marker(&row_cells[0])) {
                        true
                    } else if curr_has_col0 && !row_has_col0 {
                        true
                    } else if !curr_has_col0 && row_has_col0 && is_compact_row_anchor(&row_cells[0]) {
                        // A multi-line record may carry its first-column anchor
                        // on the *second* visual line: the itinerary's times
                        // line ("10:05 11:30", no first-column value) sits above
                        // its date/leg line ("28MAR …", which starts column 0).
                        // Joining is only safe when that fresh first cell is a
                        // compact date/code, not a descriptive label — a new
                        // logical data row ("Nombre de tests réalisés") must
                        // never be folded into the sparse anchorless line above
                        // it (C2 `036c761a`).
                        true
                    } else if is_split_record(curr, row_cells, gap, natural_pitch) {
                        true
                    } else if first_col_curr == first_col_row && filled_count >= 2 && filled_count >= curr_filled {
                        false
                    } else if spine
                        && num_cols >= 3
                        && row0_is_header
                        && header_cells_are_short(&table_rows[0])
                        && row_has_col0
                        && first_col_row == Some(0)
                        && filled_count == 1
                        && curr_filled >= 2
                        && is_text_column_cell(&curr[0])
                        && is_text_column_cell(&row_cells[0])
                        && !starts_with_footnote_marker(&row_cells[0])
                        && (curr[0].contains(CELL_LINE_BREAK)
                            || col0_reached_the_edge(info, win_rows[r_idx - 1], rulers, spine))
                    {
                        // A column-0-only line continues the open row's first
                        // cell only when that cell is *wrapping*: either the
                        // row already carries a wrapped continuation, or the
                        // previous line ran to the column edge. This is
                        // restricted to header-spine windows; every other grid
                        // consolidates exactly as before. A section label under
                        // a short row, and any footnote/reference line, is its
                        // own record; the sample's trailing reference line joins
                        // on the first clause.
                        true
                    } else {
                        // A continuation row carries no fresh first-column value
                        // of its own; a row that starts its own first cell is a
                        // new logical row even when it fills fewer columns than
                        // the row above — a sparse value column (e.g. the
                        // "± 0.07" of only one benchmark row) must not fold the
                        // whole grid into a single `<br>`-joined row.
                        !row_has_col0 && filled_count < curr_filled
                    }
                }
            }
        };

        if is_continuation {
            let curr = cur_row.as_mut().unwrap();
            let split = is_split_record(curr, row_cells, gap, natural_pitch);
            for c in 0..num_cols {
                let s_prev = curr[c].trim();
                let s_curr = row_cells[c].trim();
                if s_prev.is_empty() {
                    curr[c] = s_curr.to_string();
                } else if split && is_lone_mark(s_prev) && !s_curr.is_empty() {
                    curr[c] = format!("{s_curr}{VALUE_MARK_JOIN}{s_prev}");
                } else if !s_curr.is_empty() {
                    if s_prev.ends_with('/') || s_prev.ends_with(crate::reflow::WRAP_HYPHENS) {
                        curr[c] = format!("{} {}", s_prev, s_curr);
                    } else {
                        curr[c] = format!("{}{}{}", s_prev, CELL_LINE_BREAK, s_curr);
                    }
                }
            }
        } else {
            if let Some(finished) = cur_row.take() {
                consolidated.push(finished);
            }
            cur_row = Some(row_cells.clone());
        }

        prev_y = y;
    }

    if let Some(finished) = cur_row {
        consolidated.push(finished);
    }

    consolidated
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
