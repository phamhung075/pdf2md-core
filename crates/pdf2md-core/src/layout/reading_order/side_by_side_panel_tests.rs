// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Figure panels side by side, on hand-built (synthetic) lines: each chart
//! has already left the lines for one placeholder line (`split_charts`), so
//! a panel is its title lines over one placeholder. The two panels' titles
//! sit on shared baselines (mirrored layouts), which alone reads as a wide
//! table's header; the panels must still be read one after the other.

use super::*;

const SIZE: f64 = 9.0;
const PAGE_HEIGHT: f64 = 792.0;
/// Advance per character of the synthetic runs.
const CHAR_W: f64 = 4.4;
/// Left edges of the two panels' charts and titles.
const LEFT_X: f64 = 90.0;
const RIGHT_X: f64 = 317.0;
const TITLE_INSET: f64 = 6.0;
/// Right edge of a left chart that stays clear of the right panel.
const LEFT_X1: f64 = 290.0;
const RIGHT_X1: f64 = 517.0;
const TITLE_TOP: f64 = 690.0;
const TITLE_PITCH: f64 = 10.0;
const LEADING: f64 = 12.0;
const PROSE: &str = "amber basalt cobalt dolomite and emerald";

fn run(text: &str, x: f64, y: f64) -> Span {
    let advance = text.chars().count() as f64 * CHAR_W;
    Span {
        text: text.to_string(),
        x,
        y,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: true,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn tag(k: usize) -> String {
    format!("\u{E000}chart{}\u{E000}", (b'a' + k as u8) as char)
}

/// Chart `k` drawn over `x0..x1`, `y0..y1`, and its placeholder line at `y`.
fn chart(k: usize, (x0, x1): (f64, f64), (y0, y1): (f64, f64), y: f64) -> (ChartBlock, Vec<Span>) {
    let c = ChartBlock { placeholder: tag(k), lines: Vec::new(), x0, y0, x1, y1 };
    let line = vec![Span { is_bold: false, size: 8.0, ..run(&tag(k), x0, y) }];
    (c, line)
}

/// One title line holding a run on each side (either may be empty).
fn titles(left: &str, right: &str, y: f64, right_y: f64) -> Vec<Span> {
    let mut l = Vec::new();
    if !left.is_empty() {
        l.push(run(left, LEFT_X + TITLE_INSET, y));
    }
    if !right.is_empty() {
        l.push(run(right, RIGHT_X + TITLE_INSET, right_y));
    }
    l
}

fn has(rows: &[Vec<Span>], text: &str) -> bool {
    rows.iter().flatten().any(|s| s.text == text)
}

/// The split halves, in reading order (full-width regions dropped).
fn splits(regions: Option<Vec<PageRegion>>) -> Vec<Halves> {
    regions
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| match r {
            PageRegion::Split { left, right } => Some((left, right)),
            PageRegion::Full(_) => None,
        })
        .collect()
}

const L1: &str = "Figure 2. Net fair value gains (losses) on";
const L2: &str = "investment securities";
const R1: &str = "Figure 3. Liquid assets as a share of total";
const R2: &str = "assets";

/// Two panels, each a two-line title over its chart; the charts end at
/// different heights, so their placeholders sit on lines of their own.
fn two_panels(left_x1: f64) -> (Vec<Vec<Span>>, Vec<ChartBlock>) {
    let (a, pa) = chart(0, (LEFT_X, left_x1), (420.0, 660.0), 537.0);
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (380.0, 660.0), 466.0);
    let lines = vec![
        titles(L1, R1, TITLE_TOP, TITLE_TOP),
        titles(L2, R2, TITLE_TOP - TITLE_PITCH, TITLE_TOP - TITLE_PITCH),
        pa,
        pb,
    ];
    (lines, vec![a, b])
}

#[test]
fn panels_with_titles_on_shared_baselines_are_read_one_after_the_other() {
    let (lines, charts) = two_panels(LEFT_X1);
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &charts));
    assert_eq!(split.len(), 1, "the two panels were not split");
    let (left, right) = &split[0];
    assert!(has(left, L1) && has(left, L2) && has(left, &tag(0)), "left panel incomplete: {left:?}");
    assert!(has(right, R1) && has(right, R2) && has(right, &tag(1)), "right panel incomplete: {right:?}");
}

