//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic *table of contents* in the style of central-bank reports: a small
//! folio top right, a large `Contents` heading, then entries, each a title
//! (a 12 pt bold part, or a 10 pt regular section indented under it), a 10 pt
//! dot leader drawn as one run with letter-spacing (`Tc`), and a page number
//! right-aligned at the margin. The `Tc` spreads the dots so far that the
//! leader's bare glyph advance ends several em before the number, while its
//! tracked advance ends right at it. All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::regression_tests_leader_grid::stat_pages_pdf;
use crate::glyph_data::{HELVETICA_BOLD_WIDTHS, HELVETICA_WIDTHS};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

/// Font size of a section title, every leader and every page number.
const SIZE: f64 = 10.0;
/// Font size of a part title.
const PART_SIZE: f64 = 12.0;
/// Left margin of a part title.
const LEFT: f64 = 90.0;
/// Extra indent of a section title.
const INDENT: f64 = 18.0;
/// Right edge the page numbers are aligned to.
const RIGHT: f64 = 521.5;
/// Baseline of the first entry.
const TOP_Y: f64 = 640.0;
/// Baseline pitch before a part, after a part, and between sections.
const PART_PITCH: f64 = 30.0;
const AFTER_PART_PITCH: f64 = 16.0;
const SECTION_PITCH: f64 = 14.0;
/// Letter-spacing of the leader run, in points per glyph.
const LEADER_TC: f64 = 1.5;
/// Helvetica advance of `.` and of a space, in points at [`SIZE`].
const DOT_W: f64 = 2.78;
/// Whitespace left between the leader's tracked end and the number.
const TRACKED_GAP: f64 = 0.5;
/// Minimum room between a title's end and its leader.
const TITLE_PAD: f64 = 3.0;

/// One TOC entry: part (else section)?, title, page number, bold number?
type Entry<'a> = (bool, &'a str, &'a str, bool);

/// Exact Helvetica (or Helvetica-Bold) advance of `s` at `size`.
fn width(s: &str, bold: bool, size: f64) -> f64 {
    let table = if bold { &HELVETICA_BOLD_WIDTHS } else { &HELVETICA_WIDTHS };
    s.bytes().map(|b| table[b as usize]).sum::<f64>() * size / 1000.0
}

fn op(font: &str, size: f64, x: f64, y: f64, s: &str) -> String {
    format!("BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", pdf_string(s))
}

/// The leader run (`. . . .`, odd length so it ends on a dot) that fills the
/// room after `title_end` and whose *tracked* advance ends [`TRACKED_GAP`]
/// before `num_x`. Returns `(x, text)`.
fn leader(title_end: f64, num_x: f64, tc: f64) -> (f64, String) {
    let per = DOT_W + tc;
    let mut n = ((num_x - TRACKED_GAP - title_end - TITLE_PAD) / per).floor() as usize;
    if n % 2 == 0 {
        n -= 1;
    }
    let text: String = (0..n).map(|i| if i % 2 == 0 { '.' } else { ' ' }).collect();
    (num_x - TRACKED_GAP - n as f64 * per, text)
}

fn toc_page(entries: &[Entry]) -> String {
    toc_page_with(entries, &[])
}

/// [`toc_page`] with the entries titled in `untracked` drawing their leader
/// without letter-spacing, the dots filling the room up to the number.
fn toc_page_with(entries: &[Entry], untracked: &[&str]) -> String {
    let mut c = op("F1", 8.0, 540.0, 750.0, "iii");
    c.push_str(&op("F1", 24.0, LEFT, 690.0, "Contents"));
    let mut y = TOP_Y;
    let mut prev_part = None;
    for (part, title, num, num_bold) in entries {
        y -= match (prev_part, part) {
            (None, _) => 0.0,
            (_, true) => PART_PITCH,
            (Some(true), false) => AFTER_PART_PITCH,
            (Some(false), false) => SECTION_PITCH,
        };
        prev_part = Some(*part);
        let (font, size, x) = if *part { ("F2", PART_SIZE, LEFT) } else { ("F1", SIZE, LEFT + INDENT) };
        c.push_str(&op(font, size, x, y, title));
        let num_x = RIGHT - width(num, *num_bold, SIZE);
        let tc = if untracked.contains(title) { 0.0 } else { LEADER_TC };
        let (lx, dots) = leader(x + width(title, *part, size), num_x, tc);
        c.push_str(&format!("BT /F1 {SIZE} Tf {tc} Tc 1 0 0 1 {lx:.2} {y:.2} Tm ({dots}) Tj 0 Tc ET\n"));
        c.push_str(&op(if *num_bold { "F2" } else { "F1" }, SIZE, num_x, y, num));
    }
    c
}

