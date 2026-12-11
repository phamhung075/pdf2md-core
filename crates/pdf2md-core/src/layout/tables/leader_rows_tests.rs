// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Unit tests for the dot-leader row and column model. Synthetic text only.

use super::*;

/// One span of `text` at `x` whose glyphs advance `glyph_em` em each.
fn span_at(text: &str, x: f64, size: f64, glyph_em: f64) -> Span {
    let advance = glyph_em * size * text.chars().count() as f64;
    Span {
        text: text.to_string(),
        x,
        y: 700.0,
        size,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

#[test]
fn leader_run_needs_enough_dots_and_ignores_decimal_points() {
    assert!(leader_run("103.58").is_none());
    assert!(leader_run("U.S.A.").is_none());
    assert!(leader_run("etc...").is_none());
    for text in ["....", "Total ..........", ". . . . .", "\u{2026}\u{2026}", "Total ........ 103.58"] {
        assert!(leader_run(text).is_some(), "{text:?} has a leader");
    }
    let t = "Total ........103.58";
    let (s, e) = leader_run(t).expect("leader");
    assert_eq!((&t[..s], &t[e..]), ("Total ", "103.58"));
}

#[test]
fn value_text_accepts_numbers_and_placeholders_only() {
    for v in ["103.58", "-1,234.5", "(12.0)", "45%", "$1,200", "-", "NA", "W", "2027"] {
        assert!(is_value_text(v), "{v:?} is a value");
    }
    for t in ["(b)", "Q1", "total", "....", "Year"] {
        assert!(!is_value_text(t), "{t:?} is not a value");
    }
}

/// Label, separate leader run and value runs at varied font sizes and leader
/// lengths: the label loses the dots and every value is its own token.
#[test]
fn leader_row_splits_label_from_values() {
    for (size, dots) in [(5.0, 40usize), (8.0, 6), (11.0, 18)] {
        let dot_w = 0.278 * size;
        let label = span_at("Harbor total", 40.0, size, 0.5);
        let lead_x = 40.0 + label.advance + 0.3 * size;
        let leader = Span { advance: dot_w * dots as f64, word_advance: dot_w * dots as f64, ..span_at(&".".repeat(dots), lead_x, size, 0.278) };
        let v1_x = lead_x + leader.advance + 0.2 * size;
        let v1 = span_at("12.50", v1_x, size, 0.5);
        let v2 = span_at("-", v1_x + 6.0 * size, size, 0.5);
        let row = parse_leader_row(&[label, leader, v1, v2]).expect("row");
        assert!(row.leader, "size {size}");
        assert_eq!(row.label, "Harbor total");
        let texts: Vec<&str> = row.values.iter().map(|v| v.text.as_str()).collect();
        assert_eq!(texts, ["12.50", "-"], "size {size}");
    }
}

/// A leader drawn in the same run as the first value (no gap at all) still
/// separates them; the fused value keeps the run's right edge.
#[test]
fn leader_fused_with_first_value_is_split() {
    let size = 6.0;
    let label = span_at("Amber", 40.0, size, 0.5);
    let fused = span_at("..........7.25", 60.0, size, 0.4);
    let right = fused.x + fused.advance;
    let v2 = span_at("8.10", right + 4.0 * size, size, 0.5);
    let row = parse_leader_row(&[label, fused, v2]).expect("row");
    assert_eq!(row.label, "Amber");
    assert_eq!(row.values[0].text, "7.25");
    assert!((row.values[0].x1 - right).abs() < 1e-6);
    assert!(row.values[0].x0 > 60.0 && row.values[0].x0 < right);
}

/// A leader followed by a word (a table of contents line with a trailing
/// title, or prose that happens to hold dots) is not a statistical row.
#[test]
fn leader_followed_by_text_is_not_a_row() {
    let size = 10.0;
    let spans = [
        span_at("Overview", 40.0, size, 0.5),
        span_at("........", 90.0, size, 0.278),
        span_at("see", 120.0, size, 0.5),
    ];
    assert!(parse_leader_row(&spans).is_none());
}

#[test]
fn value_columns_merge_overlapping_extents_and_assign_in_place() {
    let tok = |text: &str, x0: f64, x1: f64| WordTok { text: text.into(), x0, x1 };
    let row = |values: Vec<WordTok>| LeaderRow { label: "x".into(), label_x0: 0.0, label_x1: 10.0, leader: true, words: values.len() + 1, values, fills: 0, number: None, code: None };
    let rows = [
        row(vec![tok("103.58", 199.4, 214.6), tok("105.19", 221.9, 237.1)]),
        row(vec![tok("1.38", 204.9, 214.5), tok("-", 234.0, 235.7)]),
    ];
    let cols = value_columns(rows.iter());
    assert_eq!(cols.len(), 2);
    assert_eq!(assign_values(&rows[1], &cols), Some(vec![0, 1]));
    let fused = row(vec![tok("1.0", 200.0, 205.0), tok("2.0", 206.0, 212.0)]);
    assert_eq!(assign_values(&fused, &cols), None, "two values in one column");
}

/// A leader too short to count as one (one to three dots, set off by a space)
/// is still not label text: it is dropped, whatever its length.
#[test]
fn short_leader_remnant_is_dropped_from_label() {
    for dots in [".", "..", "..."] {
        let size = 6.0;
        let label = span_at("Cost of coal", 40.0, size, 0.5);
        let rem = span_at(dots, 80.0, size, 0.278);
        let v1 = span_at("2.42", 120.0, size, 0.5);
        let v2 = span_at("2.47", 150.0, size, 0.5);
        let row = parse_leader_row(&[label, rem, v1, v2]).expect("row");
        assert_eq!(row.label, "Cost of coal", "{dots:?}");
        assert_eq!(row.values.len(), 2);
    }
}

/// A value read as one token with the leader before it starts where its own
/// glyphs start: the leader's dots are about half a digit wide, so splitting
/// by character count would put the value's start far inside its digits.
#[test]
fn value_fused_into_a_leader_keeps_its_start() {
    const DOT: f64 = 0.278;
    const DIGIT: f64 = 0.556;
    for (dots, value, size) in [(12usize, "12.41", 7.0), (30, "103.58", 5.0), (6, "1,234", 9.0)] {
        let digits = value.chars().filter(|c| c.is_ascii_digit()).count() as f64;
        let value_w = size * (digits * DIGIT + (value.len() as f64 - digits) * DOT);
        let leader_w = size * DOT * dots as f64;
        let x0 = 100.0;
        let fused = WordTok { text: format!("{}{value}", ".".repeat(dots)), x0, x1: x0 + leader_w + value_w };
        let tail = tail_token(&fused, dots);
        assert_eq!(tail.text, value);
        let true_x0 = x0 + leader_w;
        assert!((tail.x0 - true_x0).abs() < 0.1 * value_w, "{value}: start {} vs {true_x0}", tail.x0);
    }
}

/// A row whose value cells hold dotted placeholders: the first run of dots is
/// the leader, every later one an empty cell, never a reason to reject the row.
#[test]
fn dotted_placeholder_cells_are_empty_values() {
    for (size, cells) in [(6.5, 5usize), (9.0, 3)] {
        let mut spans = vec![span_at("14", 40.0, size, 0.5), span_at("Change in stock", 40.0 + 3.0 * size, size, 0.5)];
        let first = 40.0 + 14.0 * size;
        for c in 0..cells {
            spans.push(span_at("........", first + c as f64 * 4.0 * size, size, 0.278));
        }
        spans.push(span_at("14", first + cells as f64 * 4.0 * size, size, 0.5));
        let row = parse_leader_row(&spans).expect("a placeholder row is a row");
        assert!(row.leader);
        assert_eq!(row.fills, cells - 1, "the first run is the leader");
        assert_eq!(row.values.iter().map(|v| v.text.as_str()).collect::<Vec<_>>(), ["14"]);
        assert_eq!(row.label, "14 Change in stock");
    }
}

/// A short integer set off from the label by more than a word space is the
/// row's line number; a number followed by a plain word space is label text.
#[test]
fn leading_line_number_needs_a_gap_wider_than_a_word_space() {
    for size in [6.0, 6.5, 10.0] {
        let number = |gap_em: f64| {
            let no = span_at("12", 40.0, size, 0.5);
            let label = span_at("Durable items", 40.0 + no.advance + gap_em * size, size, 0.5);
            let v = span_at("3.5", 300.0, size, 0.5);
            parse_leader_row(&[no, label, v]).expect("row").number
        };
        let n = number(1.0).expect("line number set off by one em");
        assert_eq!(n.text, "12");
        assert!(n.rest_x0 > n.center);
        assert!(number(0.25).is_none(), "a word space keeps the number in the label");
    }
    let year = [span_at("20231", 40.0, 8.0, 0.5), span_at("Total", 80.0, 8.0, 0.5), span_at("1.0", 300.0, 8.0, 0.5)];
    assert!(parse_leader_row(&year).expect("row").number.is_none(), "five digits is not a line number");
}

/// Dotted placeholders after a row's last values (cells with no figure) are
/// empty cells: the values before them stay values, never label text.
#[test]
fn dotted_placeholders_after_values_are_not_a_leader() {
    for size in [6.5, 8.0] {
        let mut spans = vec![span_at("9", 40.0, size, 0.5), span_at("Less: transfers", 40.0 + 3.0 * size, size, 0.5)];
        let first = 40.0 + 14.0 * size;
        for (c, v) in ["22.1", "-46.6"].iter().enumerate() {
            spans.push(span_at(v, first + c as f64 * 4.0 * size, size, 0.5));
        }
        for c in 2..5 {
            spans.push(span_at("........", first + c as f64 * 4.0 * size, size, 0.278));
        }
        spans.push(span_at("9", first + 5.0 * 4.0 * size, size, 0.5));
        let row = parse_leader_row(&spans).expect("row");
        assert!(!row.leader, "a fill after a value is not a leader: {row:?} {:?}", line_words(&spans));
        assert_eq!(row.fills, 3);
        assert_eq!(row.label, "9 Less: transfers");
        assert_eq!(row.values.iter().map(|v| v.text.as_str()).collect::<Vec<_>>(), ["22.1", "-46.6", "9"]);
    }
}

/// A raised footnote mark (or mark list) left on a line of its own is a mark
/// line; ordinary row text, or a mark set at row size, is not.
#[test]
fn mark_lines_are_small_short_footnote_marks() {
    let row = 8.0;
    for mark in ["2", "2,3", "a", "*"] {
        assert!(is_mark_line(&[span_at(mark, 100.0, 5.0, 0.5)], row), "{mark:?}");
    }
    assert!(!is_mark_line(&[span_at("2", 100.0, 8.0, 0.5)], row), "row-size digit");
    assert!(!is_mark_line(&[span_at("Total", 100.0, 5.0, 0.5)], row), "a word");
    assert!(!is_mark_line(&[span_at("(a)-b", 100.0, 5.0, 0.5)], row), "punctuation");
}

/// A statistical agency's cell symbols (`S` does not meet publication
/// standards, `X` not applicable) are value cells after a leader; without a
/// leader a trailing capital stays label text.
#[test]
fn statistical_cell_symbols_after_a_leader_are_values() {
    let size = 7.0;
    let label = span_at("October . . . . . . . .", 40.0, size, 0.3);
    let at = |t: &str, k: f64| span_at(t, 120.0 + k * 6.0 * size, size, 0.5);
    let row = parse_leader_row(&[label.clone(), at("257", 0.0), at("S", 1.0), at("112", 2.0), at("(X)", 3.0)])
        .expect("a leader row with symbol cells");
    let texts: Vec<&str> = row.values.iter().map(|v| v.text.as_str()).collect();
    assert_eq!(texts, ["257", "S", "112", "(X)"]);
    let plain = parse_leader_row(&[span_at("See appendix", 40.0, size, 0.5), at("D", 0.0)]).expect("plain line");
    assert!(plain.values.is_empty(), "a trailing capital without a leader is a word");
    assert!(parse_leader_row(&[label, at("257", 0.0), at("A", 1.0)]).is_none(), "other capitals are not values");
}

/// Gap, in ems, between a label and its raised footnote mark.
const MARK_GAP_EM: f64 = 0.3;

/// A raised footnote mark after the label ("Average RSE (%) ¹") before the
/// leader is label text: the leader still separates the label from the values,
/// it does not read as a dotted fill after a value.
#[test]
fn a_raised_mark_before_the_leader_keeps_the_leader() {
    let size = 7.0;
    let label = span_at("Average RSE (%)", 40.0, size, 0.5);
    // The mark stands a word gap right of the label, so it is its own token.
    let mark = Span { y: 700.0 + 0.4 * size, ..span_at("1", label.x + label.advance + MARK_GAP_EM * size, 0.7 * size, 0.5) };
    let lead_x = mark.x + mark.advance + 0.3 * size;
    let leader = span_at(". . . . . . . . . .", lead_x, size, 0.3);
    let at = |t: &str, k: f64| span_at(t, 160.0 + k * 6.0 * size, size, 0.5);
    let row = parse_leader_row(&[label, mark, leader, at("5", 0.0), at("5", 1.0), at("X", 2.0), at("8", 3.0)])
        .expect("a leader row");
    assert!(row.leader);
    let texts: Vec<&str> = row.values.iter().map(|v| v.text.as_str()).collect();
    assert_eq!(texts, ["5", "5", "X", "8"]);
}

/// A margin of error drawn as a plus-minus sign token before its value
/// (`±` `7.1`) is one value cell, like a currency sign.
#[test]
fn a_separate_plus_minus_sign_joins_its_value() {
    let size = 7.0;
    let label = span_at("Confidence interval . . . . . . . .", 40.0, size, 0.3);
    let at = |t: &str, x: f64| span_at(t, x, size, 0.5);
    let row = parse_leader_row(&[label, at("\u{b1} 3.6", 160.0), at("\u{b1}", 200.0), at("7.1", 206.0)]).expect("a leader row");
    let texts: Vec<&str> = row.values.iter().map(|v| v.text.as_str()).collect();
    assert_eq!(texts, ["\u{b1} 3.6", "\u{b1} 7.1"]);
}

/// Digit and leader-dot glyph widths, in ems, of the side-by-side fixture.
const DIGIT_EM: f64 = 0.6;
const LEADER_EM: f64 = 0.252;

/// Two leader tables set side by side share a visual line: after the left
/// row's values a second label runs into its own leader. A symbol cell there
/// does not make the fused line one leader row of five values.
#[test]
fn a_symbol_in_a_side_by_side_leader_line_is_not_a_value() {
    let size = 8.0;
    // Glyph widths in ems as drawn: digits 0.6, a dot leader run 0.252, `X`
    // 0.725. The right table's year ends 0.16 pt before its leader, so the
    // two read as one token ("1986 ......").
    let num = |t: &str, x: f64| span_at(t, x, size, DIGIT_EM);
    let dots = |x: f64| span_at(" ......", x, size, LEADER_EM);
    let line = [
        num("1947", 227.34),
        dots(246.70),
        span_at("15.1", 315.20, size, 0.525),
        span_at("X", 384.25, size, 0.725),
        num("1986", 396.05),
        dots(415.41),
        span_at("68.0", 481.03, size, 0.525),
        span_at("1.6", 544.01, size, 0.5),
    ];
    let row = parse_leader_row(&line);
    assert!(row.as_ref().map_or(true, |r| r.values.len() < 5), "{row:?}");
}

/// The side-by-side line of the test above, with the right table's leader
/// drawn apart from its year: the leader reads as a dotted fill among the
/// values, and a symbol cell still does not make the fused line one leader
/// row.
#[test]
fn a_symbol_beside_a_second_table_set_off_by_a_fill_is_not_a_value() {
    let size = 8.0;
    const LEADER_GAP_PT: f64 = 3.0;
    let num = |t: &str, x: f64| span_at(t, x, size, DIGIT_EM);
    let dots = |x: f64| span_at(" ......", x, size, LEADER_EM);
    let year_end = 396.05 + 4.0 * DIGIT_EM * size;
    let line = [
        num("1947", 227.34),
        dots(246.70),
        span_at("15.1", 315.20, size, 0.525),
        span_at("X", 384.25, size, 0.725),
        num("1986", 396.05),
        span_at(". . . . . .", year_end + LEADER_GAP_PT, size, LEADER_EM),
        span_at("68.0", 481.03, size, 0.525),
        span_at("1.6", 544.01, size, 0.5),
    ];
    let row = parse_leader_row(&line);
    assert!(row.as_ref().map_or(true, |r| r.values.len() < 5), "{row:?}");
}

/// A suppressed-value cell `(*)` after a dot leader stands for a value, as
/// `(S)` and `(NA)` do: the row keeps every cell, the symbols verbatim.
#[test]
fn suppressed_star_cells_after_a_leader_are_values() {
    for size in [6.5, 8.0] {
        let label = span_at("New car dealers . . . . . . . .", 40.0, size, 0.3);
        let at = |t: &str, k: f64| span_at(t, 130.0 + k * 6.0 * size, size, 0.5);
        let row = parse_leader_row(&[label.clone(), at("(*)", 0.0), at("(*)", 1.0), at("102,736", 2.0), at("(NA)", 3.0), at("(S)", 4.0)])
            .expect("a leader row with suppressed cells");
        let texts: Vec<&str> = row.values.iter().map(|v| v.text.as_str()).collect();
        assert_eq!(texts, ["(*)", "(*)", "102,736", "(NA)", "(S)"]);
        assert_eq!(row.label, "New car dealers");
        let plain = parse_leader_row(&[span_at("See the note", 40.0, size, 0.5), at("(*)", 0.0)]).expect("plain line");
        assert!(plain.values.is_empty(), "without a leader a trailing (*) is a note reference");
    }
}

/// A classification code (NAICS, up to six digits, or a list of codes) set
/// off from its label by more than a word space is the row's code; set a word
/// space apart, or longer than a code, it is label text.
#[test]
fn a_classification_code_set_off_from_the_label_is_the_rows_code() {
    for size in [6.5, 8.0] {
        let code = |text: &str, gap_em: f64| {
            let c = span_at(text, 20.0, size, 0.5);
            let label = span_at("New car dealers . . . . . . . .", c.x + c.advance + gap_em * size, size, 0.3);
            let v = |t: &str, k: f64| span_at(t, 200.0 + k * 6.0 * size, size, 0.5);
            parse_leader_row(&[c, label, v("(*)", 0.0), v("1,268,895", 1.0)]).expect("row").code
        };
        for text in ["44111", "452311", "4411, 4412"] {
            let c = code(text, 2.0).unwrap_or_else(|| panic!("{text:?} is a code"));
            assert_eq!(c.text, text);
            assert!(c.rest_x0 > c.center);
        }
        assert!(code("44111", 0.25).is_none(), "a word space keeps the number in the label");
        assert!(code("4411234", 2.0).is_none(), "seven digits is not a code");
        assert!(code("4,411", 2.0).is_none(), "a thousands separator makes a value, not a code list");
    }
}

/// A dot run too short to be a leader that ends a label after a space, or an
/// ellipsis glyph run fused to its last word, is leader residue, never label
/// text; a closing abbreviation period is the label's own.
#[test]
fn a_dot_tail_ending_a_label_is_dropped() {
    let size = 7.0;
    let v = |t: &str, k: f64| span_at(t, 150.0 + k * 6.0 * size, size, 0.5);
    for (label, want) in [
        ("Total (excl. parts) \u{2026}", "Total (excl. parts)"),
        ("Auto & other motor veh. dealers .", "Auto & other motor veh. dealers"),
        ("Retail stores\u{2026}", "Retail stores"),
        ("Total expend.", "Total expend."),
    ] {
        let row = parse_leader_row(&[span_at(label, 40.0, size, 0.4), v("5,822,426", 0.0), v("5.8", 1.0)]).expect("row");
        assert_eq!(row.label, want, "{label:?}");
        assert_eq!(row.values.len(), 2);
    }
}

/// Guard: a label that is nothing but an ellipsis glyph keeps it: dropping
/// it would leave the row without a label, and its values out of the table.
#[test]
fn a_label_of_an_ellipsis_only_is_kept() {
    let size = 7.0;
    let v = |t: &str, k: f64| span_at(t, 150.0 + k * 6.0 * size, size, 0.5);
    let row = parse_leader_row(&[span_at("\u{2026}", 40.0, size, 0.4), v("5,822,426", 0.0), v("5.8", 1.0)]).expect("row");
    assert_eq!(row.label, "\u{2026}");
    assert_eq!(row.values.len(), 2);
}
