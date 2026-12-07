// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `Q` restores the text font on the tagged-PDF path too: a marked-content
//! block drawn after a `q … Tf … Q` sibling, with no `Tf` of its own, decodes
//! through the font the enclosing state carries. Synthetic content.

use super::tests::build_tagged_doc;
use super::*;
use crate::text_gstate_fixture::{add_standard_order_cid_font, gid_hex};
use lopdf::{Object, Stream};

const RESTORED: &str = "Second line keeps right on going";

/// The tagged fixture with a standard-order CID font `F3` set at the top level
/// and MCID 1 drawn in its own `q … /F1 Tf … Q` before MCID 2.
fn tagged_doc_with_scoped_font() -> (Document, ObjectId) {
    let (mut doc, page_id) = build_tagged_doc();
    let cid_font = add_standard_order_cid_font(&mut doc);
    let content = format!(
        "BT /F3 1 Tf 18 0 0 18 72 750 Tm /H1 <</MCID 0>> BDC {} Tj EMC ET\n\
         q BT /F1 12 Tf 72 720 Td /P <</MCID 1>> BDC (First paragraph sentence one.) Tj EMC ET Q\n\
         q BT 12 0 0 12 72 704 Tm /P <</MCID 2>> BDC {} Tj EMC ET Q\n",
        gid_hex("Document Title"),
        gid_hex(RESTORED),
    );
    let page = doc.get_dictionary(page_id).expect("fixture page").clone();
    let content_id = page.get(b"Contents").and_then(Object::as_reference).expect("contents ref");
    doc.objects
        .insert(content_id, Object::Stream(Stream::new(Dictionary::new(), content.into_bytes())));
    let page = doc.get_dictionary_mut(page_id).expect("fixture page");
    let fonts = page
        .get_mut(b"Resources")
        .and_then(Object::as_dict_mut)
        .and_then(|r| r.get_mut(b"Font"))
        .and_then(Object::as_dict_mut)
        .expect("font dict");
    fonts.set(b"F3", Object::Reference(cid_font));
    (doc, page_id)
}

#[test]
fn q_restored_font_decodes_the_next_mcid_block() {
    let (doc, page_id) = tagged_doc_with_scoped_font();
    let tagged = extract_tagged_page(&doc, page_id, false).expect("tagged extraction must succeed");
    assert!(tagged.text.contains("Document Title"), "{}", tagged.text);
    assert!(tagged.text.contains(RESTORED), "sibling's font leaked past Q:\n{}", tagged.text);
}
