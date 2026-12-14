// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header levels of a rule-framed band with group rules inside it. Synthetic
//! page: a band between rules at 700 and 670 over a frame 50..400, a stub
//! column at 52 and seven value columns, body rows from 660 down.

use super::*;

const SIZE: f64 = 7.0;
const MARK_SIZE: f64 = 4.0;
const FRAME: (f64, f64) = (50.0, 400.0);
const TOP_RULE: f64 = 700.0;
const BOTTOM_RULE: f64 = 670.0;
const BODY_Y: f64 = 660.0;
const PITCH: f64 = 10.0;
/// Left edge of the values of the seven value columns (each 17.5 wide).
const VALUE_X: [f64; 7] = [110.0, 150.0, 190.0, 230.0, 270.0, 310.0, 350.0];

fn sized(text: &str, x: f64, y: f64, size: f64) -> Span {
    let advance = 0.5 * size * text.chars().count() as f64;
    Span { text: text.into(), x, y, size, advance, word_advance: advance, is_bold: false, is_italic: false, is_underline: false, is_vertical: false }
}

fn span(text: &str, x: f64, y: f64) -> Span {
    sized(text, x, y, SIZE)
}

/// A raised footnote mark right after `base` (set at `x`, baseline `y`).
fn mark_after(base: &str, x: f64, y: f64) -> Span {
    sized("+", x + 0.5 * SIZE * base.chars().count() as f64, y + 2.5, MARK_SIZE)
}

/// Four body rows: a stub label and a value in every value column.
fn body() -> Vec<Vec<Span>> {
    (0..4)
        .map(|k| {
            let y = BODY_Y - PITCH * k as f64;
            let mut line = vec![span(&format!("Row{k}"), 52.0, y)];
            line.extend(VALUE_X.iter().map(|&x| span("1,234", x, y)));
            line
        })
        .collect()
}

fn hit(start: usize) -> TableHit {
    let rows = (0..4).map(|k| std::iter::once(format!("r{k}")).chain((0..7).map(|_| "1,234".to_string())).collect()).collect();
    TableHit { start, end: start + 3, rows, bbox: BoundingBox::new(52.0, 620.0, 370.0, 665.0) }
}

fn frame_rules() -> Vec<(f64, f64, f64)> {
    vec![(TOP_RULE, FRAME.0, FRAME.1), (BOTTOM_RULE, FRAME.0, FRAME.1), (620.0, FRAME.0, FRAME.1)]
}

/// The group rule under the B-4 spanners: from the end of the `Total`
/// column's values to the frame's last value column, two points past it.
const GROUP_RULE: (f64, f64, f64) = (684.0, 129.5, 369.5);

/// The B-4 shape: spanners `Alpha+` (columns 2-3), `Beta` (4-5) and a
/// two-line `Change` / `(Beta – Alpha+)` (6-7) above one group rule drawn
/// under all three; leaf labels stacked over up to three lines; the stub
/// label vertically centred. Values sit flush right in their cells, so a
/// spanner is centred on its cells (from one column's value end to its last
/// column's), not on its columns' values. The line builder mixes the spanner lines: each
/// raised `+` lands on another line than its label, and the `)` after the
/// second one on the line above its own.
fn spanner_band() -> Vec<Vec<Span>> {
    vec![
        vec![mark_after("Alpha", 159.75, 690.0), span("Beta", 240.5, 690.0), span("Change", 318.0, 694.0)],
        vec![span("Alpha", 159.75, 690.0), mark_after("(Beta – Alpha", 303.0, 686.0), span(")", 350.5, 686.0)],
        vec![span("(Beta – Alpha", 303.0, 686.0)],
        vec![span("Item", 52.0, 678.0), span("Margin", 190.0, 680.0), span("Margin", 270.0, 680.0)],
        vec![span("of error", 190.0, 676.0), span("of error", 270.0, 676.0)],
        vec![
            span("Total", 110.0, 672.0),
            span("Number", 150.0, 672.0),
            span("(±)", 190.0, 672.0),
            span("Number", 230.0, 672.0),
            span("(±)", 270.0, 672.0),
            span("Number", 310.0, 672.0),
            span("Percent", 350.0, 672.0),
        ],
    ]
}

