// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Row consolidation of flagged values and parenthetical lines. Synthetic.

use super::*;

fn sp(text: &str, y: f64) -> Span {
    Span {
        text: text.to_string(),
        x: 10.0,
        y,
        size: 8.0,
        advance: 4.0,
        word_advance: 4.0,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Consolidate `rows`, one visual line each, `pitch` apart.
fn consolidate(rows: &[&[&str]], pitch: f64) -> Vec<Vec<String>> {
    let lines: Vec<Vec<Span>> = rows.iter().enumerate().map(|(i, r)| vec![sp(r[0], 400.0 - pitch * i as f64)]).collect();
    let info: Vec<RowInfo> =
        lines.iter().map(|_| RowInfo { words: Vec::new(), starts: Vec::new(), ends: Vec::new(), size: 8.0 }).collect();
    let win_rows: Vec<usize> = (0..rows.len()).collect();
    let rows: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
    consolidate_table_rows(rows, &win_rows, &lines, &info, &[], false)
}

/// INSEE TEF 2020 p12 and p28: a value flagged with a status letter
/// ("(p) 18,1" provisional, "(r) 72,0" revised) in a row that starts its own
/// stub is that row's value, not a parenthetical line continuing the row
/// above: France, Grèce and 1968 stay rows of their own.
#[test]
fn flagged_values_keep_their_rows() {
    let out = consolidate(
        &[
            &["Pays", "Âge", "Part"],
            &["Finlande", "16,2", "21,4"],
            &["France", "(p) 18,1", "(p) 19,7"],
            &["Grèce", "14,4", "21,8"],
            &["1968", "67,8", "(r) 72,0"],
            &["1978", "(sd) 40,9", "56,1"],
        ],
        9.0,
    );
    let stubs: Vec<&str> = out.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(stubs, ["Pays", "Finlande", "France", "Grèce", "1968", "1978"], "{out:?}");
}

/// A parenthetical line under a row (a unit or a qualifier, a status flag
/// with no value of its own, a lettered sub-item that reads as words, or a
/// non-letter parenthesis before a figure) still continues it, also when it
/// opens its own stub cell.
#[test]
fn parenthetical_line_continues_its_row() {
    let out = consolidate(
        &[
            &["Poste", "Montant"],
            &["Recettes", "1 250"],
            &["(en millions)", ""],
            &["Dépenses", "980"],
            &["(r)", ""],
            &["Solde", "270"],
            &["(b) 15 ans et plus", ""],
            &["Part", "12,5"],
            &["(%) 12,5", ""],
        ],
        9.0,
    );
    let stubs: Vec<&str> = out.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(
        stubs,
        ["Poste", "Recettes<br>(en millions)", "Dépenses<br>(r)", "Solde<br>(b) 15 ans et plus", "Part<br>(%) 12,5"],
        "{out:?}"
    );
}
