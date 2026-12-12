// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A table-of-contents entry's page number after its dot leader.
//!
//! A producer often draws a TOC leader as one run spread with letter-spacing
//! (`Tc`). The run's bare glyph advance then ends several em before the
//! right-aligned page number, so the wide-gap hard break took the number for a
//! separate column and put it on a line of its own. A lone page number that
//! follows a dot leader on the same baseline belongs to the entry.
//!
//! A leader followed by several values is a statistical row (see
//! [`crate::layout::tables::leader_table`]) and keeps its split: the remainder
//! must be one visual segment holding one page number.

use super::split_hard_breaks;
use crate::layout::glyph_stream::Span;
use crate::layout::tables::{is_dot, leader_run};
use crate::reflow::trim_trailing_markup;

/// Roman-numeral letters of front-matter page numbers (i .. l).
const ROMAN_PAGE_CHARS: &str = "ivxlIVXL";

/// Most dots of an ellipsis (`. . . .`, a sentence's full stop and omission
/// mark). A line ending on a bare leader with no page number after it must
/// carry more than this to read as a TOC leader rather than prose.
const MAX_ELLIPSIS_DOTS: usize = 4;

/// Whether `c` may sit in a leader: a dot glyph or a space between dots.
fn is_leader_char(c: char) -> bool {
    is_dot(c) || c == ' '
}

/// Whether `text` is a page number: arabic digits, or a roman numeral.
fn is_page_number_token(text: &str) -> bool {
    !text.is_empty()
        && (text.chars().all(|c| c.is_ascii_digit()) || text.chars().all(|c| ROMAN_PAGE_CHARS.contains(c)))
}

/// Whether `text` ends with a dot leader (the engine's leader definition,
/// [`leader_run`], applied to its trailing run of dots and spaces).
fn ends_with_leader(text: &str) -> bool {
    leader_run(trailing_leader_chars(text)).is_some()
}

/// The trailing run of dots and spaces of `text` (trailing blanks trimmed).
fn trailing_leader_chars(text: &str) -> &str {
    let text = text.trim_end();
    let tail_start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_leader_char(*c))
        .last()
        .map_or(text.len(), |(i, _)| i);
    &text[tail_start..]
}

/// Whether `text` ends with a dot leader longer than an ellipsis.
fn ends_with_long_leader(text: &str) -> bool {
    let tail = trailing_leader_chars(text);
    ends_with_leader(text) && tail.chars().filter(|c| is_dot(*c)).count() > MAX_ELLIPSIS_DOTS
}

/// Whether a rendered output line ends a TOC entry: on a dot leader longer
/// than an ellipsis (prose may end a sentence on `. . . .`), or on a dot
/// leader and its page number (`Title . . . . 5`). Such a line is complete
/// and takes no wrapped continuation.
pub(crate) fn is_leader_entry_text(line: &str) -> bool {
    let t = trim_trailing_markup(line);
    if ends_with_long_leader(t) {
        return true;
    }
    let Some((head, last)) = t.rsplit_once(char::is_whitespace) else {
        return false;
    };
    is_page_number_token(last) && ends_with_leader(head)
}

/// Whether the wide gap between `left` and `right` separates a TOC entry's
/// leader from its page number: `left` ends with a dot leader and `right` is
/// exactly one visual segment holding one page number.
pub(crate) fn keeps_leader_page_number(left: &[Span], right: &[Span]) -> bool {
    // Cheap reject first: the renderer asks this at every word gap.
    let last_visible = left.iter().rev().map(|s| s.text.trim_end()).find(|t| !t.is_empty());
    if !last_visible.and_then(|t| t.chars().last()).is_some_and(is_leader_char) {
        return false;
    }
    let text: String = left.iter().map(|s| s.text.as_str()).collect();
    if !ends_with_leader(&text) {
        return false;
    }
    if split_hard_breaks(right, None).len() != 1 {
        return false;
    }
    let text: String = right.iter().map(|s| s.text.as_str()).collect();
    is_page_number_token(text.trim())
}
