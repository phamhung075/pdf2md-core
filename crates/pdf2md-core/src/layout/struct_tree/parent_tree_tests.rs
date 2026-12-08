// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `/ParentTree` page entries as real producers write them (ISO 32000
//! §14.7.4.4): the page's value is an array indexed by MCID whose item is the
//! *immediate parent* StructElem of that marked-content run. So a paragraph of
//! N lines is listed N times, a `Span` nested inside it is listed next to its
//! own parent, and the array itself is frequently an indirect object. Each
//! element's text must still be emitted exactly once. Synthetic fixtures.

use super::tests::build_tagged_doc;
use super::*;
use lopdf::dictionary;

const LINE_ONE: &str = "First paragraph sentence one and it flows on.";
const LINE_TWO: &str = "Second line keeps right on going.";
const HEADING: &str = "# Document Title";

/// The fixture's `(heading, paragraph)` element ids, read from its `Sect`.
fn heading_and_paragraph(doc: &Document) -> (ObjectId, ObjectId) {
    let root_id = struct_root_id(doc).expect("struct root");
    let root = doc.get_object(root_id).unwrap().as_dict().unwrap();
    let sect_id = root.get(b"K").unwrap().as_array().unwrap()[0].as_reference().unwrap();
    let sect = doc.get_object(sect_id).unwrap().as_dict().unwrap();
    let kids = sect.get(b"K").unwrap().as_array().unwrap();
    (kids[0].as_reference().unwrap(), kids[1].as_reference().unwrap())
}

/// Replace page 0's `/ParentTree` value with `entries`, stored as an
/// indirect array object when `indirect` is set (as InDesign exports do).
fn set_page_parent_tree(doc: &mut Document, entries: Vec<ObjectId>, indirect: bool) {
    let root_id = struct_root_id(doc).expect("struct root");
    let root = doc.get_object(root_id).unwrap().as_dict().unwrap().clone();
    let pt_ref = root.get(b"ParentTree").unwrap().as_reference().unwrap();
    let arr = Object::Array(entries.into_iter().map(Object::Reference).collect());
    let value = if indirect { Object::Reference(doc.add_object(arr)) } else { arr };
    let pt = dictionary! { "Nums" => Object::Array(vec![Object::Integer(0), value]) };
    doc.objects.insert(pt_ref, Object::Dictionary(pt));
}

fn assert_each_once(text: &str) {
    for needle in [HEADING, LINE_ONE, LINE_TWO] {
        assert_eq!(text.matches(needle).count(), 1, "{needle:?} must be emitted exactly once: {text}");
    }
}

#[test]
fn indirect_parent_tree_array_with_per_mcid_parents_emits_each_element_once() {
    // MCID 0 -> H1, MCIDs 1 and 2 -> the same P (one entry per line), the
    // array held in its own object. The duplicate-reference dedupe used to be
    // skipped for an indirect array, so the P was walked once per line.
    let (mut doc, page_id) = build_tagged_doc();
    let (h1, p1) = heading_and_paragraph(&doc);
    set_page_parent_tree(&mut doc, vec![h1, p1, p1], true);
    let tagged = extract_tagged_page(&doc, page_id, false).expect("tagged extraction must succeed");
    assert_each_once(&tagged.text);
}

#[test]
fn nested_span_listed_beside_its_parent_paragraph_is_emitted_once() {
    // MCID 1 sits in a `Span` nested inside the P; the ParentTree lists both
    // the Span (for MCID 1) and the P (for MCID 2). Walking the P already
    // emits the Span's text, so the Span must not be walked again on its own.
    let (mut doc, page_id) = build_tagged_doc();
    let (h1, p1) = heading_and_paragraph(&doc);
    let span = doc.add_object(dictionary! {
        "Type" => "StructElem", "S" => "Span", "P" => p1, "Pg" => page_id, "K" => Object::Integer(1),
    });
    let mut p = doc.get_object(p1).unwrap().as_dict().unwrap().clone();
    p.set(b"K", Object::Array(vec![Object::Reference(span), Object::Integer(2)]));
    doc.objects.insert(p1, Object::Dictionary(p));
    set_page_parent_tree(&mut doc, vec![h1, span, p1], false);
    let tagged = extract_tagged_page(&doc, page_id, false).expect("tagged extraction must succeed");
    assert_each_once(&tagged.text);
    assert!(
        tagged.text.find(LINE_ONE) < tagged.text.find(LINE_TWO),
        "the paragraph keeps its line order: {}",
        tagged.text
    );
}

