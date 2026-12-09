// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Pages whose every fragment is its own clipped text object placed by an
//! absolute `Td`. The string walker breaks the line at the `Td` of every text
//! object that follows a fragment ending in a space, so a caption came out as
//! `Figure` / `1.1. …`, a note as `Note:` / `In Panel A …`, and a
//! table-of-contents page number on a line of its own. Synthetic fixture: see
//! `td_fragment_fixture`.

use crate::cm_fragment_fixture::cm_fragment_pdf;
use crate::td_fragment_fixture::{
    inline_content, table_row_content, toc_content, toc_with_intruders_content, two_cell_content, COUNT_ROWS,
    SHORT_RISING_ROWS, VALUE_ROWS,
};
use crate::td_fragment_fixture::{restored_rows_then_pair_content, SCORE_ROWS, TWO_LISTS, ZERO_ROWS,
};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

fn markdown(content: &str, detect_tables: bool) -> String {
    let opts = ConversionOptions { detect_tables, ..ConversionOptions::default() };
    convert_pdf_bytes_to_markdown(&cm_fragment_pdf(content), &opts)
        .expect("synthetic pdf must convert")
        .markdown
}

fn lines(md: &str) -> Vec<String> {
    md.lines().map(|l| l.trim().replace("**", "").trim_start_matches('#').trim().to_string()).collect()
}

fn has_line(md: &str, want: &str) -> bool {
    lines(md).iter().any(|l| l == want)
}

#[test]
fn lone_space_fragment_keeps_caption_label_on_its_line() {
    for detect_tables in [true, false] {
        let md = markdown(&inline_content(), detect_tables);
        assert!(!has_line(&md, "Figure"), "lone caption label (tables={detect_tables}):\n{md}");
        assert!(
            has_line(&md, "Figure 1.1. Global growth has been stable"),
            "caption not on one line (tables={detect_tables}):\n{md}"
        );
    }
}

#[test]
fn trailing_space_fragment_continues_the_line() {
    for detect_tables in [true, false] {
        let md = markdown(&inline_content(), detect_tables);
        assert!(
            md.contains("consumer demand remains soft and the correction continues. Domestic demand held."),
            "prose split at a fragment boundary (tables={detect_tables}):\n{md}"
        );
        assert!(!has_line(&md, "Note:"), "lone note label (tables={detect_tables}):\n{md}");
        assert!(md.contains("Note: In Panel A, annual growth is shown."), "note split:\n{md}");
    }
}

#[test]
fn toc_page_number_stays_on_its_entry_line() {
    for detect_tables in [true, false] {
        let md = markdown(&toc_content(), detect_tables);
        for want in [
            "Foreword 3",
            "Figure 1.13. Still-high shipping costs 25",
            "Figure 1.14. Financial conditions remain accommodative 27",
        ] {
            assert!(has_line(&md, want), "TOC entry split (tables={detect_tables}) {want:?}:\n{md}");
        }
    }
}

/// A wide gap still separates table cells: a number cell followed by another
/// cell on the same baseline is not a page number, nor are words, a number
/// after a label ending in a number, or a five-digit value.
#[test]
fn wide_gap_cells_keep_their_line_breaks() {
    let md = markdown(&table_row_content(), false);
    assert!(!md.contains("Service 2024"), "table cell welded to its label:\n{md}");
    assert!(md.contains("2024") && md.contains("2023"), "cells lost:\n{md}");
    for (label, value) in VALUE_ROWS {
        assert!(!md.contains(&format!("{label} {value}")), "value cell welded to {label:?}:\n{md}");
    }
}

/// Only a page-number sequence joins: rows that fit it but read as table
/// cells (label ending in a number, no letters, a cell after the number even
/// past a narrow space fragment, three cells, five digits) keep their breaks,
/// while the entries around them, a repeated page number included, join.
#[test]
fn toc_page_joins_entries_but_not_cell_rows() {
    let md = markdown(&toc_with_intruders_content(), false);
    for want in ["Foreword 3", "Executive summary 5", "Summary table 5", "Annex 15"] {
        assert!(has_line(&md, want), "TOC entry split {want:?}:\n{md}");
    }
    for welded in ["Growth in 2024 7", "%% 9", "Delta 11", "Service 2024", "Employees 12345"] {
        assert!(!md.contains(welded), "cell row joined {welded:?}:\n{md}");
    }
}

/// Small numbers in a right-hand column are no page numbers unless at least
/// a few of them rise down the page: a count table and a pair of rows keep
/// their label and value on separate lines.
#[test]
fn two_cell_rows_without_toc_sequence_keep_their_breaks() {
    for rows in [&COUNT_ROWS[..], &SHORT_RISING_ROWS[..]] {
        let md = markdown(&two_cell_content(rows), false);
        for (label, value) in rows {
            assert!(md.contains(label) && md.contains(value), "cell lost:\n{md}");
            assert!(!md.contains(&format!("{label} {value}")), "value cell joined to {label:?}:\n{md}");
        }
    }
}

/// A page that lists figures, then tables numbered from a lower page again,
/// still reads as a table of contents: every entry keeps its page number,
/// those of the short second list too.
#[test]
fn toc_page_with_restarting_lists_joins_every_entry() {
    let md = markdown(&two_cell_content(&TWO_LISTS), false);
    for (entry, page) in TWO_LISTS {
        assert!(has_line(&md, &format!("{entry} {page}")), "TOC entry split {entry:?}:\n{md}");
    }
}

/// Neither a zero column nor rows put back as table rows make a page-number
/// sequence for a two-cell row.
#[test]
fn zero_values_and_restored_rows_make_no_toc() {
    let md = markdown(&two_cell_content(&ZERO_ROWS), false);
    assert!(!md.contains("n/a 0"), "zero value joined:\n{md}");
    let md = markdown(&restored_rows_then_pair_content(), false);
    for welded in ["Service 1", "Retail 2", "Industry 3", "Notes 4"] {
        assert!(!md.contains(welded), "cell row joined {welded:?}:\n{md}");
    }
}

/// A value column that falls back more often than once in four steps is no
/// table of contents, however many of its steps rise.
#[test]
fn often_falling_value_column_keeps_its_breaks() {
    let md = markdown(&two_cell_content(&SCORE_ROWS), false);
    for (label, value) in SCORE_ROWS {
        assert!(!md.contains(&format!("{label} {value}")), "value cell joined to {label:?}:\n{md}");
    }
}