#[test]
fn panels_with_one_line_titles_are_split() {
    // Each panel holds two lines only (its title and its chart).
    const LT: &str = "Figure 6. Loan delinquency rates";
    const RT: &str = "Figure 7. Office loan delinquency rates";
    let (a, pa) = chart(0, (LEFT_X, LEFT_X1), (420.0, 670.0), 550.0);
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (400.0, 670.0), 500.0);
    let lines = vec![titles(LT, RT, TITLE_TOP, TITLE_TOP), pa, pb];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b]));
    assert_eq!(split.len(), 1, "the two panels were not split");
    assert!(has(&split[0].0, LT) && has(&split[0].1, RT));
}

#[test]
fn panel_beside_a_prose_column_is_read_after_it() {
    const TITLE: &str = "Figure 1. Share of well-capitalized banks";
    let mut lines: Vec<Vec<Span>> = (0..12)
        .map(|k| vec![Span { is_bold: false, ..run(PROSE, LEFT_X, TITLE_TOP - LEADING * k as f64) }])
        .collect();
    lines[0].push(run(TITLE, RIGHT_X + TITLE_INSET, TITLE_TOP));
    let (c, p) = chart(0, (RIGHT_X, RIGHT_X1), (520.0, 680.0), 560.0 - LEADING / 2.0);
    lines.insert(11, p);
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[c]));
    assert_eq!(split.len(), 1, "the panel was not split from the prose");
    let (left, right) = &split[0];
    assert!(!has(left, TITLE) && has(right, TITLE) && has(right, &tag(0)), "panel not read as a unit: {right:?}");
    assert_eq!(left.len(), 12, "the prose column lost lines to the panel");
}

#[test]
fn chart_with_a_text_column_of_its_own_is_no_panel() {
    // Left: a column of short labels (no prose) above a chart; right: a
    // panel. The left side is a text column, not a figure panel: the band
    // is not split on the panels' account.
    let mut lines: Vec<Vec<Span>> =
        (0..8).map(|k| vec![Span { is_bold: false, ..run("Amber label", LEFT_X, TITLE_TOP - LEADING * k as f64) }]).collect();
    lines[0].push(run("Figure 9. Receipts by quarter", RIGHT_X + TITLE_INSET, TITLE_TOP));
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (420.0, 680.0), 520.0);
    let (a, pa) = chart(0, (LEFT_X, LEFT_X1), (380.0, 560.0), 470.0);
    lines.push(pb);
    lines.push(pa);
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b]));
    assert!(split.is_empty(), "a text column beside a panel was split as a panel: {split:?}");
}

#[test]
fn overlapping_chart_regions_are_no_panels() {
    // The top-left chart region was grown across the gutter over the
    // top-right chart: which side its text belongs to is unknown, so the
    // band is not split on the panels' account.
    let (wide, pw) = chart(0, (LEFT_X, 376.0), (520.0, 660.0), 600.0);
    let (right, pr) = chart(1, (RIGHT_X, RIGHT_X1), (530.0, 660.0), 590.0);
    let (low, pl) = chart(2, (LEFT_X, LEFT_X1), (300.0, 480.0), 380.0);
    let lines = vec![titles("Food and energy prices by month and year", "Components of core prices", TITLE_TOP, TITLE_TOP), pw, pr, pl];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[wide, right, low]));
    assert!(split.is_empty(), "panels with overlapping chart regions were split: {split:?}");
}

#[test]
fn paragraph_line_above_the_panels_stays_whole() {
    // The last line of a full-width paragraph has a word gap right over the
    // gutter between the panels below it: it continues the paragraph and is
    // no line of either panel.
    const TAIL_RIGHT: &str = "be another factor that";
    let wide = vec![Span { is_bold: false, ..run(&"x".repeat(97), LEFT_X, 720.0) }];
    let cont = vec![
        Span { is_bold: false, ..run("limits closed positions across a wide", LEFT_X, 720.0 - LEADING) },
        Span { is_bold: false, ..run(TAIL_RIGHT, RIGHT_X, 720.0 - LEADING) },
    ];
    let (mut lines, charts) = two_panels(LEFT_X1);
    lines.splice(0..0, [wide, cont]);
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &charts));
    assert_eq!(split.len(), 1, "the two panels were not split");
    assert!(!has(&split[0].1, TAIL_RIGHT), "the paragraph's last line was cut into the right panel");
    assert!(has(&split[0].0, L1) && has(&split[0].1, R1));
}