fn page(band: Vec<Vec<Span>>) -> Vec<Vec<Span>> {
    let mut lines = band;
    lines.extend(body());
    lines
}

/// The B-4 defect: every band line was its own header row, the `+` marks on
/// rows of their own and the stacked leaf labels split over three rows. A
/// group rule inside the band separates the spanner level from the leaf
/// level: one row of spanners, each at the first column of its group, then
/// one row of leaf labels joined top to bottom, the marks on their labels.
#[test]
fn group_rule_splits_the_band_into_spanner_and_leaf_rows() {
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(spanner_band()), vec![hit(6)], &rules, true);
    assert_eq!((out[0].start, out[0].end), (0, 9));
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Beta", "", "Change (Beta – Alpha$^{+}$)", ""], "spanner row");
    assert_eq!(
        out[0].rows[1],
        ["Item", "Total", "Number", "Margin of error (±)", "Number", "Margin of error (±)", "Number", "Percent"],
        "leaf row"
    );
    assert_eq!(out[0].rows[2][0], "r0", "body rows follow the two header rows");
}

/// Without inline math a mark is glued onto its label, as the cell builders
/// emit it.
#[test]
fn group_rule_band_marks_are_glued_without_math() {
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands(&page(spanner_band()), vec![hit(6)], &rules);
    assert_eq!(out[0].rows[0], ["", "", "Alpha+", "", "Beta", "", "Change (Beta – Alpha+)", ""]);
}

/// A spanner whose word space falls in a gutter (`Annual` over one column,
/// `ratios` over the next) is one label on its rule, in its group's first
/// column.
#[test]
fn spanner_split_at_a_gutter_is_one_label() {
    let mut band = spanner_band();
    band[0][1] = span("Annual", 228.0, 690.0);
    band[0].insert(2, span("ratios", 252.5, 690.0));
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Annual ratios", "", "Change (Beta – Alpha$^{+}$)", ""]);
}

/// The A-2 shape: year spanners above one group rule (`Y1` over columns
/// 1-3, `Y2` over 4-5), `Below` sub-spanners over two columns each above
/// rules of their own, and a two-line `Change in` / `(2 less 1)` spanner over
/// columns 6-7 with no rule under it, set level with the sub-spanners. Two
/// spanner rows: years, then the sub-spanners with the ruleless spanner
/// beside them.
fn two_level_band() -> Vec<Vec<Span>> {
    vec![
        vec![span("Y1", 152.75, 696.0), span("Y2", 246.25, 696.0)],
        vec![span("Change in", 323.0, 691.0)],
        vec![span("Below", 168.75, 688.0), span("Below", 249.75, 688.0), span("(2 less 1)", 321.25, 688.0)],
        vec![span("Item", 52.0, 676.0)],
        vec![
            span("Total", 110.0, 672.0),
            span("Number", 150.0, 672.0),
            span("Share", 190.0, 672.0),
            span("Number", 230.0, 672.0),
            span("Share", 270.0, 672.0),
            span("Number", 310.0, 672.0),
            span("Share", 350.0, 672.0),
        ],
    ]
}

fn two_level_rules() -> Vec<(f64, f64, f64)> {
    let mut rules = frame_rules();
    rules.extend([(693.0, 105.0, 292.0), (685.0, 145.0, 210.0), (685.0, 225.0, 292.0)]);
    rules
}

#[test]
fn nested_group_rules_give_one_spanner_row_per_level() {
    let out = attach_rule_framed_header_bands_with_math(&page(two_level_band()), vec![hit(5)], &two_level_rules(), true);
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[0], ["", "Y1", "", "", "Y2", "", "", ""], "year row");
    assert_eq!(out[0].rows[1], ["", "", "Below", "", "Below", "", "Change in (2 less 1)", ""], "sub-spanner row");
    assert_eq!(out[0].rows[2], ["Item", "Total", "Number", "Share", "Number", "Share", "Number", "Share"], "leaf row");
}

