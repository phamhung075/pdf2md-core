// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Marked-content `/ActualText` substitution (PDF 32000-1 §14.9.4).
//!
//! A `BDC` whose property list carries `/ActualText` declares the text that
//! everything drawn up to the matching `EMC` stands for. Producers rely on it
//! when the font's own decoding is not the printed text: a subset whose
//! `/ToUnicode` maps a capital glyph's code to the lowercase letter (the glyph
//! was first met in all-caps styled lowercase text) wraps every genuine
//! capital in `/Span <</ActualText (R)>> BDC (R) Tj EMC`. pdfium's text page
//! honours the replacement the same way.
//!
//! Both text walkers share this tracker: the first text show inside the
//! outermost active span is replaced by the span's text, later shows in the
//! same span emit nothing. A span whose replacement holds no visible character
//! (a producer's tab standing in for a drawn space), or whose glyphs are only
//! blanks (a tab leader's `.` over the space before its dots), is ignored so
//! the glyphs' own decoding — and the printed word gap — stands.

use super::*;

/// Bound on tracked marked-content nesting so a malformed stream cannot grow
/// the stack without limit; deeper sequences are only counted for `EMC`
/// balancing.
const MAX_MARKED_CONTENT_DEPTH: usize = 64;

/// UTF-16BE and UTF-8 byte-order marks that open a PDF text string.
const UTF16BE_BOM: [u8; 2] = [0xFE, 0xFF];
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Replacement text of one open marked-content sequence.
struct ActiveText {
    text: String,
    emitted: bool,
}

/// Tracks open marked-content sequences and their `/ActualText` replacements
/// across one content stream.
#[derive(Default)]
pub(crate) struct ActualTextTracker {
    /// One entry per open sequence; `Some` only for the outermost sequence
    /// carrying a usable replacement (a nested one is covered by it).
    stack: Vec<Option<ActiveText>>,
    /// Sequences opened past [`MAX_MARKED_CONTENT_DEPTH`].
    overflow: usize,
}

impl ActualTextTracker {
    /// Update the open-sequence stack for a `BMC` / `BDC` / `EMC` operator;
    /// every other operator is ignored. `chain` resolves a named property list
    /// (`/Tag /Name BDC`) through the resources' `/Properties`.
    pub(crate) fn observe(&mut self, doc: &Document, chain: &[&Dictionary], op: &Operation) {
        match op.operator.as_str() {
            "BMC" => self.open(None),
            "BDC" => {
                let text = if self.active().is_some() {
                    None
                } else {
                    op.operands
                        .get(1)
                        .and_then(|props| property_list(doc, chain, props))
                        .and_then(|d| replacement_text(doc, d))
                };
                self.open(text.map(|text| ActiveText { text, emitted: false }));
            }
            "EMC" => {
                if self.overflow > 0 {
                    self.overflow -= 1;
                } else {
                    self.stack.pop();
                }
            }
            _ => {}
        }
    }

    fn open(&mut self, entry: Option<ActiveText>) {
        if self.stack.len() < MAX_MARKED_CONTENT_DEPTH {
            self.stack.push(entry);
        } else {
            self.overflow += 1;
        }
    }

    fn active(&mut self) -> Option<&mut ActiveText> {
        self.stack.iter_mut().find_map(|e| e.as_mut())
    }

    /// Rewrite the decoded text of one text show drawn at the current point:
    /// the span's replacement for its first visible show, nothing for the
    /// rest. Returns `false` when the text is left untouched: no replacement is
    /// active, or the show draws only blank glyphs before the replacement was
    /// emitted (a tab leader's `.` over its blank: the printed gap stands).
    pub(crate) fn rewrite(&mut self, decoded: &mut String) -> bool {
        let Some(active) = self.active() else {
            return false;
        };
        if !active.emitted && decoded.trim().is_empty() {
            return false;
        }
        decoded.clear();
        if !active.emitted {
            active.emitted = true;
            decoded.push_str(&active.text);
        }
        true
    }

    /// [`Self::rewrite`] for a walker that appends straight to `out`: the text
    /// appended since `start` is replaced, keeping the leading whitespace a
    /// walker inserted as a separator before the span's first show. A later
    /// show in the same span is removed together with its separator.
    pub(crate) fn rewrite_tail(&mut self, out: &mut String, start: usize) {
        if start > out.len() || !out.is_char_boundary(start) || self.active().is_none() {
            return;
        }
        let tail = &out[start..];
        let lead = tail.len() - tail.trim_start().len();
        let mut text = tail[lead..].to_string();
        if !self.rewrite(&mut text) {
            return;
        }
        if text.is_empty() {
            out.truncate(start);
        } else {
            out.truncate(start + lead);
            out.push_str(&text);
        }
    }
}

/// The property list a `BDC` operand names: inline, or a `/Properties` entry
/// of the resource chain.
fn property_list<'a>(doc: &'a Document, chain: &[&'a Dictionary], props: &'a Object) -> Option<&'a Dictionary> {
    match props {
        Object::Dictionary(d) => Some(d),
        Object::Name(name) => chain.iter().find_map(|res| {
            let list = deref(doc, res.get(b"Properties").ok()?)?.as_dict().ok()?;
            deref(doc, list.get(name).ok()?)?.as_dict().ok()
        }),
        _ => None,
    }
}

/// The usable `/ActualText` of a property list: decoded, control characters
/// dropped, and `None` when nothing visible remains.
fn replacement_text(doc: &Document, props: &Dictionary) -> Option<String> {
    let bytes = deref(doc, props.get(b"ActualText").ok()?)?.as_str().ok()?;
    let text: String = decode_text_string(bytes).chars().filter(|c| !c.is_control()).collect();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Decode a PDF text string (PDF 32000-1 §7.9.2.2): UTF-16BE or UTF-8 after
/// their byte-order mark, otherwise PDFDocEncoding, whose printable range
/// agrees with Latin-1 for the characters replacement text carries.
pub(crate) fn decode_text_string(bytes: &[u8]) -> String {
    if let Some(body) = bytes.strip_prefix(&UTF16BE_BOM) {
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(body) = bytes.strip_prefix(&UTF8_BOM) {
        return String::from_utf8_lossy(body).into_owned();
    }
    bytes.iter().map(|&b| b as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_utf8_and_pdfdoc_text_strings() {
        assert_eq!(decode_text_string(&[0xFE, 0xFF, 0x00, b'R']), "R");
        assert_eq!(decode_text_string(&[0xEF, 0xBB, 0xBF, b'U']), "U");
        assert_eq!(decode_text_string(b"U.S."), "U.S.");
    }

    #[test]
    fn unbalanced_emc_does_not_panic_and_overflow_is_balanced() {
        let doc = Document::new();
        let mut t = ActualTextTracker::default();
        t.observe(&doc, &[], &Operation::new("EMC", vec![]));
        for _ in 0..MAX_MARKED_CONTENT_DEPTH + 3 {
            t.observe(&doc, &[], &Operation::new("BMC", vec![Object::Name(b"P".to_vec())]));
        }
        for _ in 0..MAX_MARKED_CONTENT_DEPTH + 3 {
            t.observe(&doc, &[], &Operation::new("EMC", vec![]));
        }
        assert!(t.stack.is_empty() && t.overflow == 0);
    }
}
