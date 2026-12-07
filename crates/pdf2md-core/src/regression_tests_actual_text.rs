// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Marked-content `/ActualText` replaces the text of the glyphs it wraps.
//!
//! Some layout producers build a font subset whose `/ToUnicode` maps a capital
//! glyph's code to the *lowercase* letter (the glyph was first met in all-caps
//! styled lowercase text), then wrap every genuine capital in
//! `/Span <</ActualText (X)>> BDC … EMC` so text extraction still reads the
//! capital that is printed. Ignoring the span turned "Federal Reserve Board"
//! into "Federal reserve board". PDF 32000-1 §14.9.4: the replacement text
//! stands for everything drawn inside the marked sequence. All content here is
//! synthetic placeholder text.

use super::regression_tests_common::{finish_catalog, pdf_string};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};

/// A `/ToUnicode` map with the defect: the codes of `B`, `R`, `S`, `U` resolve
/// to the lowercase letters. The lowercase codes are left to the font's
/// encoding, so the map itself declares no collision between two glyphs and
/// only `/ActualText` can restore the capitals.
const CASE_FOLDED_TO_UNICODE: &[u8] = b"/CIDInit /ProcSet findresource begin\n\
12 dict begin\nbegincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
4 beginbfchar\n<42> <0062>\n<52> <0072>\n<53> <0073>\n<55> <0075>\nendbfchar\n\
1 beginbfrange\n<20> <3F> <0020>\nendbfrange\n\
endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";

/// The same defect in a map that also lists the lowercase codes, as the
/// defect source's subset does: the `R` and `r` glyphs both claim U+0072.
const CASE_COLLIDING_TO_UNICODE: &[u8] = b"/CIDInit /ProcSet findresource begin\n\
12 dict begin\nbegincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
4 beginbfchar\n<42> <0062>\n<52> <0072>\n<53> <0073>\n<55> <0075>\nendbfchar\n\
1 beginbfrange\n<20> <3F> <0020>\nendbfrange\n\
1 beginbfrange\n<61> <7A> <0061>\nendbfrange\n\
endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";

/// UTF-16BE `/ActualText` literal (BOM + code units) for an ASCII string, as
/// layout producers write it.
fn actual_text_utf16(s: &str) -> String {
    let mut out = String::from("\\376\\377");
    for b in s.bytes() {
        out.push_str(&format!("\\000\\{:03o}", b));
    }
    out
}

/// Inline-dictionary `/ActualText` span around one shown string.
fn span(actual: &str, shown: &str) -> String {
    format!(
        "/Span <</ActualText ({})>> BDC ({}) Tj EMC",
        actual_text_utf16(actual),
        pdf_string(shown)
    )
}

const HELVETICA: &[u8] = b"Helvetica";

/// One-page PDF: a standard-14 face (WinAnsi) carrying the case-folding `/ToUnicode`, the
/// given content stream, and optional `/Properties` resource entries.
fn case_folded_pdf(content: &str, properties: Option<lopdf::Dictionary>, base_font: &[u8]) -> Vec<u8> {
    pdf_with_to_unicode(content, properties, base_font, CASE_FOLDED_TO_UNICODE)
}

