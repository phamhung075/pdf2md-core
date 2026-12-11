// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Where `wide_word_spaced_pieces` cuts a run, and where it keeps it whole.

use super::wide_word_spaced_pieces;
use crate::text_extract::resolve_codec;
use lopdf::{dictionary, Document};

/// Font size of the run, in text space units, and the `Tz` factor.
const FONT_EM: f64 = 10.0;
const HZ: f64 = 1.0;
/// Justification word spacing (a fifth of an em) and a column-sized one
/// (five ems), as `Tw` values.
const JUSTIFY_TW: f64 = 0.2 * FONT_EM;
const COLUMN_TW: f64 = 5.0 * FONT_EM;

fn win_ansi_codec() -> crate::text_extract::Codec {
    let font = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    };
    resolve_codec(&Document::with_version("1.7"), &font).expect("a simple font codec")
}

#[test]
fn a_column_sized_word_spacing_cuts_after_each_leading_space() {
    let codec = win_ansi_codec();
    assert_eq!(wide_word_spaced_pieces(&codec, b" 589.2", COLUMN_TW, HZ, FONT_EM), Some(vec![1, 5]));
    assert_eq!(wide_word_spaced_pieces(&codec, b"a  b c", COLUMN_TW, HZ, FONT_EM), Some(vec![3, 2, 1]));
}

#[test]
fn justification_word_spacing_keeps_the_run_whole() {
    let codec = win_ansi_codec();
    assert_eq!(wide_word_spaced_pieces(&codec, b"a b c", JUSTIFY_TW, HZ, FONT_EM), None);
    assert_eq!(wide_word_spaced_pieces(&codec, b"589.2", COLUMN_TW, HZ, FONT_EM), None, "no space to cut at");
}

mod starts_on_earlier_ink_tests {
    //! Which earlier spans a column-sized `Tw` run is read against: a run is
    //! cut only when its start lies on the ink of a cell drawn just before it
    //! on its line, left of where its first word lands.

    use super::super::super::tests_common::{pdf_page_with, rl, walk_page};
    use super::super::super::Span;
    use super::super::{starts_on_earlier_ink, LOOKBACK_SPANS};
    use lopdf::content::Operation;
    use lopdf::Object;

    /// Body size, a glyph advance at that size and a baseline.
    const SIZE: f64 = 10.0;
    const GLYPH: f64 = 6.0;
    const BASELINE: f64 = 100.0;
    /// Where the earlier cell starts and where the run's first word lands.
    const CELL_X: f64 = 50.0;
    const INK_X: f64 = 120.0;

    fn span(x: f64, y: f64, text: &str) -> Span {
        Span {
            text: text.to_string(),
            x,
            y,
            size: SIZE,
            advance: GLYPH * text.chars().count() as f64,
            word_advance: GLYPH * text.chars().count() as f64,
            is_bold: false,
            is_italic: false,
            is_underline: false,
            is_vertical: false,
        }
    }

    /// A start inside `1,281.7` (50..92) is on its ink.
    #[test]
    fn a_start_inside_an_earlier_cell_is_on_its_ink() {
        let spans = [span(CELL_X, BASELINE, "1,281.7")];
        assert!(starts_on_earlier_ink(&spans, (CELL_X + 2.0 * GLYPH, BASELINE), INK_X));
    }

    /// A start in the blank after the cell is clear of it.
    #[test]
    fn a_start_past_an_earlier_cell_is_clear() {
        let spans = [span(CELL_X, BASELINE, "-")];
        assert!(!starts_on_earlier_ink(&spans, (CELL_X + 3.0 * GLYPH, BASELINE), INK_X));
    }

    /// A contents line's page number drawn at the pen right where its leader
    /// ends starts against the leader.
    #[test]
    fn a_start_at_the_pen_end_of_earlier_text_counts() {
        let leader = span(CELL_X, BASELINE, " ......");
        let end = leader.x + leader.advance;
        assert!(starts_on_earlier_ink(&[leader], (end, BASELINE), INK_X));
    }

    /// The pen of a tracked leader ends past its glyphs (`Tc` after each dot):
    /// a run starting there starts against it too.
    #[test]
    fn a_start_at_the_tracked_pen_end_counts() {
        const TRACKING: f64 = 2.0;
        let mut leader = span(CELL_X, BASELINE, " ......");
        leader.word_advance = leader.advance + TRACKING * leader.text.chars().count() as f64;
        let end = leader.x + leader.word_advance;
        assert!(starts_on_earlier_ink(&[leader], (end, BASELINE), INK_X));
    }

    /// The same x on the line above is another row's cell.
    #[test]
    fn a_cell_on_another_baseline_does_not_count() {
        let spans = [span(CELL_X, BASELINE + SIZE, "1,281.7")];
        assert!(!starts_on_earlier_ink(&spans, (CELL_X + 2.0 * GLYPH, BASELINE), INK_X));
    }

