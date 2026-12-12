// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Letter-case cues shared by the line classifier and the Markdown reflow, so
//! both agree on when a line is the text above it running on.

/// True when the first letter of `text` is lowercase: the line runs on from
/// the one above it. Leading figures, punctuation and markup are skipped, so
/// `2022 and 2023` opens lowercase while `2. Overview` does not.
pub(crate) fn opens_lowercase(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_lowercase)
}

/// True when `text` ends one sentence and starts another inside it: a word in
/// lowercase (or a closing bracket or quote) followed by `.`, `!` or `?`, a
/// space, and an uppercase letter (`... in hausse. Les ...`). An abbreviation
/// or number such as `Figure I.17` or `U.S. Households` does not count: the
/// letter before its point is uppercase or the point is not followed by a
/// space.
pub(crate) fn holds_sentence_break(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.windows(4).any(|w| {
        (w[0].is_lowercase() || matches!(w[0], ')' | '"' | '\'' | '»'))
            && matches!(w[1], '.' | '!' | '?')
            && w[2].is_whitespace()
            && w[3].is_uppercase()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_letter_decides_the_case() {
        assert!(opens_lowercase("2022 and 2023"));
        assert!(opens_lowercase("**supporting** MSME"));
        assert!(!opens_lowercase("2. Overview"));
        assert!(!opens_lowercase("2023"));
    }

    #[test]
    fn a_sentence_break_needs_a_lowercase_word_before_its_point() {
        assert!(holds_sentence_break("globally. The emergence of"));
        assert!(holds_sentence_break("enterprises (SMEs). Progress has"));
        assert!(!holds_sentence_break("Figure I.17 Top enterprises"));
        assert!(!holds_sentence_break("of U.S. Households in 2024"));
        assert!(!holds_sentence_break("rose 2.5 percent"));
        // A point inside a web address is not followed by a space.
        assert!(!holds_sentence_break("fDi Markets (www.fDiMarkets.com)"));
    }
}