fn convert(content: String) -> String {
    let bytes = stat_pages_pdf(&[content]);
    convert_pdf_bytes_to_markdown(&bytes, &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

/// The output line carrying `title`.
fn line_of<'a>(md: &'a str, title: &str) -> &'a str {
    md.lines().find(|l| l.contains(title)).unwrap_or_else(|| panic!("{title} lost:\n{md}"))
}

/// Every entry's page number ends its own title's line.
fn assert_numbers_on_entry_lines(entries: &[Entry]) {
    let md = convert(toc_page(entries));
    for (_, title, num, _) in entries {
        let line = line_of(&md, title);
        let tail = line.trim_end().trim_end_matches('*');
        assert!(tail.ends_with(num), "page number {num} detached from {title}:\n{md}");
    }
}

#[test]
fn toc_arabic_page_number_stays_on_its_entry_line() {
    assert_numbers_on_entry_lines(&[
        (true, "Summary", "1", false),
        (false, "Recent Developments", "1", false),
        (true, "Financial Conditions", "12", false),
        (false, "Labor Markets", "27", false),
        (true, "Source Notes", "65", false),
    ]);
}

#[test]
fn toc_roman_page_number_stays_on_its_entry_line() {
    assert_numbers_on_entry_lines(&[
        (true, "Statement on Goals", "v", false),
        (true, "Abbreviations", "vii", false),
        (true, "Foreword", "IX", false),
        (true, "Summary", "1", false),
    ]);
}

#[test]
fn toc_bold_page_number_stays_on_its_entry_line() {
    assert_numbers_on_entry_lines(&[
        (true, "Asset Valuations", "5", true),
        (true, "Funding Risks", "37", true),
        (true, "Revisions", "59", true),
    ]);
}

/// No output line carrying `titles[i]` also carries another of `titles`.
fn assert_not_wrap_joined(md: &str, titles: &[&str]) {
    for title in titles {
        let line = line_of(md, title);
        let others = titles.iter().filter(|t| *t != title && line.contains(*t)).count();
        assert_eq!(others, 0, "{title} wrap-joined with another entry:\n{md}");
    }
}

/// Consecutive sections set flush at one indent, each filling the measure to
/// its page number, are separate entries: a spaced leader (`. . .`) and its
/// number veto the wrap join exactly as a solid leader (`....`) does.
#[test]
fn toc_entries_with_spaced_leaders_are_not_wrap_joined() {
    let entries: [Entry; 4] = [
        (true, "Summary", "1", false),
        (false, "Recent Developments", "1", false),
        (false, "Policy Outlook", "3", false),
        (false, "Special Topics", "3", false),
    ];
    let md = convert(toc_page(&entries));
    assert_not_wrap_joined(&md, &entries.map(|e| e.1));
}

/// A longer contents page whose page numbers the column detection still
/// takes for a column of their own (it splits at the leader's bare end): the
/// titles, now ending on a bare spaced leader, are still never wrap-joined.
#[test]
fn toc_lines_ending_on_a_spaced_leader_are_not_wrap_joined() {
    let entries: [Entry; 7] = [
        (true, "Summary", "1", false),
        (false, "Recent Developments", "1", false),
        (false, "Policy Outlook", "3", false),
        (false, "Special Topics", "3", false),
        (true, "Recent Conditions", "5", false),
        (false, "Domestic Developments", "5", false),
        (false, "Financial Developments", "27", false),
    ];
    let md = convert(toc_page(&entries));
    assert_not_wrap_joined(&md, &entries.map(|e| e.1));
}

/// The kept number reads as its own word after the leader (`. . . 5`), not
/// glued to the last dot, even though the leader's tracked advance reaches it.
#[test]
fn toc_page_number_is_spaced_from_its_leader() {
    let md = convert(toc_page(&[
        (true, "Summary", "1", false),
        (false, "Policy Outlook", "40", false),
        (true, "Source Notes", "65", false),
    ]));
    for (title, num) in [("Summary", "1"), ("Policy Outlook", "40"), ("Source Notes", "65")] {
        let line = line_of(&md, title);
        assert!(line.trim_end().ends_with(&format!(". {num}")), "{num} glued to its leader:\n{md}");
    }
}

