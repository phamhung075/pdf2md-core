// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Wingdings `/ToUnicode` maps that name the font's own character code.
//!
//! Word/InDesign exports of a Wingdings glyph routinely write a `/ToUnicode`
//! entry whose target is the glyph's *character code* read as Latin-1 (the
//! black square, code 0x6E, becomes U+006E `n`) or as the Microsoft
//! symbol-font private-use value (U+F06E). A Wingdings face has no Latin
//! letters, so such a target is the code, not text: rewrite it to the
//! symbol the Wingdings charset assigns that code. Only codes the table knows
//! are rewritten, so an unknown code keeps its current output instead of an
//! invented one.

use super::*;
use crate::glyph_data::wingdings_pua_to_char;

/// Lowest/highest Wingdings character code a single-unit `/ToUnicode` target
/// may name (U+0020 space stays a space).
const SYMBOL_CODE_MIN: u32 = 0x21;
const SYMBOL_CODE_MAX: u32 = 0xFF;
/// A `bfrange` longer than this is not expanded (a symbol font has at most
/// 256 one-byte codes).
const MAX_EXPANDED_RANGE: u32 = 0xFF;

/// True for a Wingdings (1) face (subset prefix and style suffix allowed).
/// Wingdings 2, Wingdings 3, Webdings and ZapfDingbats use different
/// charsets, so they are not included.
pub(super) fn is_wingdings_face(base_font: &[u8]) -> bool {
    const MARKER: &[u8] = b"wingdings";
    /// Separators a face name may put between `Wingdings` and its number.
    const SEPARATORS: &[u8] = b" -_";
    /// Numbered Wingdings faces with their own charsets.
    const OTHER_CHARSETS: &[u8] = b"23";
    let lower = base_font.to_ascii_lowercase();
    (0..lower.len().saturating_sub(MARKER.len() - 1))
        .filter(|&i| lower[i..].starts_with(MARKER))
        .any(|i| {
            let rest = &lower[i + MARKER.len()..];
            let skip = rest.iter().take_while(|c| SEPARATORS.contains(c)).count();
            !rest.get(skip).is_some_and(|c| OTHER_CHARSETS.contains(c))
        })
}

/// The UTF-16 symbol for a target that names a known Wingdings code, either
/// directly (`n`) or through the private-use convention (U+F06E).
fn wingdings_symbol_for(target: u32) -> Option<Vec<u16>> {
    let code = if target & !0xFF == WINGDINGS_PUA_BASE { target & 0xFF } else { target };
    if !(SYMBOL_CODE_MIN..=SYMBOL_CODE_MAX).contains(&code) {
        return None;
    }
    let c = wingdings_code_to_char(code as u8)?;
    let mut buf = [0u16; 2];
    Some(c.encode_utf16(&mut buf).to_vec())
}

/// Rewrite every `/ToUnicode` target of a Wingdings face that names a known
/// Wingdings character code to that code's symbol. Range entries are
/// overridden per code by exact entries (exact wins at decode time).
pub(super) fn remap_wingdings_code_targets(cm: &mut CMapCodec) {
    for units in cm.exact.values_mut() {
        if let [u] = units.as_slice() {
            if let Some(symbol) = wingdings_symbol_for(*u as u32) {
                *units = symbol;
            }
        }
    }
    let mut overrides: Vec<((u8, u32), Vec<u16>)> = Vec::new();
    for &(len, lo, hi, dst_lo) in &cm.ranges {
        if hi < lo || hi - lo > MAX_EXPANDED_RANGE {
            continue;
        }
        for code in lo..=hi {
            if cm.exact.contains_key(&(len, code)) {
                continue;
            }
            if let Some(symbol) = wingdings_symbol_for(dst_lo + (code - lo)) {
                overrides.push(((len, code), symbol));
            }
        }
    }
    for (key, symbol) in overrides {
        cm.exact.insert(key, symbol);
    }
}

/// Wingdings character code -> Unicode, for a face *known* to be Wingdings.
/// Adds the geometric-shapes row 0x6C-0x74 of the Wingdings charset (Unicode
/// 7.0 Wingdings mapping) to the corpus-verified values. Kept out of
/// `glyph_data::wingdings_pua_to_char` on purpose: that table also serves the
/// font-unknown PUA union, where these codes are Symbol's Greek letters
/// (U+F06D is `mu`), so only a font-known caller may use the shapes row.
fn wingdings_code_to_char(code: u8) -> Option<char> {
    let v: u32 = match code {
        0x6C => 0x25CF,
        0x6D => 0x274D,
        0x6E => 0x25A0,
        0x71 => 0x2751,
        0x72 => 0x2752,
        0x73 => 0x2B27,
        0x74 => 0x29EB,
        _ => return wingdings_pua_to_char(WINGDINGS_PUA_BASE | code as u32),
    };
    char::from_u32(v)
}

/// Base of the Microsoft symbol-font private-use convention (U+F020-U+F0FF):
/// the low byte is the font's own character code.
const WINGDINGS_PUA_BASE: u32 = 0xF000;