/// A sub-spanner with no rule under it (`Median value` / `(u)` over two
/// columns, below the group rule of its year) stays a spanner: its second
/// line (`(u)`, in the gutter between the two), stacked right under it
/// inside its extent, is part of it, not of a leaf label.
#[test]
fn stacked_line_under_a_ruleless_spanner_belongs_to_it() {
    let band = vec![
        vec![span("Y1", 215.25, 694.0)],
        vec![span("Median value", 157.75, 686.0)],
        vec![span("(u)", 173.5, 679.0)],
        vec![span("Item", 52.0, 676.0)],
        vec![
            span("Total", 110.0, 672.0),
            span("Est", 150.0, 672.0),
            span("Margin", 190.0, 672.0),
            span("Number", 230.0, 672.0),
            span("Share", 270.0, 672.0),
            span("Number", 310.0, 672.0),
            span("Share", 350.0, 672.0),
        ],
    ];
    let mut rules = frame_rules();
    rules.push((690.0, 145.0, 290.0));
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(5)], &rules, true);
    assert_eq!(out[0].start, 0);
    assert_eq!(out[0].rows[1][2], "Median value (u)", "sub-spanner row: {:?}", out[0].rows);
    assert_eq!(out[0].rows[2][2], "Est", "leaf row: {:?}", out[0].rows);
}

/// A rule drawn across the whole frame inside the band (a ruled header grid)
/// or a band without any inner rule keeps one header row per band line.
#[test]
fn band_without_a_group_rule_keeps_its_lines_as_rows() {
    let out = attach_rule_framed_header_bands_with_math(&page(spanner_band()), vec![hit(6)], &frame_rules(), true);
    assert_eq!(out[0].rows.len(), 6 + 4, "six band rows, four body rows");
}

/// A raised ordinal suffix (`1` + `er`) that is no footnote mark stays glued
/// on its number, on its own line, as the cell builders read it: regrouped
/// by baseline alone it was a line of its own above its label.
#[test]
fn raised_ordinal_suffix_stays_on_its_number() {
    let mut band = spanner_band();
    band[3][1] = span("au 1", 190.0, 680.0);
    band[3].insert(2, sized("er", 204.0, 682.5, MARK_SIZE));
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[1][3], "au 1er of error (±)");
}

/// A leaf label set wide over the first value column reaches back over the
/// stub column's extent: overlapping the stub column and one value column,
/// it is no spanner, and it labels the value column it overlaps most.
#[test]
fn leaf_label_reaching_over_the_stub_column_labels_its_value_column() {
    let mut band = spanner_band();
    band[4].insert(0, span("du travail en 1er", 60.0, 676.0));
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Beta", "", "Change (Beta – Alpha$^{+}$)", ""], "spanner row");
    assert_eq!(out[0].rows[1][..2], ["Item", "du travail en 1er Total"], "leaf row: {:?}", out[0].rows);
}

/// A chart's placeholder line that the line builder put inside the band keeps
/// the band one row per line: joined into a label, the chart's text would be
/// spliced into the middle of the table.
#[test]
fn band_holding_a_chart_placeholder_keeps_its_lines_as_rows() {
    let mut band = spanner_band();
    band.insert(3, vec![span("\u{E000}charta\u{E000}", 52.0, 682.0)]);
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(7)], &rules, true);
    assert_eq!(out[0].rows.len(), 7 + 4, "seven band rows, four body rows: {:?}", out[0].rows);
}

/// Two wide spanners over a group of three columns and one of two: the
/// tiling nearest their centres would put the second label's left end over
/// the first group's last column, which it does not cover; the groups each
/// label fits are the ones the page draws. (Slot edges at the columns'
/// value ends, a 19-point gutter after each.)
#[test]
fn spanner_tiling_keeps_each_label_within_its_group() {
    let bounds = [170.0, 188.6, 219.7, 252.4, 285.0, 317.6, 347.5, 402.4];
    let slack = [0.0, 17.2, 18.7, 23.9, 18.7, 21.2, 22.7, 0.0];
    let labels = [(182.6, 251.2), (280.3, 342.2), (359.1, 402.2)];
    assert_eq!(levels::tile(&labels, &bounds, &slack), Some(vec![0, 3, 6]));
}

