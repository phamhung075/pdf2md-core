// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Rendering of column-band runs of visual lines (see `push_band_lines`).

use super::*;

/// Render a `detect_column_bands` result into `out`. A single `Full` band
/// (the common case: no column layout in this stretch of the page) renders
/// byte-identically to walking the same lines one by one — `prev_line_y` and
/// `list_state` carry through unchanged. A `Columns` band renders its left
/// stream fully, then its right stream fully, and a `Stacks` band renders each
/// of its columns left-to-right, each starting its own paragraph/list context
/// (mirroring `render_human_order`'s stream loop) so column content recovered
/// mid-page doesn't inherit spacing or list state from the unrelated column
/// next to it. Each segment is rendered by `render`.
pub(crate) fn push_band_lines(
    out: &mut String,
    bands: &[ColumnBand],
    prev_line_y: &mut Option<f64>,
    list_state: &mut ListRunState,
    body_size: f64,
    page_width: Option<f64>,
    render: LineRenderer,
) {
    for band in bands {
        match band {
            ColumnBand::Full(rows) => {
                list_state.extend_column(rows);
                for line in rows {
                    push_line_with(out, line, prev_line_y, list_state, body_size, page_width, render);
                }
            }
            ColumnBand::Columns { left, right } => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                *prev_line_y = None;
                *list_state = ListRunState::default();
                list_state.begin_column(left);
                for line in left {
                    push_line_with(out, line, prev_line_y, list_state, body_size, page_width, render);
                }
                // Paragraph break between the two column streams. Without it
                // the last line of the left column and the first line of the
                // right column are emitted as consecutive lines, and the
                // paragraph reflow (`reflow.rs`) can join them into one
                // sentence when the left line has no terminator and the right
                // line starts lowercase (WP-C residual: column weld).
                if !right.is_empty() {
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push('\n');
                }
                *prev_line_y = None;
                *list_state = ListRunState::default();
                list_state.begin_column(right);
                for line in right {
                    push_line_with(out, line, prev_line_y, list_state, body_size, page_width, render);
                }
            }
            ColumnBand::Stacks(columns) => {
                for (ci, col) in columns.iter().enumerate() {
                    // Paragraph break between two column streams (as in
                    // `Columns`), so the reflow pass cannot weld the last line of
                    // one column to the first line of the next. The first column
                    // keeps the surrounding block's spacing state: the line
                    // before the stack (a heading or body line) must still be
                    // able to open a blank line before the stack's first line.
                    if ci > 0 && !col.is_empty() {
                        if !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push('\n');
                        *prev_line_y = None;
                        *list_state = ListRunState::default();
                    }
                    list_state.begin_column(col);
                    for line in col {
                        push_line_with(out, line, prev_line_y, list_state, body_size, page_width, render);
                    }
                }
            }
        }
    }
}
