// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A bold heading wrapped onto lines that open in lowercase: which of the
//! lines under a heading are the same title running on.

use super::*;
use crate::text_case::{holds_sentence_break, opens_lowercase};

/// Largest relative size difference between a heading's lines for a lowercase
/// line under it to read as the same heading wrapped (one size class).
const HEADING_WRAP_SIZE_TOL: f64 = 0.05;

/// Most lines a heading takes in after its first: a title wraps over three
/// lines at most, while a bold lead paragraph in the title size runs on for
/// many more and must not be read whole as one heading.
const MAX_HEADING_WRAP_LINES: u8 = 2;

/// True when `line` is a wrapped line of the bold heading `prev`: it opens in
/// lowercase (so [`detect_heading_level`]'s lowercase guard refused it on its
/// own), sits directly under the heading's last line, and is bold in the
/// heading's own size class. A lowercase line in any other size or weight is
/// the text under the heading. A regular-weight heading is graded on size
/// alone, the weakest cue, and a larger lead paragraph shares it; so only a
/// bold title pulls its wrapped lines in. A title holds no sentence break and
/// wraps over few lines, so a line that starts a new sentence, or one past
/// [`MAX_HEADING_WRAP_LINES`], is a bold paragraph running on instead.
pub(super) fn continues_heading(prev: &HeadingLine, line: &[Span], sized: &[&Span]) -> bool {
    let text = line_text(sized);
    let size = sized.iter().map(|s| s.size).fold(0.0f64, f64::max);
    prev.wraps < MAX_HEADING_WRAP_LINES
        && opens_lowercase(&text)
        && !holds_sentence_break(&text)
        && prev.bold
        && line_is_bold(sized)
        && (size - prev.size).abs() <= HEADING_WRAP_SIZE_TOL * prev.size
        && directly_under(prev, line, size)
}

/// The line's text with a space wherever its glyph runs are a word gap apart,
/// so a sentence break between two runs is seen.
fn line_text(sized: &[&Span]) -> String {
    let mut text = String::new();
    let mut prev_end: Option<f64> = None;
    for s in sized {
        if prev_end.is_some_and(|end| s.x - end > WORD_GAP_EM * s.size.max(0.1)) && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        text.push_str(&s.text);
        prev_end = Some(s.x + s.word_advance);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::structural_tests_common::*;
    use super::*;

    fn title() -> HeadingLine {
        HeadingLine { level: 3, size: 9.0, bold: true, x0: 42.0, x1: 300.0, y: 700.0, wraps: 0 }
    }

    /// Two bold 9pt glyph runs one line under the title, a word gap apart and
    /// with no space glyph between them.
    fn two_runs(first: &str, second: &str) -> Vec<Span> {
        let mut a = word(first, 42.0, 9.0, true);
        let mut b = word(second, 42.0 + a.word_advance + 3.0, 9.0, true);
        a.y = 690.0;
        b.y = 690.0;
        vec![a, b]
    }

    #[test]
    fn a_sentence_break_between_glyph_runs_ends_the_heading() {
        let line = two_runs("en hausse.", "Les cotisations");
        let sized: Vec<&Span> = line.iter().collect();
        assert!(!continues_heading(&title(), &line, &sized));
        let line = two_runs("en hausse", "des cotisations");
        let sized: Vec<&Span> = line.iter().collect();
        assert!(continues_heading(&title(), &line, &sized), "control: the same runs without a break continue the title");
    }
}