fn pdf_with_to_unicode(
    content: &str,
    properties: Option<lopdf::Dictionary>,
    base_font: &[u8],
    to_unicode: &[u8],
) -> Vec<u8> {
    use lopdf::{Dictionary, Object, Stream};
    let mut doc = lopdf::Document::new();
    let cmap = doc.add_object(Stream::new(Dictionary::new(), to_unicode.to_vec()));
    let mut font = Dictionary::new();
    font.set(b"Type", Object::Name(b"Font".to_vec()));
    font.set(b"Subtype", Object::Name(b"Type1".to_vec()));
    font.set(b"BaseFont", Object::Name(base_font.to_vec()));
    font.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    font.set(b"ToUnicode", Object::Reference(cmap));
    let font_id = doc.add_object(Object::Dictionary(font));
    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
    let mut fonts = Dictionary::new();
    fonts.set(b"F1", Object::Reference(font_id));
    let mut res = Dictionary::new();
    res.set(b"Font", Object::Dictionary(fonts));
    if let Some(p) = properties {
        res.set(b"Properties", Object::Dictionary(p));
    }
    let pages_id = doc.new_object_id();
    let mut page = Dictionary::new();
    page.set(b"Type", Object::Name(b"Page".to_vec()));
    page.set(b"Parent", Object::Reference(pages_id));
    page.set(
        b"MediaBox",
        vec![0.into(), 0.into(), 595.into(), 842.into()],
    );
    page.set(b"Contents", Object::Reference(content_id));
    page.set(b"Resources", Object::Dictionary(res));
    let page_id = doc.add_object(Object::Dictionary(page));
    let mut pages = Dictionary::new();
    pages.set(b"Type", Object::Name(b"Pages".to_vec()));
    pages.set(b"Kids", vec![Object::Reference(page_id)]);
    pages.set(b"Count", 1);
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    finish_catalog(&mut doc, pages_id)
}

/// Body text lines that wrap each capital in its own `/ActualText` span, the
/// shape of the defect source.
fn defect_shape_content() -> String {
    let line1 = format!(
        "(Federal ) Tj {} (eserve ) Tj {} (oard staff reviewed the latest report.) Tj",
        span("R", "R"),
        span("B", "B")
    );
    let line2 = format!(
        "(In ) Tj {} (.) Tj {} (. markets, conditions eased since the last review.) Tj",
        span("U", "U"),
        span("S", "S")
    );
    format!("BT /F1 11 Tf 72 700 Td {line1} 0 -16 Td {line2} ET")
}

fn convert(bytes: &[u8], detect_layout: bool) -> String {
    let opts = ConversionOptions {
        detect_layout,
        ..ConversionOptions::default()
    };
    convert_pdf_bytes_to_markdown(bytes, &opts)
        .expect("synthetic pdf must convert")
        .markdown
}

#[test]
fn actual_text_span_restores_capitals_on_the_geometry_path() {
    let md = convert(&case_folded_pdf(&defect_shape_content(), None, HELVETICA), true);
    assert!(md.contains("Federal Reserve Board staff"), "lost /ActualText capitals:\n{md}");
    assert!(md.contains("In U.S. markets"), "lost /ActualText capitals:\n{md}");
}

#[test]
fn actual_text_span_restores_capitals_on_the_string_walker() {
    let md = convert(&case_folded_pdf(&defect_shape_content(), None, HELVETICA), false);
    assert!(md.contains("Federal Reserve Board staff"), "lost /ActualText capitals:\n{md}");
    assert!(md.contains("In U.S. markets"), "lost /ActualText capitals:\n{md}");
}

#[test]
fn actual_text_named_in_properties_resource_is_honoured() {
    use lopdf::{Dictionary, Object};
    let mut mc = Dictionary::new();
    mc.set(b"ActualText", Object::string_literal("B"));
    let mut props = Dictionary::new();
    props.set(b"MC0", Object::Dictionary(mc));
    let content = "BT /F1 11 Tf 72 700 Td (The ) Tj /Span /MC0 BDC (B) Tj EMC \
                   (oard met on schedule this quarter.) Tj ET";
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(content, Some(props.clone()), HELVETICA), layout);
        assert!(md.contains("The Board met"), "layout={layout}:\n{md}");
    }
}

#[test]
fn actual_text_over_several_shows_is_emitted_once() {
    let content = format!(
        "BT /F1 11 Tf 72 700 Td (Prices in the ) Tj \
         /Span <</ActualText ({})>> BDC (U) Tj (.) Tj (S) Tj (.) Tj EMC \
         ( stayed flat over the period.) Tj ET",
        actual_text_utf16("U.S.")
    );
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(&content, None, HELVETICA), layout);
        assert!(md.contains("Prices in the U.S. stayed flat"), "layout={layout}:\n{md}");
    }
}

