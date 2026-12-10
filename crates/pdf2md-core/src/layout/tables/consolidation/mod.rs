// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Table cell bucketing, multi-line row consolidation, and complementary column merging.

use crate::layout::reading_order::is_monetary_amount;
use crate::layout::tables::rulers::{RowInfo, WordTok};
use crate::models::CELL_LINE_BREAK_PENDING;

mod rows;
mod value_bounds;
use value_bounds::{is_lone_mark, window_bounds};
pub use rows::consolidate_table_rows;

/// Join one matrix cell's same-line `words` into its text.
///
/// Adjacent words are joined with a single space exactly as before, except
/// when *both* are complete monetary amounts and the x-gap between them
/// reaches the table's `min_gutter`: those are two visual columns that the
/// ruler pass filed into one cell (a single sparse ruler), so an in-cell line
/// break is inserted and the two amounts read as separate lines of the cell.
///
/// The break is inserted in its deferred form, [`CELL_LINE_BREAK_PENDING`],
/// which every structural pass already reads as the whitespace it replaces; the
/// Markdown renderer swaps it for [`CELL_LINE_BREAK`] at emission. This keeps
/// the join purely a render-time change. Every other pair — including a
/// space-grouped amount split into several tokens by a sub-`min_gutter`
/// thousands gap — keeps today's space.
fn join_cell_words(words: &[&WordTok], min_gutter: f64) -> String {
    let mut out = String::new();
    let mut prev: Option<&WordTok> = None;
    for w in words {
        if let Some(p) = prev {
            let separate_columns =
                is_monetary_amount(&p.text) && is_monetary_amount(&w.text) && w.x0 - p.x1 >= min_gutter;
            if separate_columns {
                out.push(CELL_LINE_BREAK_PENDING);
            } else {
                out.push(' ');
            }
        }
        out.push_str(&w.text);
        prev = Some(w);
    }
    out
}

/// Assign every word of row `ri` to a column, using the ruler midpoints.
///
/// A word whose start lies within an ordinary word space of the previous
/// word's end belongs to the *same cell*, so it inherits that word's column
/// instead of being tested against the midpoint on its own. PDF producers
/// routinely draw one multi-word cell as several runs whose starts straddle
/// the midpoint boundary — the model-name-plus-version cell "WizardLM 13B
/// v1.2", the benchmark annotation "6.84 ± 0.07", the header "MT-Bench" —
/// and the pure per-word midpoint test then cuts that cell across two
/// columns. A genuine column boundary is always at least a column gutter
/// wide (`table_rulers_opts`'s `min_gutter`, ~1.1em), far wider than the
/// `0.65em` word space tested here, so an intra-cell word space can only
/// ever join two words of the same cell; it can never fuse two real columns.
///
/// This is deliberately used only for the *emitted* cells
/// (`bucket_rows_content_aware`). The `flowing`/`multi_col` validation passes
/// keep the plain per-word midpoint `bucket`/`bucket_words`, because
/// collapsing a dense grid's tight columns there would disarm the `flowing`
/// prose veto and annex whole pages of prose into a spurious table.
pub(crate) fn assign_columns(info: &[RowInfo], ri: usize, rulers: &[f64]) -> Vec<usize> {
    let bounds: Vec<f64> = rulers.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect();
    assign_columns_within(info, ri, &bounds)
}

/// [`assign_columns`] with the column `bounds` given (one fewer than columns).
fn assign_columns_within(info: &[RowInfo], ri: usize, bounds: &[f64]) -> Vec<usize> {
    let ncol = bounds.len() + 1;
    let words = &info[ri].words;
    let size = info[ri].size.max(0.1);
    let mut out = Vec::with_capacity(words.len());
    for (wi, w) in words.iter().enumerate() {
        let mut col = bounds.iter().position(|&b| w.x0 < b).unwrap_or(ncol - 1);
        if wi > 0 && w.x0 - words[wi - 1].x1 < 0.65 * size {
            col = out[wi - 1];
        }
        out.push(col);
    }
    out
}

/// Bucket words of row `ri` into columns separated by the ruler midpoints (as WordTok references).
pub fn bucket_words<'a>(info: &'a [RowInfo], ri: usize, rulers: &[f64]) -> Vec<Vec<&'a WordTok>> {
    let ncol = rulers.len();
    let bounds: Vec<f64> = rulers.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect();
    let mut cells: Vec<Vec<&'a WordTok>> = vec![Vec::new(); ncol];
    for w in &info[ri].words {
        let col = bounds.iter().position(|&b| w.x0 < b).unwrap_or(ncol - 1);
        cells[col].push(w);
    }
    cells
}

