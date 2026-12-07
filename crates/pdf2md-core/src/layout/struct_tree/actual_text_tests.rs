// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Marked-content `/ActualText` on the tagged-PDF path. A layout producer that
//! tags its output nests `/Span <</ActualText (R)>> BDC … EMC` inside the
//! paragraph's `/MCID` sequence; the nested span's glyphs still belong to the
//! enclosing MCID and must read as the replacement text. Synthetic content.

use super::tests::build_tagged_doc;
use super::*;
use lopdf::{Object, Stream};

/// `/ToUnicode` with the case-folding defect: the codes of `A`, `B`, `R`,
/// `U` resolve to the lowercase letters.
const CASE_FOLDED_TO_UNICODE: &[u8] = b"/CIDInit /ProcSet findresource begin\n\
12 dict begin\nbegincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
4 beginbfchar\n<41> <0061>\n<42> <0062>\n<52> <0072>\n<55> <0075>\nendbfchar\n\
1 beginbfrange\n<20> <3F> <0020>\nendbfrange\n\
endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";

/// MCID 1 wraps its genuine capitals in nested `/ActualText` spans, one of
/// them over a kerned `TJ` array; MCIDs 0 and 2 keep the fixture's text.
const NESTED_ACTUAL_TEXT_CONTENT: &[u8] = b"BT /F1 18 Tf 72 750 Td \
/H1 <</MCID 0>> BDC (Document Title) Tj EMC ET \
BT /F1 12 Tf 72 720 Td /P <</MCID 1>> BDC (Federal ) Tj \
/Span <</ActualText (R)>> BDC (R) Tj EMC (eserve ) Tj \
/Span <</ActualText (B)>> BDC (B) Tj EMC (oard staff counted the funds \\() Tj \
/Span <</ActualText (AU)>> BDC [(A) 12.5 (U)] TJ EMC (M\\) again.) Tj EMC \
0 -16 Td /P <</MCID 2>> BDC (Second line keeps right on going.) Tj EMC ET";

/// The tagged fixture with its content stream replaced and the case-folding
/// map attached to its only font.
fn tagged_doc_with_nested_actual_text() -> (Document, ObjectId) {
    let (mut doc, page_id) = build_tagged_doc();
    let page = doc.get_dictionary(page_id).expect("fixture page").clone();
    let content_id = page.get(b"Contents").and_then(Object::as_reference).expect("contents ref");
    doc.objects
        .insert(content_id, Object::Stream(Stream::new(Dictionary::new(), NESTED_ACTUAL_TEXT_CONTENT.to_vec())));
    let font_id = page
        .get(b"Resources")
        .and_then(Object::as_dict)
        .and_then(|r| r.get(b"Font"))
        .and_then(Object::as_dict)
        .and_then(|f| f.get(b"F1"))
        .and_then(Object::as_reference)
        .expect("font ref");
    let cmap_id = doc.add_object(Stream::new(Dictionary::new(), CASE_FOLDED_TO_UNICODE.to_vec()));
    doc.get_dictionary_mut(font_id)
        .expect("font dict")
        .set(b"ToUnicode", Object::Reference(cmap_id));
    (doc, page_id)
}

#[test]
fn nested_actual_text_spans_keep_their_glyphs_under_the_enclosing_mcid() {
    let (doc, page_id) = tagged_doc_with_nested_actual_text();
    let tagged = extract_tagged_page(&doc, page_id, false).expect("tagged extraction must succeed");
    assert!(
        tagged.text.contains("Federal Reserve Board staff counted the funds (AUM) again."),
        "nested /ActualText lost on the tagged path:\n{}",
        tagged.text
    );
    assert!(tagged.text.contains("Second line keeps right on going."), "{}", tagged.text);
}
