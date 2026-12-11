// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

use super::axis::find_axes;
use super::tokens::{tick_value, tokenize};
use crate::layout::glyph_stream::InkBox;
use crate::layout::Span;

fn span(text: &str, x: f64, y: f64, size: f64) -> Span {
    Span {
        text: text.into(),
        x,
        y,
        size,
        advance: 0.556 * size * text.chars().count() as f64,
        word_advance: 0.556 * size * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

/// Six right-aligned `$T` ticks, 20pt apart, one visual line each.
fn tick_lines() -> Vec<Vec<Span>> {
    (0..6)
        .rev()
        .map(|i| {
            let t = format!("${:.1}T", i as f64 * 0.5);
            vec![span(&t, 80.0 - 0.556 * 7.0 * t.len() as f64, 100.0 + 20.0 * i as f64, 7.0)]
        })
        .collect()
}

fn gridlines() -> Vec<InkBox> {
    (0..6).map(|i| InkBox { x0: 83.0, y0: 102.5 + 20.0 * i as f64, x1: 300.0, y1: 102.5 + 20.0 * i as f64 }).collect()
}

#[test]
fn tick_values_parse_units_signs_and_groups() {
    for (t, v) in [("0", 0.0), ("$0.5T", 0.5), ("25%", 25.0), ("\u{2212}2", -2.0), ("-10", -10.0), ("1,250", 1250.0), ("2024", 2024.0), ("$600B", 600.0)] {
        assert_eq!(tick_value(t), Some(v), "{t}");
    }
    for t in ["", "Total", "1.", "12,5", "1,23", "2016-2025", "Q1", "$", "-", "1.2.3", "12345678901"] {
        assert_eq!(tick_value(t), None, "{t}");
    }
}

#[test]
fn an_evenly_stepped_tick_stack_beside_gridlines_is_an_axis() {
    let lines = tick_lines();
    let toks = tokenize(&lines);
    let axes = find_axes(&toks, &gridlines());
    assert_eq!(axes.len(), 1, "{axes:?}");
    assert!(axes[0].vertical && axes[0].toks.len() == 6);
}

#[test]
fn a_tick_stack_with_no_plot_ink_is_not_an_axis() {
    let toks = tokenize(&tick_lines());
    assert!(find_axes(&toks, &[]).is_empty());
    let far = vec![InkBox { x0: 500.0, y0: 100.0, x1: 560.0, y1: 200.0 }];
    assert!(find_axes(&toks, &far).is_empty(), "ink far from the labels is not plot ink");
}

#[test]
fn a_tick_stack_sharing_rows_with_a_value_column_is_a_table() {
    let mut lines = tick_lines();
    for (k, l) in lines.iter_mut().enumerate() {
        l.push(span(&format!("{}", 17 + 3 * k * k), 200.0, l[0].y, 7.0));
    }
    let toks = tokenize(&lines);
    assert!(find_axes(&toks, &gridlines()).is_empty(), "row labels of a table are not an axis");
}

#[test]
fn uneven_values_are_not_an_axis() {
    let lines: Vec<Vec<Span>> = [3.0, 7.0, 8.0, 15.0, 16.0]
        .iter()
        .enumerate()
        .map(|(i, v)| vec![span(&format!("{v}"), 70.0, 200.0 - 20.0 * i as f64, 7.0)])
        .collect();
    let toks = tokenize(&lines);
    assert!(find_axes(&toks, &gridlines()).is_empty());
}

#[test]
fn table_rules_running_under_the_labels_are_not_plot_ink() {
    let toks = tokenize(&tick_lines());
    let rules: Vec<InkBox> = (0..6).map(|i| InkBox { x0: 40.0, y0: 97.0 + 20.0 * i as f64, x1: 300.0, y1: 97.5 + 20.0 * i as f64 }).collect();
    let mut frame = rules.clone();
    frame.push(InkBox { x0: 40.0, y0: 90.0, x1: 300.0, y1: 210.0 });
    assert!(find_axes(&toks, &rules).is_empty(), "rules crossing the labels");
    assert!(find_axes(&toks, &frame).is_empty(), "a box drawn around the labels");
}

#[test]
fn a_tick_stack_beside_a_ragged_right_aligned_column_is_a_table() {
    let mut lines = tick_lines();
    for (l, v) in lines.iter_mut().zip(["9.5", "1,204.7", "88", "15,002.3", "7", "301.4"]) {
        let w = 0.556 * 7.0 * v.chars().count() as f64;
        l.push(span(v, 250.0 - w, l[0].y, 7.0));
    }
    let toks = tokenize(&lines);
    assert!(find_axes(&toks, &gridlines()).is_empty(), "right-aligned cells share the rows");
}

#[test]
fn a_dual_axis_plot_keeps_both_axes() {
    let mut lines = tick_lines();
    for (k, l) in lines.iter_mut().enumerate() {
        l.push(span(&format!("{}", 50 - 10 * k as i32), 303.0, l[0].y, 7.0));
    }
    let toks = tokenize(&lines);
    let axes = find_axes(&toks, &gridlines());
    assert_eq!(axes.len(), 2, "plot ink between the two stacks: {axes:?}");
}

/// A table header of five years over value rows, two label-only group rows
/// between them (so the first values sit six em below the years), with row
/// rules under every row.
fn year_header_table(value_rows: usize) -> (Vec<Vec<Span>>, Vec<InkBox>) {
    const RIGHTS: [f64; 5] = [286.0, 340.0, 394.0, 448.0, 501.0];
    let w = |s: &str| 0.556 * 7.0 * s.chars().count() as f64;
    let mut header = vec![span("Item", 158.0, 600.0, 7.0)];
    for (r, y) in RIGHTS.iter().zip(["2024", "2023", "2022", "2021", "2020"]) {
        header.push(span(y, r - w(y), 600.0, 7.0));
    }
    let mut lines = vec![header];
    lines.push(vec![span("Placeholder group", 97.0, 586.0, 7.0)]);
    lines.push(vec![span("Placeholder subgroup", 97.0, 572.0, 7.0)]);
    for k in 0..value_rows {
        let y = 558.0 - 14.0 * k as f64;
        let mut l = vec![span("Placeholder count", 97.0, y, 7.0)];
        for (j, r) in RIGHTS.iter().enumerate() {
            let v = format!("{}", 40 + 7 * j + 3 * k * k);
            l.push(span(&v, r - w(&v), y, 7.0));
        }
        lines.push(l);
    }
    let ink = (0..lines.len()).map(|k| InkBox { x0: 90.0, y0: 596.0 - 14.0 * k as f64, x1: 520.0, y1: 596.0 - 14.0 * k as f64 }).collect();
    (lines, ink)
}

#[test]
fn a_year_header_over_value_rows_is_not_an_axis() {
    let (lines, ink) = year_header_table(4);
    let toks = tokenize(&lines);
    assert!(find_axes(&toks, &ink).is_empty(), "a table's year header is not a category axis");
}

/// Per-glyph `Tc` (device points) of a long tracked footnote run: `0.005 Tc`
/// under a 6.5 pt text matrix.
const FOOTNOTE_TRACKING: f64 = 0.0325;

/// A run whose `Tc` tracking is folded into `word_advance` only.
fn tracked(text: &str, x: f64, y: f64, size: f64) -> Span {
    let mut s = span(text, x, y, size);
    s.word_advance = s.advance + FOOTNOTE_TRACKING * text.chars().count() as f64;
    s
}

#[test]
fn a_tracked_run_continued_at_its_tracked_end_is_one_token() {
    // A producer splits a TJ array mid-word (`(…attained by studen)(ts. While)`)
    // and draws the second string at the first one's tracked end. Over 120+
    // glyphs the tracking alone puts that start ~4 pt past the drawn glyphs,
    // wider than a token gap, though no space separates the two strings.
    let head = "score, derived from student responses to assessment items, that summarizes the overall level of performance attained by studen";
    let first = tracked(head, 69.7, 303.8, 6.5);
    let next_x = first.x + first.word_advance;
    let lines = vec![vec![first, tracked("ts. While NAEP", next_x, 303.8, 6.5)]];
    let toks = tokenize(&lines);
    assert_eq!(toks.len(), 1, "{toks:?}");
    assert!(toks[0].text.ends_with("attained by students. While NAEP"), "{}", toks[0].text);
}

#[test]
fn a_label_a_token_gap_past_the_tracked_end_is_its_own_token() {
    // Guard: the tracked end must not swallow a real label gap.
    let first = tracked("Assessment year", 100.0, 200.0, 6.5);
    let next_x = first.x + first.word_advance + 1.0 * 6.5;
    let lines = vec![vec![first, tracked("2023", next_x, 200.0, 6.5)]];
    let toks = tokenize(&lines);
    assert_eq!(toks.len(), 2, "{toks:?}");
}

#[test]
fn a_space_widened_by_word_spacing_still_ends_a_token() {
    // A running header draws `Asset Valuations ` with a `Tw`-widened trailing
    // space reaching exactly to the page number: two tokens, as before.
    let mut head = span("Asset Valuations ", 100.0, 40.0, 8.0);
    head.word_advance = head.advance + 16.0;
    let folio = span("7", head.x + head.word_advance, 40.0, 8.0);
    let toks = tokenize(&vec![vec![head, folio]]);
    assert_eq!(toks.len(), 2, "{toks:?}");
}

#[test]
fn ticks_spaced_by_wide_tracking_stay_separate_tokens() {
    // Axis ticks drawn with a word-sized `Tc`: the next tick starts at the
    // previous one's tracked end, but that tracking is a label space.
    let mut zero = span("0", 100.0, 40.0, 8.0);
    zero.word_advance = zero.advance + 30.0;
    let ten = span("10", zero.x + zero.word_advance, 40.0, 8.0);
    let toks = tokenize(&vec![vec![zero, ten]]);
    assert_eq!(toks.len(), 2, "{toks:?}");
}

#[test]
fn a_lightly_tracked_tick_a_label_gap_away_stays_separate() {
    // `2000` then `2004` a little past the token gap from the glyphs and a
    // little inside it from the tracked end: not a continuation.
    let mut first = span("2000", 100.0, 40.0, 8.0);
    first.word_advance = first.advance + 0.5;
    let next = span("2004", first.x + first.advance + 5.16, 40.0, 8.0);
    let toks = tokenize(&vec![vec![first, next]]);
    assert_eq!(toks.len(), 2, "{toks:?}");
}

#[test]
fn a_kerned_continuation_inside_a_word_space_is_one_token() {
    // `(…ultra périphériques appar)(tenant à l'UE)`: the second string starts
    // a kerning pair (0.07 em) past the first one's tracked end, under a word
    // space, while its glyph-end gap passes the token gap.
    let mut first = span("Champ : France et regions ultra peripheriques appar", 60.0, 120.0, 6.0);
    first.word_advance = first.advance + 5.46;
    let next_x = first.x + first.word_advance + 0.443;
    let toks = tokenize(&vec![vec![first, span("tenant a l'UE", next_x, 120.0, 6.0)]]);
    assert_eq!(toks.len(), 1, "{toks:?}");
    assert!(toks[0].text.ends_with("appartenant a l'UE"), "{}", toks[0].text);
}

/// `Tc` per code (device points) of a chart panel title: `.2222 Tc` under a
/// 9 pt text matrix (Bank of Japan Financial System Report, Chart I-10).
const PANEL_TITLE_TRACKING: f64 = 2.0;

/// A run drawn with [`PANEL_TITLE_TRACKING`] after every code.
fn panel_tracked(text: &str, x: f64) -> Span {
    let mut s = span(text, x, 338.48, 9.0);
    s.word_advance = s.advance + PANEL_TITLE_TRACKING * text.chars().count() as f64;
    s
}

/// Where the last glyph of `s` ends when drawn: its tracked end less the one
/// `Tc` the walker adds after that glyph.
fn drawn_end(s: &Span) -> f64 {
    s.x + s.word_advance - PANEL_TITLE_TRACKING
}

/// The panel-title runs `[(    M)221.9(a)225(j)…(s)(                    R)(e)…]TJ`:
/// each `TJ` kern takes back the `Tc`, so every run starts where the previous
/// run's last glyph is drawn, past leading spaces that carry tracking too.
fn panel_title_line() -> Vec<Span> {
    let mut line = vec![panel_tracked("    M", 117.12)];
    for part in ["a", "j", "o", "r", " ", "b", "a", "n", "k", "s", "                    R"] {
        let at = drawn_end(line.last().unwrap());
        line.push(panel_tracked(part, at));
    }
    for part in ["e", "g", "i", "o", "n", "a", "l", " ", "b", "a", "n", "k", "s"] {
        let at = drawn_end(line.last().unwrap());
        line.push(panel_tracked(part, at));
    }
    line
}

#[test]
fn a_run_kerned_back_to_the_drawn_end_of_a_tracked_run_continues_its_word() {
    // `(    M)` is tracked after its four leading spaces as well, so `M` is
    // drawn 8 pt right of `x + advance`; `(a)` starts exactly where `M` ends.
    let toks = tokenize(&vec![panel_title_line()]);
    let words: Vec<String> = toks.iter().map(|t| t.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    assert!(words.iter().any(|w| w.starts_with("Major banks")), "{words:?}");
    assert!(words.iter().any(|w| w.ends_with("Regional banks")), "{words:?}");
    assert!(!words.iter().any(|w| w == "M" || w.contains("R egional")), "{words:?}");
}

#[test]
fn a_kerned_back_continuation_adds_no_space() {
    // The two runs meet glyph to glyph: no word space between `M` and `a`.
    let lead = panel_tracked("    M", 117.12);
    let at = drawn_end(&lead);
    let toks = tokenize(&vec![vec![lead, panel_tracked("ajor", at)]]);
    assert_eq!(toks.len(), 1, "{toks:?}");
    assert_eq!(toks[0].text, "Major", "{toks:?}");
}

#[test]
fn a_run_at_the_tracked_end_of_wide_tracked_ticks_stays_separate() {
    // Guard: `(10)` drawn with a word-sized `Tc` and `(20)` placed at its full
    // tracked end (the tracking is the label space): two ticks, not one word.
    let mut ten = span("10", 100.0, 40.0, 8.0);
    ten.word_advance = ten.advance + 2.0 * 30.0;
    let twenty = span("20", ten.x + ten.word_advance, 40.0, 8.0);
    let toks = tokenize(&vec![vec![ten, twenty]]);
    assert_eq!(toks.len(), 2, "{toks:?}");
}

#[test]
fn a_run_a_word_space_past_a_tracked_runs_drawn_end_stays_spaced() {
    // Guard: a start a word space past the drawn end is not a kerned-back
    // continuation, whatever the tracking.
    let lead = panel_tracked("    M", 117.12);
    let at = drawn_end(&lead) + 0.3 * 9.0;
    let toks = tokenize(&vec![vec![lead, panel_tracked("ajor", at)]]);
    assert!(toks.iter().all(|t| t.text != "Major"), "{toks:?}");
}

#[test]
fn a_word_resumed_after_word_spaced_padding_keeps_its_first_letter() {
    // `-.0015 Tc .2237 Tw [(…its           T)-10.7(i).7(me )…]TJ` at 9 pt: the
    // eleven padding spaces carry 2 pt of `Tw` each, `Tc` is almost nil, and
    // `(i)` starts where `T` is drawn. Spreading the run's spacing over its
    // glyphs misplaces that end; the next run's own tracking (`Tc` alone)
    // locates it.
    let tc = -0.0135;
    let tw = 2.013;
    let mut head = span("its           T", 158.45, 389.42, 9.0);
    head.word_advance = head.advance + 15.0 * tc + 11.0 * tw;
    let mut i = span("i", head.x + head.word_advance - tc + 0.1, 389.42, 9.0);
    i.word_advance = i.advance + tc;
    let mut me = span("me ", i.x + i.word_advance + 0.006, 389.42, 9.0);
    me.word_advance = me.advance + 3.0 * tc + tw;
    let toks = tokenize(&vec![vec![head, i, me]]);
    let words: Vec<String> = toks.iter().map(|t| t.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    assert!(words.iter().any(|w| w.ends_with("Time")), "{words:?}");
    assert!(!words.iter().any(|w| w.ends_with('T')), "{words:?}");
}

#[test]
fn an_untracked_run_at_a_wide_tracked_runs_tracked_end_is_not_a_continuation() {
    // Guard: `(Q1)` tracked by 3 pt a glyph, then an untracked `(Q2)` at its
    // full tracked end. Neither run's own spacing puts `Q2` at `1`'s drawn end.
    let mut q1 = span("Q1", 100.0, 40.0, 8.0);
    q1.word_advance = q1.advance + 2.0 * 3.0;
    let q2 = span("Q2", q1.x + q1.word_advance, 40.0, 8.0);
    let toks = tokenize(&vec![vec![q1, q2]]);
    assert!(toks.iter().all(|t| !t.text.contains("Q1Q2")), "{toks:?}");
}

#[test]
fn an_untracked_run_at_the_tracked_end_of_spaced_wide_tracked_ticks_is_not_a_continuation() {
    // Guard: `(Q1 Q2)` tracked by 3 pt a glyph (the label space is `Tc`), then
    // `Tc` reset and an untracked `(Q3)` at the full tracked end. `Q3`'s own
    // zero `Tc` would leave `Q1 Q2`'s 15 pt of spacing to its one space, a
    // word space nearly two em wide: not the text state `Q1 Q2` was drawn in,
    // and `2` ends 3 pt before `Q3`.
    let mut q = span("Q1 Q2", 100.0, 40.0, 8.0);
    q.word_advance = q.advance + 5.0 * 3.0;
    let q3 = span("Q3", q.x + q.word_advance, 40.0, 8.0);
    let toks = tokenize(&vec![vec![q, q3]]);
    assert!(toks.iter().all(|t| !t.text.contains("Q2Q3")), "{toks:?}");
}

/// Footnote markers (`10`..`13`) raised on consecutive year stubs step evenly
/// down the rows like ticks, but each abuts the year it annotates: not an axis.
#[test]
fn stepped_footnote_markers_on_year_stubs_are_not_an_axis() {
    let lines: Vec<Vec<Span>> = (0..4)
        .map(|i| {
            let y = 100.0 - 9.5 * i as f64;
            vec![span(&format!("{}", 1995 - i), 54.0, y, 7.0), span(&format!("{}", 10 + i), 54.0 + 0.556 * 7.0 * 4.0 + 0.3, y + 2.6, 4.5)]
        })
        .collect();
    let toks = tokenize(&lines);
    let rule = vec![InkBox { x0: 87.0, y0: 60.0, x1: 87.0, y1: 110.0 }];
    let axes = find_axes(&toks, &rule);
    assert!(axes.iter().all(|a| !a.toks.iter().any(|&t| toks[t].text == "10")), "{axes:?}");
}

/// Guard: ticks sitting a little above the baselines of larger prose lines in
/// a column to their left do not abut that prose, so they stay an axis.
#[test]
fn ticks_just_above_prose_baselines_away_from_the_prose_are_an_axis() {
    let mut lines = tick_lines();
    for line in lines.iter_mut() {
        let y = line[0].y - 3.0;
        line.insert(0, span("prose", 0.0, y, 10.0));
    }
    let toks = tokenize(&lines);
    let axes = find_axes(&toks, &gridlines());
    assert_eq!(axes.len(), 1, "{axes:?}");
}