/// Bucket words of row `ri` into columns separated by the ruler midpoints.
pub fn bucket(info: &[RowInfo], ri: usize, rulers: &[f64]) -> Vec<String> {
    let ncol = rulers.len();
    let bounds: Vec<f64> = rulers.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect();
    let mut cells: Vec<Vec<String>> = vec![Vec::new(); ncol];
    for w in &info[ri].words {
        let col = bounds.iter().position(|&b| w.x0 < b).unwrap_or(ncol - 1);
        cells[col].push(w.text.clone());
    }
    cells.into_iter().map(|c| c.join(" ")).collect()
}

/// Bucket every row of a window with [`bucket`], then pull back words that the
/// pure midpoint rule stranded in the following column.
///
/// `bucket` assigns a word to whichever column's ruler midpoint contains the
/// word's *start*. That is right for the two ordinary shapes — a left-aligned
/// cell beginning at its column ruler, and a right-aligned numeric value whose
/// (varying) start still falls inside its own column — but it mis-files the
/// tail of the *previous* column's multi-word label when that tail happens to
/// start beyond the midpoint. In the totals block of the ZUGFeRD "EN16931
/// Rabatte" invoice, "Steuerbetrag in EUR" renders with "EUR" at x=454, past
/// the midpoint (398) between the label ruler (288) and the amount ruler (508),
/// so the amount cell came out as "EUR 21,30" instead of "Steuerbetrag in EUR"
/// + "21,30" (the vision transcription and the raw span geometry both read the
/// unit as part of the label).
///
/// A word is rescued only when every one of these holds:
///   * it is the leading token of a *value* cell whose remaining tokens are all
///     numeric — the "<unit> <amount>" shape ("EUR 21,30"). This keeps the
///     rescue from re-filing header words or wrapped multi-word cells in
///     unrelated grids;
///   * it starts at least a full alignment tolerance before its own column's
///     start ruler, so a value merely jittering around the ruler is untouched;
///   * it begins to the right of the previous column's content edge and is
///     geometrically closer to that edge than to this column's ruler, so a long
///     value whose start dips left of the ruler is not moved.
///
/// `min_gutter` is the window's own minimum column gutter (`min_gutter_for` of
/// its largest font), the same value the ruler pass used. It is threaded into
/// [`join_cell_words`] so two complete monetary amounts separated by at least
/// that gutter — i.e. two real columns the sparse ruler filed into one cell —
/// are emitted on separate in-cell lines.
pub fn bucket_rows_content_aware(
    info: &[RowInfo],
    win_rows: &[usize],
    rulers: &[f64],
    tol: f64,
    min_gutter: f64,
) -> Vec<Vec<String>> {
    let ncol = rulers.len();
    let bounds = window_bounds(info, win_rows, rulers, tol);
    let assign = |w: &WordTok| bounds.iter().position(|&b| w.x0 < b).unwrap_or(ncol - 1);
    let has_digit = |t: &str| t.chars().any(|c| c.is_ascii_digit());

    // Pass 1: the right edge of the content each column actually holds, using
    // the ordinary midpoint assignment. This is what a rescued word is compared
    // against — per-row extents are not enough, because the label that "EUR"
    // continues ("…Zuschläge") reaches farther right on a different row.
    let mut extents = vec![f64::NEG_INFINITY; ncol];
    for &ri in win_rows {
        for w in &info[ri].words {
            let col = assign(w);
            extents[col] = extents[col].max(w.x1);
        }
    }

    win_rows
        .iter()
        .map(|&ri| {
            let words = &info[ri].words;
            // Same word-space-aware assignment `bucket`/`bucket_words` use, so
            // the emitted cells agree with the cells the validation passes saw.
            let assigned: Vec<usize> = assign_columns_within(info, ri, &bounds);
            let is_leading_unit = |wi: usize| {
                let col = assigned[wi];
                if has_digit(&words[wi].text) || assigned[..wi].contains(&col) {
                    return false;
                }
                let mut have_number = false;
                for (j, &c) in assigned.iter().enumerate() {
                    if j == wi || c != col {
                        continue;
                    }
                    if !has_digit(&words[j].text) {
                        return false;
                    }
                    have_number = true;
                }
                have_number
            };

            let mut cells: Vec<Vec<&WordTok>> = vec![Vec::new(); ncol];
            for (wi, w) in words.iter().enumerate() {
                let mut col = assigned[wi];
                while col > 0 && is_leading_unit(wi) {
                    let ruler = rulers[col];
                    if w.x0 >= ruler - tol {
                        break;
                    }
                    let left_extent = extents[..col]
                        .iter()
                        .cloned()
                        .fold(f64::NEG_INFINITY, f64::max);
                    if left_extent.is_finite()
                        && w.x0 > left_extent
                        && (w.x0 - left_extent) < (ruler - w.x0)
                    {
                        col -= 1;
                    } else {
                        break;
                    }
                }
                cells[col].push(w);
            }
            cells
                .into_iter()
                .map(|c| join_cell_words(&c, min_gutter))
                .collect()
        })
        .collect()
}

