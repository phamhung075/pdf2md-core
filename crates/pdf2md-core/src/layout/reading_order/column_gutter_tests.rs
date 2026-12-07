// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Regression tests: multi-column prose read line by line across the columns.
//!
//! Every fixture is synthetic. Each mirrors one measured geometry of a real
//! government report page (a three-column page that also carries a table, a
//! narrow justified gutter under a large section heading, a page title above
//! a prose column facing a contents list, and a two-column block split into
//! two bands whose gutter *midpoints* differ while their white corridors
//! coincide).

use super::*;
use crate::layout::tables::{render_with_tables, TableHit};
use crate::models::BoundingBox;

/// Body type size of every fixture (pt).
pub(super) const BODY: f64 = 10.0;
/// Advance of one glyph at `BODY` (pt).
pub(super) const GLYPH_W: f64 = 5.0;
/// Natural inter-word gap (pt), ~0.3em.
pub(super) const WORD_GAP: f64 = 3.0;
/// Line pitch of the fixtures (pt).
pub(super) const PITCH: f64 = 12.0;
/// Full-width paragraph lines placed under a column block.
pub(super) const FULL_WIDTH_ROWS: usize = 3;
/// Filler words; all lowercase and unterminated so each column reads as
/// wrapped prose.
pub(super) const FILLER: [&str; 8] = ["lorem", "ipsumab", "do", "sitamet", "cons", "adipisci", "elit", "seddoe"];

pub(super) fn word(text: &str, x: f64, y: f64, size: f64) -> Span {
    let w = text.chars().count() as f64 * GLYPH_W * size / BODY;
    Span {
        text: text.to_string(),
        x,
        y,
        size,
        advance: w,
        word_advance: w,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// A justified prose line from `x0` to exactly `x1`: filler words while they
/// fit at the natural gap, then the tag word, with the slack spread over the
/// gaps (as a justified paragraph line is set).
pub(super) fn justified(tag: &str, x0: f64, x1: f64, y: f64) -> Vec<Span> {
    // The tag closes the line: its fixed width at the line *start* would line
    // up a word gap on every row and hand the projection a fake corridor.
    let mut words: Vec<&str> = Vec::new();
    let width = |ws: &[&str]| {
        ws.iter().map(|w| w.len() as f64 * GLYPH_W).sum::<f64>() + WORD_GAP * (ws.len() as f64 - 1.0)
    };
    // Rotate the filler per line so word gaps do not line up across rows
    // (real prose never forms a straddle-free corridor at its word spaces).
    let rotation = tag.bytes().map(usize::from).sum::<usize>() % FILLER.len();
    for f in FILLER.iter().cycle().skip(rotation) {
        words.push(f);
        words.push(tag);
        let fits = width(&words) <= x1 - x0;
        words.pop();
        if !fits {
            words.pop();
            break;
        }
    }
    words.push(tag);
    let ink: f64 = words.iter().map(|w| w.len() as f64 * GLYPH_W).sum();
    let gap = (x1 - x0 - ink) / (words.len() as f64 - 1.0);
    let mut x = x0;
    words
        .iter()
        .map(|w| {
            let s = word(w, x, y, BODY);
            x += s.advance + gap;
            s
        })
        .collect()
}

/// A ragged (short) line of `words` from `x0` at the natural word gap.
pub(super) fn ragged(words: &[&str], x0: f64, y: f64) -> Vec<Span> {
    let mut x = x0;
    words
        .iter()
        .map(|w| {
            let s = word(w, x, y, BODY);
            x += s.advance + WORD_GAP;
            s
        })
        .collect()
}

pub(super) fn fused(mut left: Vec<Span>, right: Vec<Span>) -> Vec<Span> {
    left.extend(right);
    left
}

pub(super) fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("`{needle}` missing from output:\n{text}"))
}

/// Every `left` tag must be emitted before every `right` tag.
pub(super) fn assert_column_order(text: &str, left: &[String], right: &[String]) {
    let last_left = left.iter().map(|t| pos(text, t)).max().unwrap();
    let first_right = right.iter().map(|t| pos(text, t)).min().unwrap();
    assert!(
        last_left < first_right,
        "left column must be read fully before the right column:\n{text}"
    );
}

pub(super) fn tags(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}q")).collect()
}