/// A raised note list too long to be a script (`,15,16`, after a `*` on
/// the label's own baseline) is not glued on: it stays on the line the
/// line builder gave it, after its label, not on a row of its own above it
/// nor on the line of another label set at its height.
#[test]
fn raised_note_list_stays_on_its_line() {
    let mut band = spanner_band();
    band[5][6] = span("Percent*", 350.0, 672.0);
    band[5].push(sized(",15,16", 378.0, 674.5, MARK_SIZE));
    // A label of another column on a line of its own at the list's height.
    band.insert(5, vec![span("Mid", 230.0, 674.8)]);
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(7)], &rules, true);
    assert_eq!(out[0].rows[1][7], "Percent*,15,16");
}

/// A note list's raised tail (`, 2` after `*`) the line builder put on the
/// line above its label is set back on the label, as a mark is.
#[test]
fn raised_note_list_tail_on_the_line_above_joins_its_label() {
    let mut band = spanner_band();
    band[5][6] = span("Pct*", 350.0, 672.0);
    band[4].push(sized(", 2", 364.0, 674.5, MARK_SIZE));
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[1][7], "Pct*, 2");
}

/// A raised ordinal suffix the line builder put on a line with the label's
/// next word (`nd cycle` over `le 2`): once the suffix is on its number the
/// two lines share one baseline and read as one line, left to right.
#[test]
fn lines_on_one_baseline_read_as_one() {
    let mut band = spanner_band();
    band[4][0] = span("le 2", 190.0, 676.0);
    band[4].insert(1, sized("nd", 204.0, 678.5, MARK_SIZE));
    band[4].insert(2, span("cyc", 210.0, 676.0));
    // The builder's split: `nd cyc` above `le 2`.
    let split = vec![band[4].remove(1), band[4].remove(1)];
    band.insert(4, split);
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(7)], &rules, true);
    assert_eq!(out[0].rows[1][3], "Margin le 2nd cyc (±)");
}

/// A mark raised after an abbreviation's full stop (`Aug` `.` `r`) sits on
/// the stop, the run ending nearest it, not on the word before.
#[test]
fn mark_after_a_full_stop_sits_on_the_stop() {
    let mut band = spanner_band();
    let stop = Span { advance: 1.9, word_advance: 1.9, ..span(".", 360.5, 672.0) };
    band[5][6] = span("Aug", 350.0, 672.0);
    band[5].extend([stop, sized("r", 362.4, 674.5, MARK_SIZE)]);
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[1][7], "Aug.$^{r}$");
}

/// A spanner wider than its group's values runs into the gutter after its
/// last column: that gutter is still its group's, so the label keeps the
/// group the page draws rather than taking the next column too.
#[test]
fn spanner_running_into_the_gutter_keeps_its_group() {
    let bounds = [170.0, 188.6, 219.7, 252.4, 285.0, 317.6, 347.5, 402.4];
    let slack = [0.0, 17.2, 18.7, 23.9, 18.7, 21.2, 22.7, 0.0];
    let labels = [(182.6, 262.0), (280.3, 342.2), (359.1, 402.2)];
    assert_eq!(levels::tile(&labels, &bounds, &slack), Some(vec![0, 3, 6]));
}

/// Values are set flush right in their cells: a column of dashes starts far
/// right of its cell's left edge. Its group's slot starts where the column
/// before it ends, not mid-gutter, so the spanner over it (whose left end
/// lies in that gutter) keeps its group.
#[test]
fn spanner_over_a_column_of_short_values_keeps_its_group() {
    let mut lines = spanner_band();
    for mut row in body() {
        row[6] = span("-", 324.0, row[6].y);
        lines.push(row);
    }
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&lines, vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Beta", "", "Change (Beta – Alpha$^{+}$)", ""]);
}

