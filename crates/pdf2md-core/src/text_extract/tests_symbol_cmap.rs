// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A Wingdings face whose `/ToUnicode` maps a glyph to the font's own
//! character code (`n` for the black square, as Word/InDesign exports do)
//! must decode through the Wingdings charset, not as the Latin letter.
//! Synthetic font dictionaries only.

use super::*;

/// Wingdings character code of the black square (U+25A0).
const BLACK_SQUARE_CODE: u8 = 0x6E;
/// Wingdings character code of the black circle (U+25CF).
const BLACK_CIRCLE_CODE: u8 = 0x6C;

fn type0_font(base_font: &[u8], cmap: &[u8]) -> Dictionary {
    let mut font = Dictionary::new();
    font.set(b"Subtype", Object::Name(b"Type0".to_vec()));
    font.set(b"BaseFont", Object::Name(base_font.to_vec()));
    font.set(b"Encoding", Object::Name(b"Identity-H".to_vec()));
    font.set(
        b"ToUnicode",
        Object::Stream(lopdf::Stream::new(Dictionary::new(), cmap.to_vec())),
    );
    font
}

/// Decode `bytes` through both codec paths: the string walker's font-known
/// decode and the glyph engine's raw decode, normalized as it is downstream.
fn decode_both(font: &Dictionary, bytes: &[u8]) -> (String, String) {
    let doc = Document::new();
    let codec = resolve_codec(&doc, font).expect("font resolves");
    let mut known = String::new();
    codec.decode(bytes, &mut known);
    let mut raw = String::new();
    codec.decode_raw(bytes, &mut raw);
    (known, normalize_decoded_text(&raw))
}

#[test]
fn wingdings_tounicode_to_its_own_code_decodes_as_the_symbol() {
    // CID 0x0084 -> U+006E, exactly the subset Wingdings of the INSEE yearbook.
    let cmap = b"beginbfchar\n<0084> <006E>\nendbfchar\n";
    let font = type0_font(b"QILGAN+Wingdings-Regular", cmap);
    let (known, raw) = decode_both(&font, &[0x00, 0x84]);
    assert_eq!(known, "\u{25A0}");
    assert_eq!(raw, "\u{25A0}");
}

#[test]
fn wingdings_tounicode_range_to_its_own_codes_decodes_as_symbols() {
    // A bfrange covering the shapes row maps codes onto themselves.
    let cmap = format!(
        "beginbfrange\n<{lo:04X}> <{hi:04X}> <{lo:04X}>\nendbfrange\n",
        lo = BLACK_CIRCLE_CODE,
        hi = BLACK_SQUARE_CODE
    );
    let font = type0_font(b"ABCDEF+Wingdings", cmap.as_bytes());
    let bytes = [0x00, BLACK_CIRCLE_CODE, 0x00, BLACK_SQUARE_CODE];
    let (known, raw) = decode_both(&font, &bytes);
    assert_eq!(known, "\u{25CF}\u{25A0}");
    assert_eq!(raw, "\u{25CF}\u{25A0}");
}

#[test]
fn a_text_face_keeps_its_tounicode_letters() {
    // The same CMap on a Latin face is authoritative text.
    let cmap = b"beginbfchar\n<0084> <006E>\nendbfchar\n";
    let font = type0_font(b"QILGAN+OptimaLTStd", cmap);
    let (known, raw) = decode_both(&font, &[0x00, 0x84]);
    assert_eq!(known, "n");
    assert_eq!(raw, "n");
}

#[test]
fn a_wingdings_code_the_charset_table_does_not_know_is_left_as_mapped() {
    // No verified Wingdings value for 0x41: keep the CMap's letter rather than
    // invent a symbol (or borrow the Symbol charset's Alpha).
    let cmap = b"beginbfchar\n<0001> <0041>\nendbfchar\n";
    let font = type0_font(b"ABCDEF+Wingdings", cmap);
    let (known, raw) = decode_both(&font, &[0x00, 0x01]);
    assert_eq!(known, "A");
    assert_eq!(raw, "A");
}

#[test]
fn wingdings_2_and_3_faces_keep_their_mapped_letters() {
    // Wingdings 2 and Wingdings 3 have their own charsets (0x6E is not the
    // black square there): the Wingdings 1 table must not be applied.
    let cmap = b"beginbfchar\n<0084> <006E>\nendbfchar\n";
    for face in [
        &b"ABC+Wingdings3"[..],
        b"ABC+Wingdings2",
        b"ABC+Wingdings-3",
        b"ABC+Wingdings 2",
        b"ABC+Wingdings_3-Regular",
    ] {
        let font = type0_font(face, cmap);
        let (known, raw) = decode_both(&font, &[0x00, 0x84]);
        let name = String::from_utf8_lossy(face);
        assert_eq!(known, "n", "{name}");
        assert_eq!(raw, "n", "{name}");
    }
}
