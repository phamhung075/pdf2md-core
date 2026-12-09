// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic sheets for sideways-page tests: raw content streams on sheets of
//! any size (`F1` Helvetica, `F2` Helvetica-Bold), and the quarter turn that
//! sets an upright page's whole content sideways on its sheet the way a
//! producer sets a landscape table on a portrait sheet without `/Rotate`.
//! All content is synthetic.

use super::regression_tests_common::*;

/// A sheet: its content stream and its `MediaBox` width and height.
pub(crate) struct Sheet {
    pub content: String,
    pub width: f64,
    pub height: f64,
}

/// `content` of an upright `width` x `height` page drawn bottom-to-top on a
/// sheet `height` wide and `width` tall: text, rules, cell boxes and fills all
/// turn a quarter turn counter-clockwise (`(x, y) -> (height - y, x)`).
pub(crate) fn turned_sideways(content: &str, width: f64, height: f64) -> Sheet {
    Sheet { content: format!("q 0 1 -1 0 {height:.2} 0 cm\n{content}\nQ\n"), width: height, height: width }
}

/// A multi-page PDF of `sheets`.
pub(crate) fn sheets_pdf(sheets: &[Sheet]) -> Vec<u8> {
    let mut doc = lopdf::Document::new();
    let regular = helvetica_font(&mut doc);
    let mut bold = lopdf::Dictionary::new();
    bold.set(b"Type", lopdf::Object::Name(b"Font".to_vec()));
    bold.set(b"Subtype", lopdf::Object::Name(b"Type1".to_vec()));
    bold.set(b"BaseFont", lopdf::Object::Name(b"Helvetica-Bold".to_vec()));
    bold.set(b"Encoding", lopdf::Object::Name(b"WinAnsiEncoding".to_vec()));
    let bold = doc.add_object(lopdf::Object::Dictionary(bold));
    let mut pages = lopdf::Dictionary::new();
    pages.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
    pages.set(b"Count", lopdf::Object::Integer(sheets.len() as i64));
    let pages_id = doc.add_object(lopdf::Object::Dictionary(pages));
    let mut kids = Vec::new();
    for sheet in sheets {
        let cid = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
            lopdf::Dictionary::new(),
            sheet.content.as_bytes().to_vec(),
        )));
        let mut fonts = lopdf::Dictionary::new();
        fonts.set(b"F1", lopdf::Object::Reference(regular));
        fonts.set(b"F2", lopdf::Object::Reference(bold));
        let mut res = lopdf::Dictionary::new();
        res.set(b"Font", lopdf::Object::Dictionary(fonts));
        let mut page = lopdf::Dictionary::new();
        page.set(b"Type", lopdf::Object::Name(b"Page".to_vec()));
        page.set(b"Parent", lopdf::Object::Reference(pages_id));
        let media = vec![0.into(), 0.into(), lopdf::Object::Real(sheet.width as f32), lopdf::Object::Real(sheet.height as f32)];
        page.set(b"MediaBox", lopdf::Object::Array(media));
        page.set(b"Contents", lopdf::Object::Reference(cid));
        page.set(b"Resources", lopdf::Object::Dictionary(res));
        kids.push(lopdf::Object::Reference(doc.add_object(lopdf::Object::Dictionary(page))));
    }
    doc.get_object_mut(pages_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(b"Kids", lopdf::Object::Array(kids));
    finish_catalog(&mut doc, pages_id)
}

/// Markdown of `sheets` with the default options.
pub(crate) fn convert_sheets(sheets: &[Sheet]) -> String {
    crate::convert_pdf_bytes_to_markdown(&sheets_pdf(sheets), &crate::ConversionOptions::default())
        .expect("synthetic sheets convert")
        .markdown
}
