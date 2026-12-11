// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Guards of `drop_padding_on_ink`: which whitespace spans on top of the
//! previous run's last glyph are a cell's padding (dropped) and which are a
//! real separator (kept). All geometry is synthetic.

use super::drop_padding_on_ink;
use super::super::Span;

/// Body size and the advance of one glyph at that size.
const SIZE: f64 = 7.0;
const GLYPH: f64 = 3.9;
/// How far right of a glyph's origin the padding space starts.
const INTO_GLYPH: f64 = 0.16;

fn span(x: f64, text: &str, advance: f64) -> Span {
    Span {
        text: text.to_string(),
        x,
        y: 100.0,
        size: SIZE,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    }
}

fn texts(line: &[Span]) -> Vec<&str> {
    line.iter().map(|s| s.text.as_str()).collect()
}

/// `3` then a padding space starting just inside it, then `80.9` at `3`'s
/// advance: the space is padding and goes.
#[test]
fn padding_inside_a_glyph_before_the_rest_of_the_value_is_dropped() {
    let mut line = vec![span(0.0, "3", GLYPH), span(INTO_GLYPH, " ", GLYPH / 2.0), span(GLYPH, "80.9", 4.0 * GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["3", "80.9"]);
}

/// A space before more whitespace (a leader that opens with a space) is the
/// gap before that leader, not padding: it stays.
#[test]
fn a_space_before_a_run_that_opens_with_whitespace_stays() {
    let mut line = vec![span(0.0, " .", 2.0 * GLYPH), span(GLYPH + INTO_GLYPH, " ", GLYPH / 2.0), span(2.0 * GLYPH, " . . .", 6.0 * GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), [" .", " ", " . . ."]);
}

/// A space before a run that starts a word gap or more past the previous
/// run's end separates two words: it stays.
#[test]
fn a_space_before_a_distant_run_stays() {
    let mut line = vec![span(0.0, "7", GLYPH), span(INTO_GLYPH, " ", GLYPH / 2.0), span(GLYPH + SIZE, "12", 2.0 * GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["7", " ", "12"]);
}

/// A run whose stated advance reaches well past the next run's start is
/// wider than its ink; a space judged against its "last glyph" is the word
/// space before that next run, and it stays.
#[test]
fn a_space_on_a_run_that_overruns_the_next_run_stays() {
    let mut line = vec![span(0.0, "ab", 3.0 * GLYPH), span(2.0 * GLYPH, " ", GLYPH / 2.0), span(2.0 * GLYPH + 1.0, "cd", 2.0 * GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["ab", " ", "cd"]);
}

/// The last glyph of a long run is not placed closely enough by its stated
/// advance: a space on it stays.
#[test]
fn a_space_on_the_last_glyph_of_a_long_run_stays() {
    let mut line = vec![span(0.0, "word", 4.0 * GLYPH), span(3.0 * GLYPH + INTO_GLYPH, " ", GLYPH / 2.0), span(4.0 * GLYPH, "s", GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["word", " ", "s"]);
}

/// A run that ends in its own trailing space has no ink there: a space on
/// that trailing space is a separator, and it stays.
#[test]
fn a_space_on_a_trailing_space_stays() {
    let mut line = vec![span(0.0, "15 ", 3.0 * GLYPH), span(2.0 * GLYPH + INTO_GLYPH, " ", GLYPH / 2.0), span(3.0 * GLYPH, "25", 2.0 * GLYPH)];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["15 ", " ", "25"]);
}

/// A space a separate object draws at the pen a hair before a short word's
/// stated end (a rounded text matrix, a slight negative tracking) sits in the
/// second half of the last glyph, where a word space follows it: it is the
/// separator before a tightly set next word, and it stays.
#[test]
fn a_space_in_the_second_half_of_the_last_glyph_stays() {
    const LATE_IN_GLYPH: f64 = 0.8;
    let mut line = vec![
        span(0.0, "of", 2.0 * GLYPH),
        span(GLYPH + LATE_IN_GLYPH * GLYPH, " ", GLYPH / 2.0),
        span(2.0 * GLYPH + INTO_GLYPH, "the", 3.0 * GLYPH),
    ];
    drop_padding_on_ink(&mut line);
    assert_eq!(texts(&line), ["of", " ", "the"]);
}