/// One fused row of a three-column page of justified prose with 10pt (1em)
/// gutters (no row can seed a single-gutter split).
fn three_col_row(i: usize, y: f64) -> Vec<Span> {
    let mut row = justified(&format!("lft{i}q"), 50.0, 215.0, y);
    row.extend(justified(&format!("mid{i}q"), 225.0, 390.0, y));
    row.extend(justified(&format!("rgt{i}q"), 400.0, 565.0, y));
    row
}

/// A page that renders through the table path (one detected table above) and
/// carries a three-column prose region below it. The table path banded its
/// non-table lines with the two-column detector alone, so the 3+-column
/// projection that the table-free path runs never saw the region and the three
/// columns were read row by row.
#[test]
fn three_columns_beside_a_table_read_column_by_column() {
    let mut lines = vec![vec![word("hdra", 50.0, 800.0, BODY), word("hdrb", 200.0, 800.0, BODY)]];
    let rows = 10;
    for i in 0..rows {
        lines.push(three_col_row(i, 760.0 - i as f64 * PITCH));
    }
    let table = TableHit {
        start: 0,
        end: 0,
        rows: vec![vec!["hdra".to_string(), "hdrb".to_string()]],
        bbox: BoundingBox::new(50.0, 795.0, 220.0, 810.0),
    };
    let md = render_with_tables(&lines, &[table], 792.0, Some(612.0));
    assert_column_order(&md, &tags("lft", rows), &tags("mid", rows));
    assert_column_order(&md, &tags("mid", rows), &tags("rgt", rows));
}

/// Two justified columns with a 9pt (0.9em) gutter under a two-line 20pt
/// section heading whose second line sits inside the left column. The projection accepted the
/// corridor only when it was `0.6em` of the region's *largest* type, so the
/// heading raised the bar to 12pt and the body columns were woven. A
/// full-width paragraph below the block (as on the measured page) keeps the
/// whole-page detectors out of the decision.
#[test]
fn narrow_gutter_under_large_heading_reads_column_by_column() {
    let mut lines = vec![
        vec![word("Collection", 40.0, 724.0, 20.0), word("Activities", 150.0, 724.0, 20.0), word("Penalties", 260.0, 724.0, 20.0)],
        vec![word("and", 40.0, 700.0, 20.0), word("Appeals", 80.0, 700.0, 20.0)],
    ];
    let rows = 8;
    for i in 0..rows {
        let y = 670.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 40.0, 300.0, y),
            justified(&format!("rw{i}q"), 309.0, 570.0, y),
        ));
    }
    for k in 0..FULL_WIDTH_ROWS {
        let y = 560.0 - k as f64 * PITCH;
        // One run per line: a producer that sets a full-width paragraph line
        // as a single `Tj` leaves no word gap for the corridor to slip through.
        let mut run = word(&format!("fw{k}q {}", FILLER.join(" ")), 40.0, y, BODY);
        run.advance = 530.0;
        run.word_advance = 530.0;
        lines.push(vec![run]);
    }
    let text = render_human_order(&lines, 792.0, false, Some(612.0));
    assert_column_order(&text, &tags("lw", rows), &tags("rw", rows));
    assert_column_order(&text, &tags("rw", rows), &tags("fw", FULL_WIDTH_ROWS));
}

/// A page title sits far above a prose column that faces a contents list
/// across a narrow (8pt) gutter; the title shares the list's left edge. A
/// projection region spanning the 180pt of empty page between them read the
/// title as the top of the right column, i.e. *after* the whole left column.
#[test]
fn title_far_above_narrow_columns_stays_first() {
    let mut lines = vec![
        vec![word("Pagetitle", 256.0, 730.0, 20.0)],
        vec![word("Subtitle", 256.0, 705.0, 12.0)],
    ];
    let rows = 7;
    for i in 0..rows {
        let y = 520.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 36.0, 248.0, y),
            justified(&format!("rw{i}q"), 256.0, 470.0, y),
        ));
    }
    let text = render_human_order(&lines, 792.0, false, Some(612.0));
    assert!(pos(&text, "Subtitle") < pos(&text, "lw0q"), "title must lead:\n{text}");
    assert_column_order(&text, &tags("lw", rows), &tags("rw", rows));
}