#[test]
fn grid_of_panels_is_read_row_by_row() {
    const L3: &str = "Figure 17. Findings by category, CBO firms";
    const R3: &str = "Figure 18. Findings by category, RBO firms";
    let (a, pa) = chart(0, (LEFT_X, LEFT_X1), (480.0, 660.0), 560.0);
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (470.0, 660.0), 540.0);
    let (c, pc) = chart(2, (LEFT_X, LEFT_X1), (230.0, 410.0), 300.0);
    let (d, pd) = chart(3, (RIGHT_X, RIGHT_X1), (220.0, 410.0), 290.0);
    let lines = vec![
        titles(L1, R1, TITLE_TOP, TITLE_TOP),
        titles(L2, R2, TITLE_TOP - TITLE_PITCH, TITLE_TOP - TITLE_PITCH),
        pa,
        pb,
        titles(L3, R3, 440.0, 442.0),
        titles("firms", "firms", 430.0, 432.0),
        pc,
        pd,
    ];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b, c, d]));
    assert_eq!(split.len(), 2, "the grid was not read row by row");
    assert!(has(&split[0].0, L1) && has(&split[0].0, &tag(0)) && has(&split[0].1, R1) && has(&split[0].1, &tag(1)));
    assert!(has(&split[1].0, L3) && has(&split[1].0, &tag(2)) && has(&split[1].1, R3) && has(&split[1].1, &tag(3)));
}

#[test]
fn chart_reaching_past_the_text_gutter_still_belongs_to_its_panel() {
    // The left chart's region reaches beyond the middle of the white space
    // between the titles (its axis labels sit at its right edge), but not
    // into the right panel.
    let (lines, charts) = two_panels(310.0);
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &charts));
    assert_eq!(split.len(), 1, "the two panels were not split");
    assert!(has(&split[0].0, &tag(0)) && has(&split[0].1, &tag(1)));
}

#[test]
fn closing_chart_of_a_panel_stays_in_the_band() {
    // The right panel's chart ends lower than the left one: its placeholder
    // sits a block gap under the left chart's, nearer the paragraph below
    // the panels. It is the right panel's chart, not a heading of the block
    // below.
    const LT: &str = "Figure 6. Loan delinquency rates";
    let (a, pa) = chart(0, (LEFT_X, LEFT_X1), (440.0, 670.0), 550.0);
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (440.0, 670.0), 480.0);
    let prose = vec![Span { is_bold: false, ..run(&"y".repeat(97), LEFT_X, 420.0) }];
    let lines = vec![
        titles(LT, R1, TITLE_TOP, TITLE_TOP),
        titles("", R2, TITLE_TOP - TITLE_PITCH, TITLE_TOP - TITLE_PITCH),
        pa,
        pb,
        prose,
    ];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b]));
    assert_eq!(split.len(), 1, "the two panels were not split");
    assert!(has(&split[0].1, &tag(1)), "the right chart left its panel");
}

#[test]
fn grid_of_charts_with_their_own_titles_is_read_row_by_row() {
    // Each chart claimed its own title: the band between the paragraphs
    // above and below holds the four placeholders only, the first a block
    // gap above the next line on its side.
    let (a, pa) = chart(0, (LEFT_X, LEFT_X1), (391.0, 720.0), 660.0);
    let (b, pb) = chart(1, (RIGHT_X, RIGHT_X1), (450.0, 720.0), 583.0);
    let (c, pc) = chart(2, (LEFT_X, LEFT_X1), (142.0, 389.0), 505.0);
    let (d, pd) = chart(3, (RIGHT_X, RIGHT_X1), (202.0, 410.0), 428.0);
    let para = |y: f64| vec![Span { is_bold: false, ..run(&"z".repeat(97), LEFT_X, y) }];
    let lines = vec![para(750.0), pa, pb, pc, pd, para(100.0)];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b, c, d]));
    assert_eq!(split.len(), 2, "the grid was not read row by row: {split:?}");
    assert!(has(&split[0].0, &tag(0)) && has(&split[0].1, &tag(1)), "first row: {:?}", split[0]);
    assert!(has(&split[1].0, &tag(2)) && has(&split[1].1, &tag(3)), "second row: {:?}", split[1]);
}

