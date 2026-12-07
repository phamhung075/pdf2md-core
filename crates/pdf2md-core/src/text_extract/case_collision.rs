// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Repair of `/ToUnicode` maps that send a capital glyph to its lowercase
//! letter while the lowercase glyph claims the same letter.
//!
//! Layout producers build a subset's `/ToUnicode` from the first character
//! each glyph was used for. A capital glyph first drawn for all-caps styled
//! lowercase text is recorded as the lowercase letter, so the map sends both
//! the `R` glyph (code 0x52) and the `r` glyph (code 0x72) to U+0072 and every
//! genuine capital decodes lowercase. Two distinct glyphs claiming one letter
//! proves an entry wrong, and the font's own encoding names the glyph a code
//! selects, so for exactly that collision the glyph name wins. A capital whose
//! lowercase partner is not in the map is left alone: all-caps styling alone
//! produces that shape and the map may be faithful to the source text.

use super::*;

/// A single-byte code's destination when it is exactly one UTF-16 unit.
fn single_unit(cm: &CMapCodec, code: u32) -> Option<u16> {
    if let Some(units) = cm.exact.get(&(1, code)) {
        return match units.as_slice() {
            [u] => Some(*u),
            _ => None,
        };
    }
    cm.ranges
        .iter()
        .find(|(len, lo, hi, _)| *len == 1 && code >= *lo && code <= *hi)
        .and_then(|(_, lo, _, dst)| u16::try_from(dst + (code - lo)).ok())
}

/// The single lowercase letter of an uppercase letter, when there is one.
fn lowercase_partner(upper: char) -> Option<char> {
    if !upper.is_uppercase() {
        return None;
    }
    let mut lower = upper.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) if l != upper => Some(l),
        _ => None,
    }
}

/// Rewrite every code whose glyph (named by `table`, the font's declared
/// encoding) is an uppercase letter but whose `/ToUnicode` entry is the
/// lowercase letter that another code's lowercase-named glyph also maps to.
pub(super) fn fix_case_collisions(table: &ByteTable, cm: &mut CMapCodec) {
    let fixes: Vec<(u32, u16)> = (0u32..256)
        .filter_map(|code| {
            let named = table.0[code as usize];
            let upper = char::from_u32(named as u32)?;
            let lower = lowercase_partner(upper)?;
            let lower_unit = u16::try_from(lower as u32).ok()?;
            if single_unit(cm, code)? != lower_unit {
                return None;
            }
            let collides = (0u32..256).any(|other| {
                other != code
                    && table.0[other as usize] == lower_unit
                    && single_unit(cm, other) == Some(lower_unit)
            });
            collides.then_some((code, named))
        })
        .collect();
    for (code, named) in fixes {
        cm.exact.insert((1, code), vec![named]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmap(entries: &[(u32, u16)]) -> CMapCodec {
        let mut cm = CMapCodec::default();
        for &(c, u) in entries {
            cm.exact.insert((1, c), vec![u]);
        }
        cm
    }

    #[test]
    fn colliding_capital_takes_its_glyph_name() {
        let mut cm = cmap(&[(0x52, 0x72), (0x72, 0x72)]);
        fix_case_collisions(&ByteTable(WIN_ANSI), &mut cm);
        assert_eq!(single_unit(&cm, 0x52), Some(0x52));
        assert_eq!(single_unit(&cm, 0x72), Some(0x72));
    }

    #[test]
    fn capital_without_a_colliding_partner_is_kept() {
        let mut cm = cmap(&[(0x52, 0x72)]);
        fix_case_collisions(&ByteTable(WIN_ANSI), &mut cm);
        assert_eq!(single_unit(&cm, 0x52), Some(0x72));
    }

    #[test]
    fn accented_capitals_collide_like_ascii() {
        // WinAnsi 0xC9 is `Eacute`, 0xE9 `eacute`.
        let mut cm = cmap(&[(0xC9, 0xE9), (0xE9, 0xE9)]);
        fix_case_collisions(&ByteTable(WIN_ANSI), &mut cm);
        assert_eq!(single_unit(&cm, 0xC9), Some(0xC9));
    }
}