/// One two-column block recovered as two bands: the upper rows by the
/// projection (justified left lines, 8pt corridor at x 250..258) and the lower
/// rows by the running-gutter pass (short left lines, so their gap midpoint
/// sits ~80pt further left). The bands' white corridors coincide, but their
/// midpoints differ by more than the repair tolerance, so the block was emitted
/// as left-top, right-top, left-bottom, right-bottom.
#[test]
fn column_bands_sharing_a_corridor_merge() {
    let mut lines = Vec::new();
    let top = 7;
    let bottom = 4;
    for i in 0..top {
        let y = 600.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 40.0, 250.0, y),
            justified(&format!("rw{i}q"), 258.0, 470.0, y),
        ));
    }
    for k in 0..bottom {
        let i = top + k;
        let y = 600.0 - i as f64 * PITCH;
        lines.push(fused(
            ragged(&[&format!("lw{i}q"), "sitam", "amet"], 40.0, y),
            justified(&format!("rw{i}q"), 258.0, 470.0, y),
        ));
    }
    let text = render_human_order(&lines, 792.0, false, Some(612.0));
    assert_column_order(&text, &tags("lw", top + bottom), &tags("rw", top + bottom));
}

/// Chart legend rows sit directly above a two-column block, inside the same
/// straddle-free corridor (none of their labels crosses the 9pt gutter). The
/// projection judged the whole run, legend included: the legend labels broke
/// the right column's shared start edge, the run was rejected, and the body
/// columns were woven. The legend is the run's edge, so trimming it recovers
/// the block.
#[test]
fn legend_rows_above_narrow_columns_do_not_block_the_split() {
    let mut lines = Vec::new();
    let legend = 4;
    for k in 0..legend {
        let y = 640.0 - k as f64 * 7.0;
        lines.push(vec![
            word(&format!("Whit{k}x"), 100.0, y, 7.0),
            word(&format!("Blck{k}x"), 330.0, y, 7.0),
            word(&format!("Asin{k}x"), 420.0, y, 7.0),
        ]);
    }
    let rows = 7;
    for i in 0..rows {
        let y = 600.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 40.0, 250.0, y),
            justified(&format!("rw{i}q"), 259.0, 470.0, y),
        ));
    }
    for k in 0..FULL_WIDTH_ROWS {
        let mut run = word(&format!("fw{k}q {}", FILLER.join(" ")), 40.0, 500.0 - k as f64 * PITCH, BODY);
        run.advance = 430.0;
        run.word_advance = 430.0;
        lines.push(vec![run]);
    }
    let text = render_human_order(&lines, 792.0, false, Some(612.0));
    assert_column_order(&text, &tags("lw", rows), &tags("rw", rows));
    assert!(pos(&text, "Whit0x") < pos(&text, "lw0q"), "legend stays above:\n{text}");
}

/// A running header sits 40pt above a two-column block whose rows the
/// running-gutter pass splits. The column band reset the vertical-gap state
/// before its left stream, so the header and the left column's first line were
/// emitted as consecutive lines and the reflow welded them into one sentence
/// ("Financial Stability 19 development suggests ...").
#[test]
fn header_above_column_band_stays_its_own_paragraph() {
    let mut lines = vec![vec![word("Running", 400.0, 740.0, BODY), word("header", 440.0, 740.0, BODY)]];
    let rows = 6;
    for i in 0..rows {
        let y = 700.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 40.0, 250.0, y),
            justified(&format!("rw{i}q"), 300.0, 520.0, y),
        ));
    }
    let md = render_with_tables(&lines, &[], 792.0, Some(612.0));
    assert!(md.contains("header\n\n"), "header must end its own paragraph:\n{md}");
    assert_column_order(&md, &tags("lw", rows), &tags("rw", rows));
}

/// A running header 40pt above the left column is its own reading-order
/// stream. The math renderer joined streams with a bare line break, so the
/// reflow welded the header to the column's first line; it must open a
/// paragraph there, as the plain renderer (whose streams end with their own
/// line break) already does.
#[test]
fn header_stream_above_columns_stays_its_own_paragraph() {
    let mut lines = vec![vec![word("Running", 400.0, 740.0, BODY), word("header", 440.0, 740.0, BODY)]];
    let rows = 6;
    for i in 0..rows {
        let y = 700.0 - i as f64 * PITCH;
        lines.push(fused(
            justified(&format!("lw{i}q"), 40.0, 250.0, y),
            justified(&format!("rw{i}q"), 300.0, 520.0, y),
        ));
    }
    let plain = render_human_order(&lines, 792.0, false, Some(612.0));
    assert!(plain.contains("header\n\n"), "plain renderer:\n{plain}");
    assert_column_order(&plain, &tags("lw", rows), &tags("rw", rows));
    let math = crate::layout::latex_math::render_math(&lines, &[], 792.0, false, Some(612.0));
    assert!(math.contains("header\n\n"), "math renderer:\n{math}");
}