#[test]
fn footnote_running_into_the_bottom_margin_under_a_band_stays_whole() {
    // Two prose columns, then a footnote whose last line sits in the bottom
    // margin a leading under its first: one footnote, not page furniture.
    const FIRST: &str = "11 In addition the department announced the resumption of collections";
    const LAST: &str = "million borrowers are in late stage delinquency";
    let mut lines: Vec<Vec<Span>> = (0..12)
        .map(|k| {
            let y = 640.0 - LEADING * k as f64;
            let s = |t: &str, x: f64| Span { is_bold: false, ..run(t, x, y) };
            vec![s(PROSE, LEFT_X - 30.0), s("badger camel dingo egret and the ferrets", 260.0)]
        })
        .collect();
    let foot = |t: &str, y: f64| vec![Span { is_bold: false, size: 8.0, ..run(t, LEFT_X - 30.0, y) }];
    lines.push(foot(FIRST, 55.0));
    lines.push(foot(LAST, 45.0));
    let regions = split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[]).expect("two prose columns are split");
    let full: Vec<&Vec<Vec<Span>>> = regions
        .iter()
        .filter_map(|r| match r {
            PageRegion::Full(rows) => Some(rows),
            PageRegion::Split { .. } => None,
        })
        .collect();
    assert!(full.iter().any(|f| has(f, FIRST) && has(f, LAST)), "the footnote was cut in two: {full:?}");
}

#[test]
fn prose_columns_with_charts_of_their_own_are_not_cut_into_rows() {
    // Two prose columns, each running around two charts of its own: the
    // columns are read whole, one after the other, not cut into rows at the
    // gaps between their charts.
    const LEFT_END: &str = "the last line of the left column";
    let prose = |y: f64, left: &str| {
        let s = |t: &str, x: f64| Span { is_bold: false, ..run(t, x, y) };
        vec![s(left, LEFT_X - 30.0), s("badger camel dingo egret and the ferrets", 260.0)]
    };
    let block = |top: f64| (0..4).map(move |k| prose(top - LEADING * k as f64, PROSE));
    let (a, pa) = chart(0, (LEFT_X - 30.0, 230.0), (480.0, 590.0), 540.0);
    let (b, pb) = chart(1, (265.0, 440.0), (480.0, 590.0), 539.0);
    let (c, pc) = chart(2, (LEFT_X - 30.0, 230.0), (310.0, 410.0), 360.0);
    let (d, pd) = chart(3, (265.0, 440.0), (310.0, 410.0), 359.0);
    let mut lines: Vec<Vec<Span>> = block(640.0).collect();
    lines.extend([pa, pb]);
    lines.extend(block(460.0));
    lines.extend([pc, pd]);
    lines.extend(block(290.0).take(3));
    lines.push(prose(290.0 - 3.0 * LEADING, LEFT_END));
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b, c, d]));
    assert_eq!(split.len(), 1, "the prose columns were cut into rows: {split:?}");
    assert!(has(&split[0].0, &tag(0)) && has(&split[0].0, LEFT_END), "left column incomplete");
}

#[test]
fn charts_side_by_side_within_one_panel_are_not_cut_into_rows() {
    // The left panel holds two small charts side by side under its title;
    // the right side holds two panels one above the other. The left panel's
    // second chart does not start a row below its first: no grid row is cut.
    const LT: &str = "Figure 8. Deposits and loans";
    const RT2: &str = "Figure 10. Wholesale funding";
    let (a, pa) = chart(0, (LEFT_X, 185.0), (500.0, 660.0), 581.0);
    let (b, pb) = chart(1, (195.0, LEFT_X1), (500.0, 660.0), 579.0);
    let (c, pc) = chart(2, (RIGHT_X, RIGHT_X1), (560.0, 660.0), 610.0);
    let (d, pd) = chart(3, (RIGHT_X, RIGHT_X1), (380.0, 520.0), 450.0);
    let lines = vec![
        titles(LT, "Figure 9. Liquid assets", TITLE_TOP, TITLE_TOP),
        titles("", "as a share of assets", TITLE_TOP - TITLE_PITCH, TITLE_TOP - TITLE_PITCH),
        pc,
        pa,
        pb,
        titles("", RT2, 540.0, 540.0),
        pd,
    ];
    let split = splits(split_side_by_side_charts(&lines, PAGE_HEIGHT, &[], &[a, b, c, d]));
    assert_eq!(split.len(), 1, "the panels were cut into rows between side-by-side charts: {split:?}");
    let (left, right) = &split[0];
    assert!(has(left, LT) && has(left, &tag(0)) && has(left, &tag(1)), "left panel incomplete: {left:?}");
    assert!(has(right, RT2) && has(right, &tag(3)), "right panels incomplete: {right:?}");
}
