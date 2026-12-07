// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Pages whose text fragments are placed by the CTM (`q 1 0 0 1 x y cm BT …
//! 0 0 Td (…) Tj ET Q`) with the line split at kerning pairs. The string walker
//! ends a line at every `ET`, so each fragment became its own line and the
//! reflow joined them with a space: "Reser ve", "reco vered", "commercial A" /
//! "CH", and a table whose every cell sat on its own line. Synthetic fixture:
//! see `cm_fragment_fixture`.

use crate::cm_fragment_fixture::{
    cm_fragment_pdf, page_content, page_with_chart_content, per_line_content, AXIS_TICKS,
};
use crate::cm_directory_fixture::{directory_content, stacked_label_content, DIRECTORY, STACKED_LABEL};
use crate::text_extract::{loses_digit_glyphs, reorders_line_pairs};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

fn markdown(content: &str) -> String {
    convert_pdf_bytes_to_markdown(&cm_fragment_pdf(content), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

#[test]
fn kerning_split_fragments_join_into_words() {
    let md = markdown(&page_content());
    for split in ["Reser ve", "reco vered", "111. 7", "ser vices"] {
        assert!(!md.contains(split), "word split at a kerning fragment {split:?}:\n{md}");
    }
    assert!(
        md.contains("the Reserve Banks recovered 111.7 percent"),
        "fragmented line not rejoined:\n{md}"
    );
    assert!(md.contains("commercial ACH"), "\"A\" / \"CH\" not rejoined:\n{md}");
    assert!(md.contains("services, including"), "second line not rejoined:\n{md}");
}

#[test]
fn kerning_split_fragments_do_not_break_lines() {
    let md = markdown(&page_content());
    assert!(
        !md.lines().any(|l| l.trim() == "CH" || l.trim_end().ends_with("commercial A")),
        "line broken at a fragment boundary:\n{md}"
    );
}

#[test]
fn cm_placed_cells_form_a_table() {
    let md = markdown(&page_content());
    let row = md
        .lines()
        .find(|l| l.contains("Commercial check"))
        .unwrap_or_else(|| panic!("table label not rejoined:\n{md}"));
    assert!(row.starts_with('|'), "cell not in a GFM row: {row:?}\n{md}");
    assert!(row.contains("2,977,825") && row.contains("3,146,474"), "row cells lost: {row:?}");
    assert!(md.contains("Fedwire funds"), "three-way split label not rejoined:\n{md}");
}

/// An ordinary producer that places one text object per line with `cm` is not
/// fragmented and keeps its exact line text.
#[test]
fn per_line_cm_placement_is_unchanged() {
    let md = markdown(&per_line_content());
    assert!(md.contains("In 2024, the Reserve Banks recovered"), "line text lost:\n{md}");
    assert!(md.contains("services, including the related fees."), "line text lost:\n{md}");
}

/// A chart's axis ticks, drawn bottom-up in a form, come out of the string
/// walker as one digit run ("050100150200") while the geometry engine reads
/// them top-down as separate labels. That is the same digits, reordered: the
/// page must keep the geometry output, not fall back to the split-word walker.
#[test]
fn reordered_chart_ticks_do_not_force_the_walker_fallback() {
    let md = markdown(&page_with_chart_content());
    assert!(
        md.contains("the Reserve Banks recovered 111.7 percent"),
        "fell back to the fragment-splitting walker:\n{md}"
    );
    for tick in AXIS_TICKS {
        assert!(md.split_whitespace().any(|w| w == tick), "axis tick {tick:?} lost:\n{md}");
    }
}

/// Digit loss on these pages is judged by digit counts, not digit order.
#[test]
fn digit_glyph_loss_ignores_order_but_not_missing_digits() {
    assert!(!loses_digit_glyphs("050100150200", "200 150 100 50 0"));
    assert!(!loses_digit_glyphs("Q12023 total 2,977,825", "Q1 2023 total 2,977,825"));
    assert!(loses_digit_glyphs("total 2,977,825 and 3,146,474", "total 2,977,825 and"));
    assert!(loses_digit_glyphs("page 50", "page 5"));
}

/// Every non-empty output line with markdown emphasis and heading marks removed.
fn plain_lines(md: &str) -> Vec<String> {
    md.lines()
        .map(|l| l.trim().trim_start_matches('#').replace("**", "").replace('*', "").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// A three-column staff directory written column by column, each entry a name
/// over its title, the names split at kerning pairs. Reading it row by row
/// prints three names and then three titles, so no title follows its own name.
/// Each name must be rejoined and directly followed by its own title.
#[test]
fn cm_fragmented_directory_keeps_each_name_with_its_title() {
    let md = markdown(&directory_content());
    let lines = plain_lines(&md);
    for entry in DIRECTORY.iter().flatten() {
        let name = entry.name_text();
        let at = lines
            .iter()
            .position(|l| l.contains(&name))
            .unwrap_or_else(|| panic!("name {name:?} not rejoined:\n{md}"));
        let next = lines.get(at + 1).map(String::as_str).unwrap_or("");
        assert!(
            lines[at].ends_with(&entry.title_text()) || next.starts_with(&entry.title_text()),
            "{name:?} is not followed by its title {:?} (next line {next:?}):\n{md}",
            entry.title_text()
        );
    }
}

/// Short chart labels stacked one word per line are words, not a fraction:
/// the geometry route must not turn two stacked fragmented lines into LaTeX.
#[test]
fn cm_fragmented_stacked_labels_are_not_a_fraction() {
    let md = markdown(&stacked_label_content());
    assert!(!md.contains("\\frac") && !md.contains('$'), "stacked label became math:\n{md}");
    for word in STACKED_LABEL {
        let word = word.concat();
        assert!(md.contains(&word), "stacked label word {word:?} lost:\n{md}");
    }
    assert!(md.contains("the Reserve Banks recovered 111.7 percent"), "prose not rejoined:\n{md}");
}

/// The string walker (every page when table detection is off, and the
/// fallback of a routed page) must itself rejoin fragments that continue the
/// previous text object's line, and keep a cell-wide gap as a line break.
#[test]
fn walker_rejoins_cm_fragments_on_its_own() {
    let opts = ConversionOptions { detect_tables: false, ..ConversionOptions::default() };
    let md = convert_pdf_bytes_to_markdown(&cm_fragment_pdf(&page_content()), &opts)
        .expect("synthetic pdf must convert")
        .markdown;
    assert!(
        md.lines().any(|l| l.trim() == "Commercial check") && md.lines().any(|l| l.trim() == "2,977,825"),
        "walker joined two table cells:\n{md}"
    );
    assert!(
        md.contains("the Reserve Banks recovered 111.7 percent of the costs of their commercial ACH"),
        "walker left a fragment split:\n{md}"
    );
    assert!(md.contains("services, including the related fees."), "second line not rejoined:\n{md}");
}

/// The column-stack guard: a directory read row-wise splits most name/title
/// pairs; a page that keeps them, or a table page whose few matching lines
/// are only its header, is not rejected.
#[test]
fn line_pair_guard_rejects_only_split_column_stacks() {
    let names = ["Alma Rivera", "Bruno Hayes", "Celia Ortega"];
    let titles = ["Director", "Deputy Director", "Senior Adviser"];
    let mut walker = String::new();
    let mut row_wise = String::new();
    let mut kept = String::new();
    for block in 0..3 {
        for (n, t) in names.iter().zip(titles) {
            walker.push_str(&format!("{n} {block}\n{t}\n"));
            kept.push_str(&format!("**{n} {block}**\n{t}\n"));
        }
        for n in names {
            row_wise.push_str(&format!("**{n} {block}**\n"));
        }
        for t in titles {
            row_wise.push_str(&format!("{t}\n"));
        }
    }
    assert!(reorders_line_pairs(&walker, &row_wise), "row-wise directory not rejected");
    assert!(!reorders_line_pairs(&walker, &kept), "in-order directory rejected");
    let mut table_walker = walker.clone();
    for r in 0..100 {
        table_walker.push_str(&format!("{r},{r}{r}\n"));
    }
    assert!(!reorders_line_pairs(&table_walker, &row_wise), "header-only judgement rejected a table page");
}
