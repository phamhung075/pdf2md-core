// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Synthetic sheets whose content stream draws more than the page box shows:
//! a page exported from a two-page spread draws the whole spread and lets its
//! `/MediaBox` (or `/CropBox`) show one half. `F1` is Helvetica. All content is
//! synthetic.

use super::regression_tests_common::*;

/// One page: its content stream, `/MediaBox`, optional `/CropBox` and `/Rotate`,
/// and an optional Form XObject `/Fm0` (inheriting the page's `F1`) it may draw.
pub(crate) struct BoxedPage {
    pub content: String,
    pub media: [f64; 4],
    pub crop: Option<[f64; 4]>,
    pub rotate: i64,
    pub form: Option<String>,
}

impl BoxedPage {
    /// A page showing `media` only (no crop box, no rotation, no form).
    pub(crate) fn media(content: String, media: [f64; 4]) -> Self {
        BoxedPage { content, media, crop: None, rotate: 0, form: None }
    }
}

/// A Form XObject drawing `content`, in page space.
fn form_xobject(doc: &mut lopdf::Document, content: &str) -> lopdf::ObjectId {
    let mut dict = lopdf::Dictionary::new();
    dict.set(b"Type", lopdf::Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", lopdf::Object::Name(b"Form".to_vec()));
    dict.set(b"BBox", rect([-1000.0, -1000.0, 2000.0, 2000.0]));
    doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(dict, content.as_bytes().to_vec())))
}

fn rect(r: [f64; 4]) -> lopdf::Object {
    lopdf::Object::Array(r.iter().map(|v| lopdf::Object::Real(*v as f32)).collect())
}

/// A multi-page PDF of `pages`.
pub(crate) fn boxed_pdf(pages: &[BoxedPage]) -> Vec<u8> {
    let mut doc = lopdf::Document::new();
    let font = helvetica_font(&mut doc);
    let mut tree = lopdf::Dictionary::new();
    tree.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
    tree.set(b"Count", lopdf::Object::Integer(pages.len() as i64));
    let pages_id = doc.add_object(lopdf::Object::Dictionary(tree));
    let mut kids = Vec::new();
    for p in pages {
        let cid = doc.add_object(lopdf::Object::Stream(lopdf::Stream::new(
            lopdf::Dictionary::new(),
            p.content.as_bytes().to_vec(),
        )));
        let mut fonts = lopdf::Dictionary::new();
        fonts.set(b"F1", lopdf::Object::Reference(font));
        let mut res = lopdf::Dictionary::new();
        res.set(b"Font", lopdf::Object::Dictionary(fonts));
        if let Some(form) = &p.form {
            let mut xobjects = lopdf::Dictionary::new();
            xobjects.set(b"Fm0", lopdf::Object::Reference(form_xobject(&mut doc, form)));
            res.set(b"XObject", lopdf::Object::Dictionary(xobjects));
        }
        let mut page = lopdf::Dictionary::new();
        page.set(b"Type", lopdf::Object::Name(b"Page".to_vec()));
        page.set(b"Parent", lopdf::Object::Reference(pages_id));
        page.set(b"MediaBox", rect(p.media));
        if let Some(c) = p.crop {
            page.set(b"CropBox", rect(c));
        }
        if p.rotate != 0 {
            page.set(b"Rotate", lopdf::Object::Integer(p.rotate));
        }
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

/// Markdown of one page with the default options.
pub(crate) fn convert_boxed(page: BoxedPage) -> String {
    crate::convert_pdf_bytes_to_markdown(&boxed_pdf(&[page]), &crate::ConversionOptions::default())
        .expect("synthetic page converts")
        .markdown
}

/// One run placed by `Tm` (the geometry engine's shape).
pub(crate) fn tm_line(x: f64, y: f64, s: &str) -> String {
    format!("BT /F1 9 Tf 1 0 0 1 {x} {y} Tm ({}) Tj ET\n", pdf_string(s))
}

/// A block of lines placed by the CTM and advanced by `T*` only: no `Tm`, no
/// horizontal `Td`, so the page is read by the string walker.
pub(crate) fn walker_block(x: f64, y: f64, lines: &[&str]) -> String {
    let mut s = format!("q 1 0 0 1 {x} {y} cm BT /F1 11 Tf 14 TL");
    for (i, ln) in lines.iter().enumerate() {
        s.push_str(if i == 0 { " 0 0 Td" } else { " T*" });
        s.push_str(&format!(" ({}) Tj", pdf_string(ln)));
    }
    s.push_str(" ET Q\n");
    s
}

/// The same `content` shifted left by `dx`: how the right-hand page of a
/// spread draws it.
pub(crate) fn shifted(content: &str, dx: f64) -> String {
    format!("q 1 0 0 1 {} 0 cm\n{content}Q\n", -dx)
}

/// A horizontal rule from `x0` to `x1` at height `y`.
pub(crate) fn rule(x0: f64, x1: f64, y: f64) -> String {
    format!("0.5 w {x0} {y} m {x1} {y} l S\n")
}
