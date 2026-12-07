// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `Q` restores the text font (PDF 32000-1 §8.4.1). A block shown after a
//! `q … Tf … Q` sibling without its own `Tf` must decode through the font the
//! enclosing state carries, not the sibling's: decoding two-byte CID glyph ids
//! as one-byte WinAnsi codes turned a heading into `&KLHI…` (every letter 29
//! code points low). Synthetic fixture: see `text_gstate_fixture`.

use crate::text_gstate_fixture::{scoped_font_content, scoped_font_pdf};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions, ConversionResult};

const HEADING: &str = "Commissioner";
const RESTORED: &str = "Chief of Staff";
/// What the restored block reads as when decoded with the leaked WinAnsi font.
const SHIFTED: &str = "&KLHI";

fn convert(detect_layout: bool) -> ConversionResult {
    let opts = ConversionOptions {
        detect_layout,
        ..ConversionOptions::default()
    };
    let pdf = scoped_font_pdf(&scoped_font_content(HEADING, RESTORED));
    convert_pdf_bytes_to_markdown(&pdf, &opts).expect("synthetic pdf must convert")
}

#[test]
fn q_restored_font_decodes_the_next_block_on_the_geometry_path() {
    let md = convert(true).markdown;
    assert!(md.contains(RESTORED), "restored-font block lost:\n{md}");
    assert!(!md.contains(SHIFTED), "sibling's font leaked past Q:\n{md}");
    assert!(md.contains(HEADING), "scoped heading lost:\n{md}");
}

#[test]
fn q_restored_font_decodes_the_next_block_on_the_string_path() {
    let md = convert(false).markdown;
    assert!(md.contains(RESTORED), "restored-font block lost:\n{md}");
    assert!(!md.contains(SHIFTED), "sibling's font leaked past Q:\n{md}");
}

/// The glyph counter attributes each code to the font in effect: the
/// restored block's codes are two-byte CID codes, not one-byte WinAnsi ones.
#[test]
fn q_restored_font_counts_codes_under_the_restored_font() {
    let res = convert(true);
    let expected = "Board Office".len() + HEADING.len() + RESTORED.len();
    assert_eq!(res.decoded_glyphs, expected, "codes counted under the wrong font");
    assert_eq!(res.undecodable_glyphs, 0);
}

/// Restoring `Tc` correctly leaves small per-glyph `TJ` text at zero tracking,
/// where a doubled narrow letter kerned in by the producer sits less than the
/// overstrike tolerance after its twin. One full advance apart is the next
/// letter, not a faux-bold copy: "following" must not lose an `l` to bold.
#[test]
fn doubled_narrow_letter_in_small_per_glyph_text_is_not_an_overstrike() {
    let content = "BT /F2 6.6 Tf 1 0 0 1 72 700 Tm [(fo)(l)22(l)22(owing reports)] TJ ET\n\
                   BT /F2 6.6 Tf 1 0 0 1 72 680 Tm [(sma)(l)22(l)22(-scale units)] TJ ET\n";
    let opts = ConversionOptions::default();
    let md = convert_pdf_bytes_to_markdown(&scoped_font_pdf(content), &opts)
        .expect("synthetic pdf must convert")
        .markdown;
    assert!(md.contains("following reports"), "doubled letter folded as overstrike:\n{md}");
    assert!(md.contains("small-scale units"), "doubled letter folded as overstrike:\n{md}");
    assert!(!md.contains("**l**"), "phantom bold on a doubled letter:\n{md}");
}