/// Replace page 0's content with one `/MCID i` run per line, top to bottom.
fn set_page_lines(doc: &mut Document, page_id: ObjectId, lines: &[&str]) {
    let mut s = String::from("BT\n/F1 12 Tf\n72 750 Td\n");
    for (i, l) in lines.iter().enumerate() {
        s.push_str(&format!("BDC /Span << /MCID {i} >>\n({l}) Tj\nEMC\n0 -16 Td\n"));
    }
    s.push_str("ET\n");
    let page = doc.get_object(page_id).unwrap().as_dict().unwrap().clone();
    let cid = page.get(b"Contents").unwrap().as_reference().unwrap();
    doc.objects.insert(cid, Object::Stream(lopdf::Stream::new(dictionary! {}, s.into_bytes())));
}

fn elem(doc: &mut Document, role: &str, page_id: ObjectId, k: Object) -> ObjectId {
    doc.add_object(dictionary! { "Type" => "StructElem", "S" => role, "Pg" => page_id, "K" => k })
}

fn refs_of(ids: &[ObjectId]) -> Object {
    Object::Array(ids.iter().copied().map(Object::Reference).collect())
}

/// A `Story` holding a lead line (MCID 0) and a producer-role table (`Tbl`,
/// RoleMap'd to `Table`) whose children are `rows`. Every leaf is listed in
/// the ParentTree beside the `Story`, as InDesign writes it.
fn tagged_table_page(lines: &[&str], build_rows: impl FnOnce(&mut Document, ObjectId) -> (Vec<ObjectId>, Vec<ObjectId>)) -> (Document, ObjectId) {
    let (mut doc, page_id) = build_tagged_doc();
    set_page_lines(&mut doc, page_id, lines);
    let root_id = struct_root_id(&doc).unwrap();
    let mut rd = doc.get_object(root_id).unwrap().as_dict().unwrap().clone();
    rd.set(b"RoleMap", dictionary! { "Tbl" => "Table" });
    doc.objects.insert(root_id, Object::Dictionary(rd));
    let (table_kids, leaves) = build_rows(&mut doc, page_id);
    let table = elem(&mut doc, "Tbl", page_id, refs_of(&table_kids));
    let story = elem(&mut doc, "Story", page_id, Object::Array(vec![Object::Integer(0), Object::Reference(table)]));
    set_page_parent_tree(&mut doc, std::iter::once(story).chain(leaves).collect(), true);
    (doc, page_id)
}

fn cell(doc: &mut Document, role: &str, page_id: ObjectId, mcid: i64) -> ObjectId {
    elem(doc, role, page_id, Object::Integer(mcid))
}

#[test]
fn caption_of_a_table_nested_in_a_listed_container_is_kept() {
    // The GFM table renderer only emits TD/TH cells, so a `Caption` under the
    // table is not covered by walking the `Story`: it must still be emitted.
    let lines = ["Story lead line text", "Table 3 Caption about revenue", "Alpha", "Beta", "Gamma", "Delta"];
    let (doc, page_id) = tagged_table_page(&lines, |doc, pg| {
        let cap = cell(doc, "Caption", pg, 1);
        let tds: Vec<ObjectId> = (2..6).map(|m| cell(doc, "TD", pg, m)).collect();
        let tr1 = elem(doc, "TR", pg, refs_of(&tds[..2]));
        let tr2 = elem(doc, "TR", pg, refs_of(&tds[2..]));
        (vec![cap, tr1, tr2], std::iter::once(cap).chain(tds).collect())
    });
    let t = extract_tagged_page(&doc, page_id, false).expect("tagged extraction").text;
    for needle in lines {
        assert_eq!(t.matches(needle).count(), 1, "{needle:?} must be emitted exactly once: {t}");
    }
}

#[test]
fn every_header_row_of_a_table_nested_in_a_listed_container_is_kept() {
    // The table renderer keeps only the last `TH` row, so a listed `TH` is
    // not covered by its ancestor and must not be dropped as nested.
    let lines = ["Story lead line text", "Region", "Quarter", "Revenue", "Margin", "North", "Q3"];
    let (doc, page_id) = tagged_table_page(&lines, |doc, pg| {
        let cells: Vec<ObjectId> = (1..7).map(|m| cell(doc, if m < 5 { "TH" } else { "TD" }, pg, m)).collect();
        let rows: Vec<ObjectId> = cells.chunks(2).map(|c| elem(doc, "TR", pg, refs_of(c))).collect();
        (rows, cells)
    });
    let t = extract_tagged_page(&doc, page_id, false).expect("tagged extraction").text;
    for needle in lines {
        assert!(t.contains(needle), "{needle:?} lost: {t}");
    }
    for needle in ["North", "Q3"] {
        assert_eq!(t.matches(needle).count(), 1, "body cell {needle:?} must be emitted exactly once: {t}");
    }
}
