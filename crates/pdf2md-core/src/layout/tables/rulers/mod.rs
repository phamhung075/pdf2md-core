// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Stage 3 & Stage 3b ruler scanning, grid alignment, and column corridor analysis.

mod tokens;
pub use tokens::*;
mod rulers;
pub use rulers::*;
mod row_facts;
use row_facts::*;
mod edge_reader;
use edge_reader::*;
mod spot_memo;
use spot_memo::*;
mod ruler_window;
use ruler_window::*;
mod window_growth;
use window_growth::*;
mod cells;
use cells::*;
mod banded;
use banded::*;
mod grid_scan;
use grid_scan::*;
mod header_spine;
use header_spine::*;
pub(super) use header_spine::row_cells;
mod header_spine_legacy;
#[cfg(test)]
mod header_spine_tests;
mod window_rules;
use window_rules::*;
mod scan;
pub use scan::*;

use crate::layout::glyph_stream::Span;
use crate::layout::reading_order::{detect_column_bands_for_tables, ColumnBand};
use crate::layout::tables::consolidation::{bucket, bucket_rows_content_aware, bucket_words, consolidate_table_rows, merge_complementary_columns, ColumnBounds};
use crate::layout::tables::validation::{has_data_tokens, is_tabular_rows};
use crate::models::BoundingBox;

/// Ruler-alignment tolerance as a fraction of a row's font size, clamped
/// between [`TOL_MIN_PT`] and [`TOL_MAX_PT`].
pub(super) const TOL_SIZE_FRAC: f64 = 0.06;
pub(super) const TOL_MIN_PT: f64 = 0.5;
pub(super) const TOL_MAX_PT: f64 = 1.2;
/// Minimum column gutter: [`MIN_GUTTER_SIZE_MULT`] × font size, floored at
/// [`MIN_GUTTER_FLOOR_PT`].
pub(super) const MIN_GUTTER_SIZE_MULT: f64 = 1.1;
pub(super) const MIN_GUTTER_FLOOR_PT: f64 = 6.0;

/// Per-row alignment tolerance in points for a row of `size` pt.
pub(super) fn tol_for(size: f64) -> f64 {
    (TOL_SIZE_FRAC * size).clamp(TOL_MIN_PT, TOL_MAX_PT)
}

/// Minimum gutter width in points for a table set in `size` pt.
pub(super) fn min_gutter_for(size: f64) -> f64 {
    (MIN_GUTTER_SIZE_MULT * size).max(MIN_GUTTER_FLOOR_PT)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_common;
#[cfg(test)]
mod dense_page_tests;
#[cfg(test)]
mod window_rules_tests;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod long_window_tests;
#[cfg(test)]
mod tests_part2;
#[cfg(test)]
mod prose_veto_tests;
#[cfg(test)]
mod sign_tokens_tests;
#[cfg(test)]
mod band_label_tests;
#[cfg(test)]
mod stub_edge_tests;
