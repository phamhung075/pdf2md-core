// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header rows made of numbers.
//!
//! A header cell is not always text: years (`2019`, `2019-20`), column
//! numbers (`(1)`), age or size bands (`18-24`, `$25,000-49,999`) and shares
//! (`25%`) are numbers too. A row of them over a text stub has the cell
//! shapes of a body row, so shape alone cannot tell a new table's header from
//! a continuation's first row. [`names_columns`] answers on the safe side: a
//! body row that could also be such a header counts as one.

/// First and last year a header cell names.
const YEARS: std::ops::RangeInclusive<u32> = 1900..=2100;
/// Minus signs and dashes: a sign before a number, a range between two.
const DASHES: &str = "-\u{2212}\u{2013}\u{2014}";
/// Units and brackets around a number, which do not change what it names.
const NUMBER_TRIM: &str = "$\u{20ac}\u{a3}%() ";

/// Whether the value cells of a row may be column labels: one of them names a
/// year, or every one of them is a whole number or a range of whole numbers.
/// A decimal, grouped, fractional or signed value is a measurement. `values`
/// are the non-empty value cells that hold a number.
pub(super) fn names_columns<'a>(values: impl Iterator<Item = &'a str> + Clone) -> bool {
    values.clone().any(names_year) || values.clone().next().is_some() && values.clone().all(whole_number_label)
}

/// Whether a whole run of digits in `cell` is a year.
fn names_year(cell: &str) -> bool {
    cell.split(|c: char| !c.is_ascii_digit())
        .any(|run| run.parse().is_ok_and(|y| YEARS.contains(&y)))
}

/// A whole number without digit grouping, or a range of whole numbers.
fn whole_number_label(cell: &str) -> bool {
    let bare: String = cell.chars().filter(|&c| !NUMBER_TRIM.contains(c)).collect();
    let whole = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    match bare.split_once(|c| DASHES.contains(c)) {
        Some((low, high)) => whole(&low.replace(',', "")) && whole(&high.replace(',', "")),
        // An open band: `65+`.
        None => whole(bare.strip_suffix('+').unwrap_or(&bare)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(cells: &[&str]) -> bool {
        names_columns(cells.iter().copied())
    }

    #[test]
    fn years_numbers_and_bands_may_name_columns() {
        for row in [
            &["2019", "2020"][..],
            &["1900", "12.5"],
            &["12.5", "2100"],
            &["2019", "12.5"],
            &["2019.1", "2019.2"],
            &["2018\u{2013}19", "2019\u{2013}20"],
            &["(1)", "(2)"],
            &["18-24", "65+"],
            &["$25,000-$49,999", "$50,000 \u{2013} 74,999"],
            &["25%", "50%"],
        ] {
            assert!(labels(row), "{row:?}");
        }
    }

    #[test]
    fn measurements_do_not_name_columns() {
        for row in [
            &["8.1", "9.2"][..],
            &["1,234", "5,678"],
            &["\u{be}", "1 (1)"],
            &["-5", "12"],
            &["12", "10.5"],
            &["+3", "+4"],
            &["1.8\u{2013}2.6", "2.0\u{2013}2.8"],
            &["1\u{2013}2.6", "2\u{2013}2.8"],
            &["1899.5", "2101.5"],
            &["120195.5", "7.1"],
        ] {
            assert!(!labels(row), "{row:?}");
        }
        assert!(!labels(&[]), "a row without a number names no column");
    }
}