/// Merges complementary adjacent columns (e.g. where an indented cell value never co-occurs with the column header,
/// the content falls geometrically inside the text span of column c and they never co-occur on the same line).
pub fn merge_complementary_columns(
    mut table_rows: Vec<Vec<String>>,
    win_rows: &[usize],
    info: &[RowInfo],
    rulers: &[f64],
    tol: f64,
) -> (Vec<Vec<String>>, Vec<f64>) {
    if table_rows.is_empty() || table_rows[0].len() < 2 {
        return (table_rows, rulers.to_vec());
    }
    let mut current_rulers = rulers.to_vec();
    let mut c = 0;
    while c + 1 < current_rulers.len() {
        let r0 = current_rulers[c];
        let r1 = current_rulers[c + 1];

        // Find the maximum right edge (x1) of words assigned to column c
        let bounds: Vec<f64> = current_rulers.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect();
        let ncol = current_rulers.len();
        let mut max_x1_c = r0;
        for &ri in win_rows {
            for w in &info[ri].words {
                let col = bounds.iter().position(|&b| w.x0 < b).unwrap_or(ncol - 1);
                if col == c {
                    max_x1_c = max_x1_c.max(w.x1);
                }
            }
        }

        // Two adjacent columns are complementary if they never co-occur on the
        // same visual line AND one of:
        // 1) the columns' geographic extents say they are really one cell:
        //    - if r1 is the *right edge* of column c (an end-derived ruler,
        //      i.e. a word ends exactly there), they merge as soon as the text
        //      reaches r1;
        //    - if r1 is the *start* of the next column (a start-derived ruler),
        //      the text must genuinely extend past r1 by more than `tol`,
        //      otherwise the word merely touches the next column's start and
        //      the columns are distinct. This margin is essential once run
        //      advances are correct, because tightly-packed header cells end
        //      within a fraction of a point of the next ruler.
        // 2) the two rulers are a tight pair (much closer to each other than to
        //    the next ruler) — absorbs a header column whose value is indented
        //    into a second ruler, and a row stub split over a year and a period
        //    position. No header test: `never_cooccur` already rules out a pair
        //    with a header cell over each column, and a band label or an
        //    empty first row says nothing about the pair.
        let never_cooccur = table_rows
            .iter()
            .all(|r| r[c].trim().is_empty() || r[c + 1].trim().is_empty());
        // A footnote letter left on its own (a wrapped label's first line
        // whose value sits on the next) marks a value: it starts no column.
        let r1_is_start = win_rows.iter().any(|&ri| {
            info[ri]
                .words
                .iter()
                .any(|w| (w.x0 - r1).abs() <= tol * 1.5 && !is_lone_mark(w))
        });
        let extends_into = if r1_is_start {
            max_x1_c - r1 > tol
        } else {
            max_x1_c + tol >= r1
        };
        let next_ruler_gap = if c + 2 < current_rulers.len() {
            current_rulers[c + 2] - r1
        } else {
            100.0
        };
        let r_gap = r1 - r0;
        let is_tight_pair = r_gap < next_ruler_gap * 0.75;

        let should_merge = never_cooccur && (extends_into || is_tight_pair);

        if should_merge {
            for r in table_rows.iter_mut() {
                if r[c].trim().is_empty() {
                    r[c] = std::mem::take(&mut r[c + 1]);
                }
                r.remove(c + 1);
            }
            current_rulers.remove(c + 1);
            // The merge widened the gap right of `c - 1`'s pair: re-judge it
            // (a stub split by a now-absorbed sliver column is a tight pair).
            c = c.saturating_sub(1);
            continue;
        }
        c += 1;
    }
    (table_rows, current_rulers)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod merge_tests;
