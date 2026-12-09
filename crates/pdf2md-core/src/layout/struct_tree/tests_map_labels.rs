// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A tagged choropleth map: one marked-content item holds a state code
//! centred over its value ("WA" above "14", "OR" above "$20.4"). Math
//! synthesis read each stack as a bar-less fraction and wrote
//! `$\frac{WA}{14}$` and the invalid `$\frac{OR}{$20.4}$`. Synthetic
//! fixture built on `build_tagged_doc`.

use super::tests::build_tagged_doc;
use super::*;
use lopdf::{dictionary, Object, Stream};

/// Map label size and the baseline drop from a code to its value (pt).
const LABEL_SIZE: f64 = 7.0;
const LABEL_DROP: f64 = 8.5;
/// Helvetica advances (1/1000 em) of the label glyphs used below.
const HELVETICA_W: f64 = 944.0;
const HELVETICA_A: f64 = 667.0;
const HELVETICA_O: f64 = 778.0;
const HELVETICA_R: f64 = 722.0;
const HELVETICA_T: f64 = 611.0;
const HELVETICA_N: f64 = 556.0;
const HELVETICA_F: f64 = 611.0;
const HELVETICA_DIGIT: f64 = 556.0;
const HELVETICA_DOLLAR: f64 = 556.0;
const HELVETICA_PERIOD: f64 = 278.0;
const EM: f64 = 1000.0;

/// `BT … ET` drawing `code` at `(x, y)` and `value` centred below it, both
/// inside marked-content `mcid`.
fn label(mcid: i64, x: f64, y: f64, code: (&str, f64), value: (&str, f64)) -> String {
    let shift = (code.1 - value.1) * LABEL_SIZE / EM / 2.0;
    format!(
        "BT\n/F1 {LABEL_SIZE} Tf\n{x} {y} Td\nBDC /Span << /MCID {mcid} >>\n({}) Tj\n{shift:.3} -{LABEL_DROP} Td\n({}) Tj\nEMC\nET\n",
        code.0, value.0
    )
}

#[test]
fn tagged_map_labels_are_not_fractions() {
    let (mut doc, page_id) = build_tagged_doc();
    let mut content = String::from("BT\n/F1 18 Tf\n72 750 Td\nBDC /Span << /MCID 0 >>\n(Document Title) Tj\nEMC\nET\n");
    content.push_str(&label(1, 100.0, 600.0, ("WA", HELVETICA_W + HELVETICA_A), ("14", 2.0 * HELVETICA_DIGIT)));
    let amount = HELVETICA_DOLLAR + 3.0 * HELVETICA_DIGIT + HELVETICA_PERIOD;
    content.push_str(&label(2, 300.0, 500.0, ("OR", HELVETICA_O + HELVETICA_R), ("$20.4", amount)));
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    doc.get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .expect("fixture page")
        .set("Contents", content_id);
    let tagged = extract_tagged_page(&doc, page_id, true).expect("tagged extraction must succeed");
    assert!(!tagged.text.contains("\\frac"), "a map label became a fraction: {}", tagged.text);
    for part in ["WA", "14", "OR", "$20.4"] {
        assert!(tagged.text.contains(part), "label part {part:?} lost: {}", tagged.text);
    }
}

#[test]
fn tagged_capital_fraction_still_becomes_a_fraction() {
    // Positive control for the map-label rule: the Nernst term RT over nF is
    // letters over letters, not a region code over its value.
    let (mut doc, page_id) = build_tagged_doc();
    let mut content = String::from("BT\n/F1 18 Tf\n72 750 Td\nBDC /Span << /MCID 0 >>\n(Document Title) Tj\nEMC\nET\n");
    content.push_str(&label(1, 100.0, 600.0, ("RT", HELVETICA_R + HELVETICA_T), ("nF", HELVETICA_N + HELVETICA_F)));
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    doc.get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .expect("fixture page")
        .set("Contents", content_id);
    let tagged = extract_tagged_page(&doc, page_id, true).expect("tagged extraction must succeed");
    assert!(tagged.text.contains(r"\frac{RT}{nF}"), "RT over nF lost its fraction: {}", tagged.text);
}
