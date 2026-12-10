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

/// Consolidate `rows`, one visual line each, at baselines `ys`.
fn consolidate_at(rows: &[&[&str]], ys: &[f64]) -> Vec<Vec<String>> {
    let lines: Vec<Vec<Span>> = rows.iter().zip(ys).map(|(r, &y)| vec![sp(r[0], y)]).collect();
    let info: Vec<RowInfo> =
        lines.iter().map(|_| RowInfo { words: Vec::new(), starts: Vec::new(), ends: Vec::new(), size: 8.0 }).collect();
    let win_rows: Vec<usize> = (0..rows.len()).collect();
    let rows: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
    consolidate_table_rows(rows, &win_rows, &lines, &info, &[], false)
}

/// UNCTAD WIR 2024 annex table 1: a label wrapped over two lines set closer
/// than the row pitch ("Democratic Republic" / "of the Congo"), its values
/// on a line between them, read as two lines that split the values (the
/// outflows on the first, the inflows on the second) and strand a footnote
/// letter over its value. They are one record: the values come together and
/// the letter marks its value.
#[test]
fn wrapped_label_with_split_values_is_one_record() {
    let out = consolidate_at(
        &[
            &["Burundi", "7", "30", ".."],
            &["Democratic Republic", "", "c", "209"],
            &["of the Congo", "1 617", "1 635", ""],
            &["Gabon", "1 379", "1 151", "-63"],
        ],
        &[400.0, 390.0, 384.0, 374.0],
    );
    assert_eq!(out.len(), 3, "{out:?}");
    assert_eq!(out[1], vec!["Democratic Republic<br>of the Congo", "1 617", "1 635^c", "209"]);
}

/// Two full rows a row pitch apart, or closer rows whose values share a
/// column, stay separate records.
#[test]
fn close_rows_sharing_a_value_column_stay_apart() {
    let rows: &[&[&str]] = &[&["Burundi", "7", "30", ".."], &["Cameroon", "765", "", "108"], &["Chad", "", "558", ""], &["Gabon", "1 379", "1 151", "-63"]];
    assert_eq!(consolidate_at(rows, &[400.0, 390.0, 380.0, 370.0]).len(), 4, "a row pitch apart");
    let shared: &[&[&str]] = &[&["Burundi", "7", "30", ".."], &["Cameroon", "765", "", "108"], &["Chad", "461", "558", ""], &["Gabon", "1 379", "1 151", "-63"]];
    assert_eq!(consolidate_at(shared, &[400.0, 390.0, 384.0, 374.0]).len(), 4, "a shared value column");
}

/// A line holding only no-data marks ("..") holds values too: the wrapped
/// "United Republic of" / "Tanzania" is one record.
#[test]
fn no_data_marks_are_split_values() {
    let out = consolidate_at(
        &[
            &["Uganda", "1 055", "2 886", "0.4"],
            &["United Republic of", "", "c", ".."],
            &["Tanzania", "972", "1 339", ""],
            &["Zambia", "408", "108", "45"],
        ],
        &[400.0, 390.0, 384.0, 374.0],
    );
    assert_eq!(out[1], vec!["United Republic of<br>Tanzania", "972", "1 339^c", ".."], "{out:?}");
}

/// Both lines must hold values: a label-only line set close under a row
/// ("Memorandum") is no second half of it.
#[test]
fn close_label_line_without_values_is_not_a_split_record() {
    let out = consolidate_at(
        &[&["Fiji", "471", "91", "-4"], &["Memorandum", "", "", ""], &["Tonga", "23", "24", "1"]],
        &[400.0, 394.0, 384.0],
    );
    assert_eq!(out[0][0], "Fiji", "{out:?}");
}

/// Only a split record's stranded letter marks a value: a one-letter cell
/// continued by another line keeps its line break, and a one-letter label
/// is a label, too short to open a split record: its line stays a row.
#[test]
fn one_letter_cells_outside_a_split_record_stay_text() {
    let out = consolidate_at(
        &[&["Poste", "Marque", "Statut"], &["Contrat", "x", "Oui"], &["", "suite", ""], &["Bail", "y", "Non"]],
        &[410.0, 400.0, 394.0, 384.0],
    );
    assert_eq!(out[1][1], "x<br>suite", "{out:?}");
    let out = consolidate_at(&[&["Fiji", "471", "91"], &["a", "", "1"], &["suite", "2", ""], &["Tonga", "23", "24"]], &[400.0, 390.0, 384.0, 374.0]);
    assert_eq!(out.len(), 4, "{out:?}");
    assert_eq!(out[1][0], "a", "{out:?}");
}

/// The first line may hold no value but the stranded letter, every value
/// set on the second: still one record, the letter on its value.
#[test]
fn stranded_letter_alone_on_the_first_line_joins_its_values() {
    let out = consolidate_at(
        &[&["Saint Lucia", "58", "94", "-19"], &["Saint Vincent and the", "b", "", ""], &["Grenadines", "28", "58", "15"], &["Tonga", "23", "24", "1"]],
        &[400.0, 390.0, 384.0, 374.0],
    );
    assert_eq!(out[1], vec!["Saint Vincent and the<br>Grenadines", "28^b", "58", "15"], "{out:?}");
}

/// Only a text label opens a split record. UNCTAD WIR 2024 p69 (a chart's
/// value labels): two close lines that start with figures ("50", "41") and
/// fill complementary columns are two rows, not one wrapped label; neither
/// joins a text-labelled line beside it.
#[test]
fn figure_first_lines_are_no_split_record() {
    let ys = [400.0, 390.0, 384.0, 374.0];
    let both = consolidate_at(&[&["Fiji", "471", "91", "-4"], &["50", "37", "", ""], &["41", "", "18", "40"], &["Tonga", "23", "24", "1"]], &ys);
    assert_eq!(both.len(), 4, "two figure-first lines: {both:?}");
    let first = consolidate_at(&[&["Fiji", "471", "91", "-4"], &["50", "37", "", ""], &["Samoa", "", "18", "40"], &["Tonga", "23", "24", "1"]], &ys);
    assert_eq!(first.len(), 4, "a figure-first open line: {first:?}");
    let second = consolidate_at(&[&["Fiji", "471", "91", "-4"], &["Samoa", "37", "", ""], &["41", "", "18", "40"], &["Tonga", "23", "24", "1"]], &ys);
    assert_eq!(second.len(), 4, "a figure-first second line: {second:?}");
}

/// A stranded letter whose column stays empty on the second line has no
/// value to mark: it stays the letter, never a bare "^b".
#[test]
fn stranded_letter_over_an_empty_column_stays_the_letter() {
    let out = consolidate_at(
        &[&["Saint Lucia", "58", "94", "-19"], &["Saint Vincent and the", "b", "", ""], &["Grenadines", "", "58", "15"], &["Tonga", "23", "24", "1"]],
        &[400.0, 390.0, 384.0, 374.0],
    );
    assert_eq!(out[1], vec!["Saint Vincent and the<br>Grenadines", "b", "58", "15"], "{out:?}");
}
