// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What a value cell of a statistical table looks like: a number with its
//! punctuation, currency sign and unit (`1 100,17`, `–0,5`, `12 %`, `$334`,
//! `12 M€`), or a placeholder for a missing value (`n.d.`, `///`, `–`).

/// Currency signs printed before or after an amount.
const CURRENCY_SIGNS: &[char] = &['$', '€', '£'];
/// Punctuation a number may carry: separators, sign, parentheses, percent.
const NUMBER_PUNCTUATION: &str = ",.%()+-–\u{2212}";
/// Unit words printed after an amount.
const UNIT_TOKENS: &[&str] = &["M€", "Md€", "k€", "M$", "Md$", "bn", "pts"];
/// Cells standing for a missing value (compared lowercase): abbreviations,
/// slashes, an ellipsis, or a lone dash (hyphen, en dash, minus sign).
const PLACEHOLDER_CELLS: &[&str] = &[
    "n.d.", "nd", "n.s.", "ns", "n.c.", "nc", "///", "…", "-", "–", "\u{2212}",
];

fn is_number_token(tok: &str) -> bool {
    tok.trim_matches(CURRENCY_SIGNS)
        .chars()
        .all(|c| c.is_ascii_digit() || NUMBER_PUNCTUATION.contains(c))
}

/// A value cell: an amount with its unit, or a missing-value placeholder.
pub(super) fn is_value(cell: &str) -> bool {
    let t = cell.trim();
    if PLACEHOLDER_CELLS.contains(&t.to_lowercase().as_str()) {
        return true;
    }
    t.chars().any(|c| c.is_ascii_digit())
        && t.split_whitespace().all(|tok| UNIT_TOKENS.contains(&tok) || is_number_token(tok))
}
