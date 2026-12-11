// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Continuation cues: the words a table's caption or title block carries when
//! the table runs on from (or onto) another page. One list serves the caption
//! reader ([`super::caption`]) and the title-block rule
//! ([`super::title_block`]).
//!
//! The list covers English, French, Spanish, Portuguese, Italian, German,
//! Danish/Norwegian and Dutch forms. A word missing from it only leaves a
//! continuation page to the other merge rules (same header, same caption).

/// Continuation cue words, lower-cased, accents kept and unaccented spellings
/// listed too. A cue may close the table's first page ("--Continues") or
/// open its continuation ("—continued", "(Concluded)", "(suite)",
/// "(continuación)", "(Fortsetzung)", "(Forts.)", "(vervolg)").
const CONTINUATION_CUES: [&str; 18] = [
    "continued",
    "continues",
    "concluded",
    "cont",
    "contd",
    "suite",
    "continuación",
    "continuacion",
    "continúa",
    "continua",
    "continuação",
    "continuacao",
    "continuazione",
    "segue",
    "seguito",
    "fortsetzung",
    "forts",
    "vervolg",
];

/// Whether `word` (any case) is a continuation cue.
pub(super) fn is_cue_word(word: &str) -> bool {
    let w = word.to_lowercase();
    CONTINUATION_CUES.contains(&w.as_str())
}

/// Whether a word of `line`, split at every non-letter so markup and dashes
/// around it do not hide it ("(levels)—continued", "--continues</u>"), is a
/// continuation cue.
pub(super) fn has_continuation_cue(line: &str) -> bool {
    line.split(|c: char| !c.is_alphabetic()).any(is_cue_word)
}