#[test]
fn whitespace_only_actual_text_keeps_the_drawn_glyphs() {
    // A producer wraps a drawn space in a tab `/ActualText`: no visible text to
    // substitute, so the glyph's own decoding (a word space) must stand.
    let content = format!(
        "BT /F1 11 Tf 72 700 Td (alpha) Tj {} (beta gamma delta epsilon.) Tj ET",
        span("\t", " ")
    );
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(&content, None, HELVETICA), layout);
        assert!(md.contains("alpha beta gamma"), "layout={layout}:\n{md}");
    }
}

#[test]
fn actual_text_over_a_drawn_space_keeps_the_word_gap() {
    // A word processor's tab leader: the blank glyph that starts the leader
    // carries a `.` replacement and a negative word spacing, in its own text
    // object placed flush after the entry text. Nothing visible is drawn
    // there, so the printed word gap must survive instead of fusing the entry
    // text onto its leader. Courier keeps the placement arithmetic exact:
    // 20 glyphs x 0.6 em x 12 pt = 144 pt after the entry's origin.
    let content = "BT /F1 1 Tf 12 0 0 12 72 700 Tm (Chapter one overview) Tj ET \
                   BT /F1 1 Tf -0.15 Tw /Span <</ActualText <FEFF002E>>> BDC \
                   12 0 0 12 216 700 Tm ( ) Tj EMC 0.45 0 Td (..........) Tj ET \
                   BT /F1 1 Tf 0 Tw 12 0 0 12 400 700 Tm (12) Tj ET";
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(content, None, b"Courier"), layout);
        assert!(md.contains("overview ."), "layout={layout}:\n{md}");
    }
}

/// Plain body text drawing the capitals with no `/ActualText`.
const PLAIN_CAPITALS: &str = "BT /F1 11 Tf 72 700 Td \
    (In U.S. markets the Federal Reserve Board staff saw calm conditions.) Tj ET";

#[test]
fn case_colliding_to_unicode_decodes_capitals_by_glyph_name() {
    // `R` and `r` are distinct glyphs (codes 0x52 / 0x72) that the map sends to
    // the same U+0072; the font's encoding names code 0x52 `R`, which is what
    // the page prints.
    for layout in [true, false] {
        let md = convert(&pdf_with_to_unicode(PLAIN_CAPITALS, None, HELVETICA, CASE_COLLIDING_TO_UNICODE), layout);
        assert!(md.contains("In U.S. markets the Federal Reserve Board"), "layout={layout}:\n{md}");
    }
}

#[test]
fn non_colliding_case_mapping_is_left_to_the_to_unicode_map() {
    // Without a second glyph claiming the lowercase letter the map is not
    // provably wrong (all-caps styling of lowercase text produces exactly
    // this), so the decoder keeps it, as pdfium does.
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(PLAIN_CAPITALS, None, HELVETICA), layout);
        assert!(md.contains("In u.s. markets the Federal reserve board"), "layout={layout}:\n{md}");
    }
}

#[test]
fn actual_text_over_a_kerned_tj_array_keeps_the_word_joined() {
    // One span wraps a `TJ` array of several strings (`[(A) 12.5 (U)] TJ`):
    // the replacement stands for both glyphs, so the run that receives it must
    // also cover the dropped glyph's width, or the next glyph reads as a new
    // word ("AU M").
    let content = format!(
        "BT /F1 1 Tf 11 0 0 11 72 700 Tm (assets under management \\() Tj \
         /Span <</ActualText ({})>> BDC 10.8 0 Td [(A) 12.5 (U)] TJ EMC \
         1.37 0 Td (M\\) at domestic funds rose.) Tj ET",
        actual_text_utf16("AU")
    );
    for layout in [true, false] {
        let md = convert(&case_folded_pdf(&content, None, HELVETICA), layout);
        assert!(md.contains("management (AUM) at domestic"), "layout={layout}:\n{md}");
    }
}