/// The band's bottom drawn as a double rule (the Tankan summary, its upper
/// line 1.5 pt over the lower) under a stub without a label: the labels over
/// the upper line, the stub included, keep each its own column; none moves
/// into the stub it is not over.
#[test]
fn no_label_is_tiled_into_a_stub_it_is_not_over() {
    let mut band = spanner_band();
    band[3].retain(|s| s.text != "Item");
    let mut rules = frame_rules();
    rules.extend([GROUP_RULE, (BOTTOM_RULE + 1.5, FRAME.0, FRAME.1)]);
    let out = attach_rule_framed_header_bands_with_math(&page(band), vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Beta", "", "Change (Beta – Alpha$^{+}$)", ""], "spanner row");
    assert_eq!(
        out[0].rows[1],
        ["", "Total", "Number", "Margin of error (±)", "Number", "Margin of error (±)", "Number", "Percent"],
        "leaf row"
    );
}

/// FT-900 p37: a revision mark "(R)" set against some values of one column
/// widens that column's text a few points into the next column's head, which
/// starts left of its values (a long head centred on short values). The head
/// still labels its own column only: a leaf, not a spanner over the two.
#[test]
fn a_head_reaching_into_a_marked_column_stays_a_leaf() {
    let mut band = spanner_band();
    for line in &mut band[3..5] {
        line.retain(|s| s.x != 190.0);
    }
    for s in band[5].iter_mut().filter(|s| s.x == 190.0) {
        *s = span("September", 176.0, s.y);
    }
    let mut lines = band;
    let mut rows = body();
    for row in &mut rows[..2] {
        let y = row[0].y;
        row.insert(3, span("(R)", 169.0, y));
    }
    lines.extend(rows);
    let mut rules = frame_rules();
    rules.push(GROUP_RULE);
    let out = attach_rule_framed_header_bands_with_math(&lines, vec![hit(6)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "", "Alpha$^{+}$", "", "Beta", "", "Change (Beta – Alpha$^{+}$)", ""], "spanner row");
    assert_eq!(out[0].rows[1], ["Item", "Total", "Number", "September", "Number", "Margin of error (±)", "Number", "Percent"], "leaf row");
}

/// FT-900 p37: the band closed by a double rule whose upper stroke, drawn
/// in one piece per column group, runs under the leaf heads (each on two
/// lines, `Oct` / `2026`), so they tile the stroke's slots. A revision mark
/// "(R)" set after some values of the first column widens its text under the
/// next head, which starts left of its own values: the slots end where the
/// columns' values end, so that head still gets its own column.
#[test]
fn a_revision_mark_does_not_push_the_next_head_out_of_its_slot() {
    let heads = ["Oct", "September", "Year", "Oct", "Sep", "Year", "Total"];
    let x = |k: usize| if k == 1 { 137.0 } else { VALUE_X[k] };
    let band = vec![
        vec![span("Alpha", 150.0, 690.0), span("Beta", 270.0, 690.0)],
        vec![span("Item", 52.0, 676.0)],
        heads.iter().enumerate().map(|(k, h)| span(h, x(k), 678.0)).collect(),
        VALUE_X.iter().map(|&x| span("2026", x, 672.0)).collect(),
    ];
    let mut lines = band;
    let mut rows = body();
    for row in &mut rows[..2] {
        let y = row[0].y;
        row.insert(2, span("(R)", 129.0, y));
    }
    lines.extend(rows);
    let mut rules = frame_rules();
    let stroke = BOTTOM_RULE + 1.0;
    rules.extend([(684.0, 105.0, 210.0), (684.0, 225.0, 330.0), (stroke, FRAME.0, 210.0), (stroke, 211.5, FRAME.1)]);
    let out = attach_rule_framed_header_bands_with_math(&lines, vec![hit(4)], &rules, true);
    assert_eq!(out[0].rows[0], ["", "Alpha", "", "", "Beta", "", "", ""], "spanner row");
    let leaves: Vec<String> = std::iter::once("Item".to_string()).chain(heads.iter().map(|h| format!("{h} 2026"))).collect();
    assert_eq!(out[0].rows[1], leaves, "leaf row");
}
