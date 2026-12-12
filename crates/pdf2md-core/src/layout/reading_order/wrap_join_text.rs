// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Text-side vetoes for the geometric wrap join (`wrap_join`): line shapes
//! that sit on the page exactly like a wrapped continuation but are not one
//! (a dot-leader row, a `Source:` label, a numbered note after a sentence, a
//! figure title over its note), and the boundaries the paragraph reflow owns
//! (a trailing hyphen or colon, a continuation opening on `, ; . )`).

use super::is_leader_entry_text;
use super::wrap_join::MIN_WRAP_WORDS;

/// A run of this many leader dots marks a table-of-contents / index row.
const LEADER_DOTS: &str = "....";

/// A bare note number has at most this many digits (a year is not a note).
const MAX_NOTE_DIGITS: usize = 3;

/// Caption labels (lowercased) that open a figure/table title line when
/// followed by a number.
const CAPTION_LABELS: &[&str] = &["figure", "fig.", "fig", "table", "chart", "exhibit", "box", "map", "tableau"];

/// Sentence terminators after which a full line may still be a paragraph's
/// last line.
const SENTENCE_END: &[char] = &['.', '!', '?', ';', '»', '"', '\u{201d}'];

/// Whether the text of the output line ending `out` may take a continuation
/// here: a trailing wrap hyphen (`WRAP_HYPHENS`) or colon is left to the reflow pass (it owns
/// de-hyphenation evidence and label handling), as is a continuation opening
/// on `, ; . )` (its spacing rule lives there too). After a sentence end the
/// full line may simply be a paragraph's last line, so the next line must read
/// as running text itself (not a short label such as a name or a title).
///
/// Never joined either: a dot-leader row (table of contents, index; a whole
/// entry whose leader is spaced, `Title . . . 5`, included) and a line
/// opening on a label (`Source:`, `Note:`). After a sentence end, a line
/// opening on an enumerator (`[4]`, `(2)`, `3.`) starts a new note or item.
/// A figure/table title line is not continued by a line opening on a capital
/// or digit: that is the caption's note, set in the same face as the title —
/// unless both lines carry the same whole-line emphasis (a bold title wrap).
pub(super) fn text_allows_join(last_line: &str, next: &str) -> bool {
    let tail = crate::reflow::trim_trailing_markup(last_line);
    let Some(end) = tail.chars().last() else {
        return false;
    };
    let opens_ok = crate::reflow::first_visible_char(next)
        .is_some_and(|c| !matches!(c, ',' | ';' | '.' | ')'));
    let first_word = next.split_whitespace().next().unwrap_or("");
    let label = crate::reflow::trim_trailing_markup(first_word).ends_with(':');
    let leader = last_line.contains(LEADER_DOTS) || next.contains(LEADER_DOTS) || is_leader_entry_text(last_line);
    let after_sentence_ok = !SENTENCE_END.contains(&end)
        || (next.split_whitespace().count() >= MIN_WRAP_WORDS && !is_enumerator(first_word));
    let wrapper = crate::reflow::whole_line_wrapper(last_line);
    let caption_ok = !is_caption_start(last_line)
        || crate::reflow::first_visible_char(next).is_some_and(|c| c.is_lowercase())
        || (wrapper.is_some() && wrapper == crate::reflow::whole_line_wrapper(next));
    let hyphen_ok = !crate::reflow::is_wrap_hyphen(end) || closed_hyphen_wrap(last_line, next);
    hyphen_ok && end != ':' && opens_ok && !label && !leader && after_sentence_ok && caption_ok
}

/// Whether a wrap lands on a word hyphen (`WRAP_HYPHENS`) right after a letter
/// or digit and the next line opens on a capital or a digit
/// (`Bourgogne‑` / `Franche‑Comté`, `2015‑` / `2018`). That is a compound or a
/// range broken at its hyphen, never a fragment to de-hyphenate (the reflow
/// only fuses a lowercase fragment), so the geometric join owns it: the hyphen
/// is kept and the lines are joined with no space. A hyphen inside trailing
/// emphasis (`**Haute‑**`) is left alone: a tight join would break the markup.
pub(super) fn closed_hyphen_wrap(last_line: &str, next: &str) -> bool {
    let mut rev = last_line.trim_end().chars().rev();
    rev.next().is_some_and(crate::reflow::is_wrap_hyphen)
        && rev.next().is_some_and(char::is_alphanumeric)
        && crate::reflow::first_visible_char(next).is_some_and(|c| c.is_uppercase() || c.is_numeric())
}

/// `[4]`, `(2)`, `3.`, `3)`, `a.` style note / item markers.
fn is_enumerator(word: &str) -> bool {
    let inner = word
        .strip_prefix('[')
        .and_then(|w| w.strip_suffix(']'))
        .or_else(|| word.strip_prefix('(').and_then(|w| w.strip_suffix(')')))
        .or_else(|| word.strip_suffix('.'))
        .or_else(|| word.strip_suffix(')'));
    inner.is_some_and(|i| {
        !i.is_empty()
            && (i.chars().all(|c| c.is_ascii_digit())
                || (i.chars().count() == 1 && i.chars().all(|c| c.is_ascii_lowercase())))
    })
}

/// Whether `line` opens with a caption label followed by a number
/// (`Figure 4.1.`, `Table 2`, `**Chart 3**`).
fn is_caption_start(line: &str) -> bool {
    let mut words = line.split_whitespace().map(|w| w.trim_matches(|c: char| c == '*' || c == '_'));
    let label = words.next().unwrap_or("").to_lowercase();
    CAPTION_LABELS.contains(&label.as_str())
        && words.next().and_then(|w| w.chars().next()).is_some_and(|c| c.is_ascii_digit())
}

/// Whether `line` opens on a note number (`12 See ...`, `[3] ...`, `4. ...`,
/// or a rendered superscript `$^{5}$`), whose continuation lines may hang
/// under the note text.
pub(super) fn opens_with_note_marker(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    first.starts_with("$^{")
        || is_enumerator(first)
        || (!first.is_empty() && first.len() <= MAX_NOTE_DIGITS && first.chars().all(|c| c.is_ascii_digit()))
}
