// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Year labels as a table's header row.
//!
//! A bare year ("2023") reads like a value cell, so a first row of year
//! labels over numeric columns looks like the first data row of a headerless
//! label/value grid. Several year labels, each over a column whose values are
//! measurements rather than years, are a header row.

/// A header row carries at least this many year labels.
const MIN_YEAR_LABELS: usize = 2;
/// Years a header label may name.
const YEAR_RANGE: std::ops::RangeInclusive<u32> = 1800..=2199;
/// Digits of a year label.
const YEAR_DIGITS: usize = 4;

/// Whether `cell` is a bare year label ("2024").
pub(crate) fn is_year(cell: &str) -> bool {
    let t = cell.trim();
    t.len() == YEAR_DIGITS && t.chars().all(|c| c.is_ascii_digit()) && t.parse().is_ok_and(|y| YEAR_RANGE.contains(&y))
}

/// Whether `rows[0]` labels at least [`MIN_YEAR_LABELS`] columns with a year
/// over values that are not years themselves.
pub(super) fn first_row_labels_years(rows: &[Vec<String>]) -> bool {
    let first = match rows.first() {
        Some(r) => r,
        None => return false,
    };
    let year_columns = first
        .iter()
        .enumerate()
        .filter(|(_, v)| is_year(v))
        .filter(|(c, _)| {
            let below: Vec<&str> = rows[1..].iter().filter_map(|r| r.get(*c)).map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
            !below.is_empty() && !below.iter().any(|v| is_year(v))
        })
        .count();
    year_columns >= MIN_YEAR_LABELS
}
