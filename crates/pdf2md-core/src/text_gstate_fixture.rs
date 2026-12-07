// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic fixture for the graphics-state font scope (PDF 32000-1 §8.4.1:
//! the text font and size are graphics-state parameters that `q`/`Q` save and
//! restore). A layout producer sets a CID font once at the top level, then
//! shows every later block inside `q … Q` without repeating `Tf`; a block that
//! switches to another font inside its own `q … Q` must not leak that font into
//! the next block. All names, codes and text here are synthetic.

use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

/// Glyph id of the space in the standard TrueType glyph order (`.notdef`,
/// `.null`, `nonmarkingreturn`, `space`, …).
const GID_SPACE: u32 = 3;
/// Glyph id of `A` in that order; `A`..`Z` follow contiguously.
const GID_UPPER_A: u32 = 0x24;
/// Glyph id of `a` in that order; `a`..`z` follow contiguously.
const GID_LOWER_A: u32 = 0x44;
/// Letters in the Latin alphabet.
const LATIN_LETTERS: u32 = 26;

/// `/ToUnicode` for a CID font whose codes are glyph ids in the standard
/// TrueType order. Read as one-byte codes through a WinAnsi font the same
/// bytes come out shifted down by 29 (`C` → `&`).
fn standard_order_to_unicode() -> Vec<u8> {
    let range = |lo: u32, dst: char| {
        format!("<{lo:04X}> <{:04X}> <{:04X}>\n", lo + LATIN_LETTERS - 1, dst as u32)
    };
    format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
         1 beginbfchar\n<{GID_SPACE:04X}> <0020>\nendbfchar\n\
         2 beginbfrange\n{}{}endbfrange\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
        range(GID_UPPER_A, 'A'),
        range(GID_LOWER_A, 'a'),
    )
    .into_bytes()
}

/// Hex string operand (`<0026…>`) drawing ASCII `text` through the
/// standard-order CID font.
pub(crate) fn gid_hex(text: &str) -> String {
    let mut out = String::from("<");
    for c in text.chars() {
        let gid = match c {
            ' ' => GID_SPACE,
            'A'..='Z' => GID_UPPER_A + (c as u32 - 'A' as u32),
            'a'..='z' => GID_LOWER_A + (c as u32 - 'a' as u32),
            _ => panic!("fixture text must be ASCII letters and spaces: {c:?}"),
        };
        out.push_str(&format!("{gid:04X}"));
    }
    out.push('>');
    out
}

/// A Type0 / Identity-H font whose codes are standard-order glyph ids, with a
/// complete `/ToUnicode`.
pub(crate) fn add_standard_order_cid_font(doc: &mut Document) -> ObjectId {
    let cmap = doc.add_object(Stream::new(Dictionary::new(), standard_order_to_unicode()));
    let desc = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "SyntheticSans",
        "DW" => 556,
    });
    doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "SyntheticSans",
        "Encoding" => "Identity-H",
        "DescendantFonts" => Object::Array(vec![Object::Reference(desc)]),
        "ToUnicode" => Object::Reference(cmap),
    })
}

/// A simple WinAnsi Helvetica font.
pub(crate) fn add_helvetica(doc: &mut Document) -> ObjectId {
    doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    })
}

/// The defect shape: the CID font `F1` is set at the top level, a heading in
/// `F2` is drawn inside its own `q … Q`, and the next block (inside a fresh
/// `q … Q`, no `Tf`) must draw `restored` with the restored `F1`.
pub(crate) fn scoped_font_content(heading: &str, restored: &str) -> String {
    format!(
        "BT /F1 1 Tf 12 0 0 12 72 760 Tm {} Tj ET\n\
         q BT /F2 1 Tf 12 0 0 12 72 700 Tm ({heading}) Tj ET Q\n\
         q BT 12 0 0 12 72 640 Tm {} Tj ET Q\n",
        gid_hex("Board Office"),
        gid_hex(restored),
    )
}

/// One-page PDF over `content` with `F1` = the standard-order CID font and
/// `F2` = Helvetica on the page resources.
pub(crate) fn scoped_font_pdf(content: &str) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let f1 = add_standard_order_cid_font(&mut doc);
    let f2 = add_helvetica(&mut doc);
    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
    let pages_id = doc.new_object_id();
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => f1, "F2" => f2 } },
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).expect("save synthetic pdf");
    bytes
}
