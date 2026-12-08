// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Geometric wraps on a word hyphen (`-`, U+2010, U+2011) before a capital
//! or a digit: `Bourgogne‑` / `Franche‑Comté`, `États‑` / `Unis`, `2015‑` /
//! `2018`. The reflow only de-hyphenates before a lowercase fragment, so this
//! join belongs to the geometric wrap join, which knows the line is a wrap: it
//! keeps the hyphen and joins with no space. All text is synthetic.

use super::*;

const ALL_HYPHENS: [char; 3] = ['-', '\u{2010}', '\u{2011}'];

fn wrapped(first: &str, tail: &str) -> Vec<Vec<Span>> {
    let r = measure();
    after_preamble(700.0, vec![
        justified("A summary of the developments in the four broad categories of", LEFT, 700.0, r),
        justified(first, LEFT, 700.0 - PITCH, r),
        ragged(tail, LEFT, 700.0 - 2.0 * PITCH),
    ])
}

#[test]
fn hyphen_wrap_before_a_capital_or_digit_joins_tight() {
    for h in ALL_HYPHENS {
        for (first, tail, joined) in [
            (format!("the developments in the four broad categories of Bourgogne{h}"),
             format!("Franche{h}Comté and the Grand Est region."),
             format!("of Bourgogne{h}Franche{h}Comté and the Grand Est")),
            (format!("the developments in the four broad categories behind the États{h}"),
             "Unis, the Swiss economy spends more.".to_string(),
             format!("behind the États{h}Unis, the Swiss")),
            (format!("the developments in the four broad categories over the years 2015{h}"),
             "2018, against 42 % before.".to_string(),
             format!("the years 2015{h}2018, against")),
        ] {
            let lines = wrapped(&first, &tail);
            for out in [convert(&lines), convert_plain(&lines)] {
                assert!(out.contains(&joined), "U+{:04X} wrap before {tail:?}: {out:?}", h as u32);
            }
        }
    }
}

#[test]
fn a_spaced_hyphen_at_a_line_end_is_not_joined_tight() {
    // A free-standing `-` (a separator, not a word hyphen) never glues the
    // next line onto itself.
    let lines = wrapped(
        "the developments in the four broad categories of vulnerabilities -",
        "Annual report of the board.",
    );
    for out in [convert(&lines), convert_plain(&lines)] {
        assert!(!out.contains("-Annual"), "spaced hyphen glued tight: {out:?}");
    }
}
