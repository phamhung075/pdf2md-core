// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Which column of a table window a word starts in.

/// The x positions that part a window's columns, one fewer than columns.
pub(crate) struct ColumnBounds {
    bounds: Vec<f64>,
    /// The bounds never decrease, so a column is found by bisection.
    ascending: bool,
}

impl ColumnBounds {
    pub(crate) fn new(bounds: Vec<f64>) -> Self {
        let ascending = bounds.windows(2).all(|p| p[0] <= p[1]);
        ColumnBounds { bounds, ascending }
    }

    /// The midpoints between consecutive `rulers`.
    pub(crate) fn between(rulers: &[f64]) -> Self {
        Self::new(rulers.windows(2).map(|p| (p[0] + p[1]) / 2.0).collect())
    }

    /// The column a word starting at `x0` falls in: the first whose right
    /// bound lies past it, else the last.
    pub(crate) fn of(&self, x0: f64) -> usize {
        if self.ascending {
            return self.bounds.partition_point(|&b| !(x0 < b));
        }
        self.bounds.iter().position(|&b| x0 < b).unwrap_or(self.bounds.len())
    }
}

#[cfg(test)]
mod tests {
    use super::ColumnBounds;

    /// The column found must be the first bound past the word, also when the
    /// bounds run back (a header read out of order) or hold no number.
    #[test]
    fn a_word_falls_in_the_first_column_whose_bound_lies_past_it() {
        for bounds in [vec![], vec![10.0, 20.0, 20.0, 35.0], vec![20.0, 10.0, 30.0], vec![10.0, f64::NAN, 30.0]] {
            let columns = ColumnBounds::new(bounds.clone());
            for x in [f64::NEG_INFINITY, 5.0, 10.0, 15.0, 20.0, 29.9, 35.0, 40.0, f64::NAN] {
                let first = bounds.iter().position(|&b| x < b).unwrap_or(bounds.len());
                assert_eq!(columns.of(x), first, "{x} in {bounds:?}");
            }
        }
    }
}
