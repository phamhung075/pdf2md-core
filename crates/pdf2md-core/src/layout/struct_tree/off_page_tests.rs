// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The tagged-PDF path reads only what the page's visible box shows: a tagged
//! page exported from a spread marks the facing page's text too, but that text
//! lies outside the box. Synthetic content.

use super::tests::build_tagged_doc;
use super::*;
use lopdf::{Object, Stream};

const FACING: &str = "Facing page sentence";

/// The tagged fixture with MCID 2 drawn beyond the right edge of `media`.
fn tagged_spread_page(media: [i64; 4], crop: Option<[i64; 4]>) -> (Document, ObjectId) {
    let (mut doc, page_id) = build_tagged_doc();
    let content = format!(
        "BT /F1 18 Tf 72 750 Td /H1 <</MCID 0>> BDC (Document Title) Tj EMC ET\n\
         BT /F1 12 Tf 72 720 Td /P <</MCID 1>> BDC (First paragraph sentence one and it flows on.) Tj EMC ET\n\
         BT /F1 12 Tf 690 704 Td /P <</MCID 2>> BDC ({FACING} keeps going.) Tj EMC ET\n"
    );
    let page = doc.get_dictionary(page_id).expect("fixture page").clone();
    let content_id = page.get(b"Contents").and_then(Object::as_reference).expect("contents ref");
    doc.objects
        .insert(content_id, Object::Stream(Stream::new(Dictionary::new(), content.into_bytes())));
    let page = doc.get_dictionary_mut(page_id).expect("fixture page");
    let rect = |r: [i64; 4]| Object::Array(r.iter().map(|v| Object::Integer(*v)).collect());
    page.set(b"MediaBox", rect(media));
    if let Some(c) = crop {
        page.set(b"CropBox", rect(c));
    }
    (doc, page_id)
}

#[test]
fn tagged_text_outside_the_media_box_is_not_read() {
    let (doc, page_id) = tagged_spread_page([0, 0, 612, 792], None);
    let tagged = extract_tagged_page(&doc, page_id, false).expect("tagged extraction must succeed");
    assert!(tagged.text.contains("Document Title"), "{}", tagged.text);
    assert!(!tagged.text.contains(FACING), "off-page MCID read:\n{}", tagged.text);
}

#[test]
fn tagged_text_inside_an_offset_crop_box_is_read() {
    // The crop box shows the right half of a wide sheet: only the facing text.
    let (doc, page_id) = tagged_spread_page([0, 0, 1224, 792], Some([612, 0, 1224, 792]));
    let tagged = extract_tagged_page(&doc, page_id, false);
    let text = tagged.map(|t| t.text).unwrap_or_default();
    assert!(!text.contains("Document Title"), "cropped-away MCID read:\n{text}");
    assert!(!text.contains("First paragraph"), "cropped-away MCID read:\n{text}");
    assert!(text.contains(FACING), "visible MCID missing:\n{text}");
}
