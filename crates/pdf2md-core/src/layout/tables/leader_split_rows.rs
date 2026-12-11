// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Dot-leader rows a producer set as two lines: the label (often with a
//! raised footnote mark, "GAFO⁴") as a line of its own, then the dot leader
//! and values a hair below it on the same visual row. Read apart, the label
//! becomes a label-only row and the values a row without a label.

use super::header_rows::line_font_size;
use super::leader_rows::parse_leader_row;
use crate::layout::glyph_stream::Span;

/// A label line and the leader line it belongs to sit on baselines at most
/// this many em apart (a raised mark or the leader dots shift a baseline;
/// the next row sits a full line pitch away).
const SAME_BASELINE_EM: f64 = 0.5;

/// Whether `line` reads as a row without a label: a dot leader or values
/// from its start.
fn is_labelless_row(line: &[Span]) -> bool {
    parse_leader_row(line).is_some_and(|r| r.label.is_empty())
}

/// `lines` with each line joined into the labelless row right after it on
/// the same baseline: the two are one visual row. The joined line is left
/// empty, so line indices hold. A line set beside the row (the row of a
/// table to its right, the row drawn twice) needs no guard here: its cells
/// do not end up in the row (pinned by the guard tests).
pub(super) fn rejoin_split_rows(lines: &[Vec<Span>]) -> Vec<Vec<Span>> {
    let mut out = lines.to_vec();
    for i in 1..out.len() {
        let (Some(label), Some(start)) = (out[i - 1].first(), out[i].first()) else { continue };
        let size = line_font_size(&out[i - 1]).max(line_font_size(&out[i]));
        if (label.y - start.y).abs() <= SAME_BASELINE_EM * size && is_labelless_row(&out[i]) {
            let label_line = std::mem::take(&mut out[i - 1]);
            out[i].splice(0..0, label_line);
        }
    }
    out
}