    /// Padding spaces under the start are not a cell.
    #[test]
    fn a_whitespace_span_is_not_ink() {
        let spans = [span(CELL_X, BASELINE, "       ")];
        assert!(!starts_on_earlier_ink(&spans, (CELL_X + 2.0 * GLYPH, BASELINE), INK_X));
    }

    /// A cell that starts right of where the first word lands is a later
    /// column the run does not reach past.
    #[test]
    fn a_cell_right_of_the_first_word_does_not_count() {
        let spans = [span(INK_X + GLYPH, BASELINE, "1,281.7")];
        assert!(!starts_on_earlier_ink(&spans, (INK_X - GLYPH, BASELINE), INK_X));
    }

    /// Only the last spans in drawing order are consulted.
    #[test]
    fn a_cell_drawn_long_before_is_not_consulted() {
        let mut spans = vec![span(CELL_X, BASELINE, "1,281.7")];
        spans.extend((0..LOOKBACK_SPANS).map(|i| span(CELL_X, BASELINE - SIZE * (i + 1) as f64, "9")));
        assert!(!starts_on_earlier_ink(&spans, (CELL_X + 2.0 * GLYPH, BASELINE), INK_X));
        spans.pop();
        assert!(starts_on_earlier_ink(&spans, (CELL_X + 2.0 * GLYPH, BASELINE), INK_X));
    }

    /// Courier text at `SIZE`: `[Tw] (text) Tj` at `x`.
    fn show(x: f64, tw: f64, text: &str) -> Vec<Operation> {
        vec![
            Operation::new("Tm", vec![rl(1.0), rl(0.0), rl(0.0), rl(1.0), rl(x), rl(BASELINE)]),
            Operation::new("Tw", vec![rl(tw)]),
            Operation::new("Tj", vec![Object::string_literal(text.to_string())]),
        ]
    }

    fn walk(cells: &[(f64, f64, &str)]) -> Vec<(String, f64)> {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
        ];
        for &(x, tw, text) in cells {
            ops.extend(show(x, tw, text));
        }
        ops.push(Operation::new("ET", vec![]));
        let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 400.0, 200.0]);
        walk_page(&doc, page_id).0.into_iter().map(|s| (s.text, s.x)).collect()
    }

    /// Five ems of word spacing.
    const COLUMN_TW: f64 = 5.0 * SIZE;

    /// `( 13.1)` drawn from the blank after a `-` cell stays one span at its
    /// start, where it already reads in its own column.
    #[test]
    fn a_wide_spaced_run_clear_of_the_previous_cell_stays_whole() {
        let spans = walk(&[(CELL_X, 0.0, "-"), (CELL_X + 3.0 * GLYPH, COLUMN_TW, " 13.1")]);
        assert_eq!(spans.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["-", " 13.1"]);
    }

    /// `( 589.2)` drawn from inside `1,281.7` reads at its value.
    #[test]
    fn a_wide_spaced_run_on_the_previous_cell_reads_at_its_value() {
        let start = CELL_X + 2.0 * GLYPH;
        let spans = walk(&[(CELL_X, 0.0, "1,281.7"), (start, COLUMN_TW, " 589.2")]);
        let value = spans.iter().find(|s| s.0 == "589.2").unwrap_or_else(|| panic!("value span: {spans:?}"));
        assert!((value.1 - (start + GLYPH + COLUMN_TW)).abs() < 0.01, "at its glyphs: {spans:?}");
    }

    /// Text set upward (`0 1 -1 0 Tm`): its baselines are vertical, so the
    /// horizontal on-ink test means nothing there, and a column-sized `Tw`
    /// run beside an earlier vertical run stays whole.
    #[test]
    fn a_vertical_run_is_not_cut() {
        let up = |x: f64, tw: f64, text: &str| {
            vec![
                Operation::new("Tm", vec![rl(0.0), rl(1.0), rl(-1.0), rl(0.0), rl(x), rl(BASELINE)]),
                Operation::new("Tw", vec![rl(tw)]),
                Operation::new("Tj", vec![Object::string_literal(text.to_string())]),
            ]
        };
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), rl(SIZE)]),
        ];
        ops.extend(up(CELL_X, 0.0, "1,281.7"));
        ops.extend(up(CELL_X + SIZE, COLUMN_TW, " 589.2"));
        ops.push(Operation::new("ET", vec![]));
        let (doc, page_id) = pdf_page_with(ops, None, None, [0.0, 0.0, 400.0, 200.0]);
        let texts: Vec<String> = walk_page(&doc, page_id).0.into_iter().map(|s| s.text).collect();
        assert_eq!(texts, ["1,281.7", " 589.2"]);
    }
}