/// A contents page of parts (one drawing its leader untracked, so the dots
/// themselves reach the number) under a long note at the foot: the kept
/// numbers must not be pulled out of their entries as a column of their own.
/// The column detection keeps measuring each row's pieces split at the bare
/// leader gap; were the leader exception applied there too, the note's end
/// would become the best gutter and cut every number off.
#[test]
fn report_contents_page_keeps_numbers_in_their_entries() {
    let entries: [Entry; 10] = [
        (true, "Purpose and Framework", "v", false),
        (true, "Overview", "1", false),
        (true, "1 Asset Valuations", "5", false),
        (true, "2 Borrowing by Businesses and Households", "15", false),
        (true, "3 Leverage in the Financial Sector", "25", false),
        (true, "4 Funding Risks", "37", false),
        (true, "5 Near-Term Risks", "45", false),
        (false, "Box 5.1. Survey of Salient Risks to Placeholder Stability", "47", false),
        (true, "Appendix: Figure Notes", "49", false),
        (true, "Revisions", "59", false),
    ];
    let mut c = toc_page_with(&entries, &["Overview"]);
    c.push_str(&op("F1", 8.0, LEFT, 72.0, "Note: This placeholder report generally reflects the information that was available as of the fourth of November."));
    let md = convert(c);
    for (_, title, num, _) in entries {
        let line = line_of(&md, title);
        assert!(line.trim_end().ends_with(&format!(" {num}")), "page number {num} pulled out of {title}:\n{md}");
    }
}

/// Plain (untracked) leader row: `label . . . .` then values set a wide gap
/// apart, at `x` positions.
fn leader_row(label: &str, values: &[(f64, &str)]) -> String {
    let mut c = op("F1", SIZE, LEFT, TOP_Y, label);
    let lx = LEFT + width(label, false, SIZE) + TITLE_PAD;
    c.push_str(&op("F1", SIZE, lx, TOP_Y, ". . . . . . . . . ."));
    for (x, v) in values {
        c.push_str(&op("F1", SIZE, *x, TOP_Y, v));
    }
    c
}

/// A leader followed by *two* value columns is a statistical row, not a TOC
/// entry: the row splits exactly as before.
#[test]
fn leader_row_with_two_values_still_splits() {
    let md = convert(leader_row("Placeholder total", &[(420.0, "5"), (500.0, "7")]));
    assert!(
        !md.lines().any(|l| l.contains("Placeholder total") && l.contains('5')),
        "first value column welded onto the leader label:\n{md}"
    );
}

/// A measured value (decimal, thousands separator) after a leader is not a
/// page number.
#[test]
fn leader_row_with_measured_value_still_splits() {
    let md = convert(leader_row("Placeholder total", &[(480.0, "1,234.5")]));
    assert!(
        !md.lines().any(|l| l.contains("Placeholder total") && l.contains("1,234.5")),
        "measured value welded onto the leader label:\n{md}"
    );
}

/// A sentence that merely ends with a full stop carries no leader: a number
/// far to its right stays a separate element.
#[test]
fn sentence_full_stop_is_not_a_leader() {
    let page = [op("F1", SIZE, LEFT, TOP_Y, "Placeholder line ends here."), op("F1", SIZE, 510.0, TOP_Y, "12")].concat();
    let md = convert(page);
    assert!(
        !md.lines().any(|l| l.contains("ends here.") && l.contains("12")),
        "number welded onto a sentence without a leader:\n{md}"
    );
}

/// Prose whose full-measure line ends a sentence on a spaced four-dot
/// ellipsis (`. . . .`, the legal and academic omission mark) is not a TOC
/// leader: the paragraph still joins the next wrapped line.
#[test]
fn prose_ending_on_a_spaced_ellipsis_still_wrap_joins() {
    let lines = [
        "The statute provides that the placeholder authority may act when necessary and",
        "the agency shall consider every relevant factor in the whole review . . . .",
        "moreover the court held that the placeholder provision applies to all of the",
        "parties named in the original complaint and to their successors in interest.",
    ];
    let page: String =
        lines.iter().enumerate().map(|(i, l)| op("F1", SIZE, 72.0, 700.0 - (SIZE + 2.0) * i as f64, l)).collect();
    let md = convert(page);
    assert!(md.contains("review . . . . moreover"), "paragraph broken after an ellipsis:\n{md}");
}
