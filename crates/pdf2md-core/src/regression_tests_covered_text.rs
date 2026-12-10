// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Text painted over by a later opaque *coloured* fill. A report template
//! leaves its placeholder caption ("Figure A. Title, with ... style applied")
//! in every figure; the producer then paints the opaque caption band over it
//! and draws the real caption on top. Only the real caption is visible, but
//! both are in the content stream on almost the same baseline, so they used to
//! read as one interleaved line. Any opaque fill (not only paper white) hides
//! what it fully covers; a fill that is translucent, blended, soft-masked,
//! overprinted, a pattern, in an optional-content layer, clipped to glyph
//! outlines, drawn under the text, or only partly covering keeps the text.
//! All content is synthetic placeholder text.

use super::regression_tests_common::*;
use super::*;

const PAGE_W: i64 = 612;
const PAGE_H: i64 = 792;
const SIZE: f64 = 9.0;
/// Caption band (the template's coloured bar) in page space.
const BAND_X: f64 = 100.0;
const BAND_Y: f64 = 560.0;
const BAND_W: f64 = 408.0;
const BAND_H: f64 = 19.0;
/// Placeholder caption, painted first, and the real caption drawn on top of
/// the band about a point right of and four points above it.
const TEMPLATE_AT: (f64, f64) = (104.5, 562.0);
const REAL_AT: (f64, f64) = (105.9, 566.0);
const TEMPLATE: &str = "Figure A. Title, with figure title paragraph style applied";
const TEMPLATE_KEY: &str = "paragraph style applied";
const REAL: &str = "Figure A. Net housing values, 1998-2022 surveys";
/// Prose above and below the figure, never covered.
const PROSE: [(&str, f64); 2] = [
    ("Synthetic body prose introduces the housing figure below.", 640.0),
    ("Source: synthetic survey of household finances, placeholder.", 500.0),
];
/// Blue caption band colour (RGB, CMYK and spot tint forms).
const BLUE_RGB: &str = "0 0.33 0.55 rg";

/// One `Tm`-positioned run in the current fill colour `colour`.
fn run(colour: &str, (x, y): (f64, f64), s: &str) -> String {
    format!("BT {colour} /F1 {SIZE} Tf 1 0 0 1 {x} {y} Tm ({}) Tj ET\n", pdf_string(s))
}

fn prose() -> String {
    PROSE.iter().map(|(s, y)| run("0 g", (72.0, *y), s)).collect()
}

fn band(fill: &str) -> String {
    format!("q {fill} {BAND_X} {BAND_Y} {BAND_W} {BAND_H} re f Q\n")
}

/// Template caption, then `cover`, then the real caption (white on the band).
fn caption(cover: &str) -> String {
    format!("{}{}{cover}{}", prose(), run("1 g", TEMPLATE_AT, TEMPLATE), run("1 g", REAL_AT, REAL))
}

fn dict(pairs: Vec<(&str, lopdf::Object)>) -> lopdf::Object {
    let mut d = lopdf::Dictionary::new();
    for (k, v) in pairs {
        d.set(k.as_bytes(), v);
    }
    lopdf::Object::Dictionary(d)
}

/// How the default configuration stores its `/OFF` and `/ON` arrays: inline,
/// as indirect objects, as references to objects that do not exist, or `/OFF`
/// inline with only `/ON` dangling.
#[derive(Clone, Copy)]
enum Lists {
    Direct,
    Indirect,
    Dangling,
    DanglingOn,
}

/// Object number no synthetic document reaches: a dangling reference.
const MISSING_OBJECT: u32 = 9999;

/// One page; resources: `/F1`, spot `/CsSpot`, `/CsNone`, `/CsDnNone` (DeviceN
/// of `/None` colorants only), `/CsDnSpot` (DeviceN of a spot and `/None`), graphics states
/// `/GsHalf` `/GsMul` `/GsSoft` `/GsOp` `/GsOpOff`, optional content `/Oc1`
/// (off by default), `/OcOn` (listed on), `/OcBase` (listed nowhere: follows
/// `/BaseState`, off when `base_off`) and `/OcMd` (a membership dictionary of
/// `/OcOn`), a form `/FmBand` painting the band, and the same form marked
/// optional content `/FmBandOc` (`/Oc1`) and `/FmBandOn` (`/OcOn`).
fn page_pdf(content: &str, base_off: bool, lists: Lists) -> Vec<u8> {
    use lopdf::Object::{Array, Boolean, Integer, Name, Real, Reference, Stream};
    let name = |s: &str| Name(s.as_bytes().to_vec());
    let mut doc = lopdf::Document::new();
    let font_id = helvetica_font(&mut doc);
    let tint = doc.add_object(dict(vec![
        ("FunctionType", Integer(2)),
        ("Domain", Array(vec![Integer(0), Integer(1)])),
        ("C0", Array(vec![Integer(0), Integer(0), Integer(0), Integer(0)])),
        ("C1", Array(vec![Real(1.0), Real(0.4), Integer(0), Real(0.45)])),
        ("N", Integer(1)),
    ]));
    let sep = |colorant: &str| Array(vec![name("Separation"), name(colorant), name("DeviceCMYK"), Reference(tint)]);
    let devicen = |colorants: [&str; 2]| {
        let names = colorants.iter().map(|c| name(c)).collect();
        Array(vec![name("DeviceN"), Array(names), name("DeviceCMYK"), Reference(tint)])
    };
    let mut group = |label: &str| doc.add_object(dict(vec![("Type", name("OCG")), ("Name", lopdf::Object::string_literal(label))]));
    let (ocg, ocg_on, ocg_base) = (group("Print only"), group("Text"), group("Unlisted"));
    let ocmd = doc.add_object(dict(vec![("Type", name("OCMD")), ("OCGs", Reference(ocg_on))]));
    let form = |doc: &mut lopdf::Document, oc: Option<lopdf::ObjectId>| {
        let mut d = vec![
            ("Type", name("XObject")),
            ("Subtype", name("Form")),
            ("BBox", Array(vec![Integer(0), Integer(0), Integer(PAGE_W), Integer(PAGE_H)])),
        ];
        if let Some(oc) = oc {
            d.push(("OC", Reference(oc)));
        }
        let lopdf::Object::Dictionary(d) = dict(d) else { unreachable!() };
        doc.add_object(Stream(lopdf::Stream::new(d, band(BLUE_RGB).into_bytes())))
    };
    let (fm, fm_oc, fm_on) = (form(&mut doc, None), form(&mut doc, Some(ocg)), form(&mut doc, Some(ocg_on)));
    let res = dict(vec![
        ("Font", dict(vec![("F1", Reference(font_id))])),
        (
            "ColorSpace",
            dict(vec![
                ("CsSpot", sep("PANTONE 647")),
                ("CsNone", sep("None")),
                ("CsDnNone", devicen(["None", "None"])),
                ("CsDnSpot", devicen(["PANTONE 647", "None"])),
            ]),
        ),
        (
            "ExtGState",
            dict(vec![
                ("GsHalf", dict(vec![("ca", Real(0.5))])),
                ("GsMul", dict(vec![("BM", name("Multiply"))])),
                ("GsSoft", dict(vec![("SMask", dict(vec![("S", name("Luminosity"))]))])),
                ("GsOp", dict(vec![("op", Boolean(true)), ("OPM", Integer(1))])),
                ("GsOpOff", dict(vec![("op", Boolean(false)), ("ca", Real(1.0))])),
            ]),
        ),
        (
            "Properties",
            dict(vec![
                ("Oc1", Reference(ocg)),
                ("OcOn", Reference(ocg_on)),
                ("OcBase", Reference(ocg_base)),
                ("OcMd", Reference(ocmd)),
            ]),
        ),
        (
            "XObject",
            dict(vec![("FmBand", Reference(fm)), ("FmBandOc", Reference(fm_oc)), ("FmBandOn", Reference(fm_on))]),
        ),
    ]);
    let cid = doc.add_object(Stream(lopdf::Stream::new(lopdf::Dictionary::new(), content.as_bytes().to_vec())));
    let pages_id = doc.add_object(dict(vec![("Type", name("Pages")), ("Count", Integer(1))]));
    let pid = doc.add_object(dict(vec![
        ("Type", name("Page")),
        ("Parent", Reference(pages_id)),
        ("MediaBox", Array(vec![Integer(0), Integer(0), Integer(PAGE_W), Integer(PAGE_H)])),
        ("Contents", Reference(cid)),
        ("Resources", res),
    ]));
    doc.get_object_mut(pages_id).unwrap().as_dict_mut().unwrap().set(b"Kids", Array(vec![Reference(pid)]));
    let base = name(if base_off { "OFF" } else { "ON" });
    let (off, on) = (Array(vec![Reference(ocg)]), Array(vec![Reference(ocg_on)]));
    let (off, on) = match lists {
        Lists::Direct => (off, on),
        Lists::Indirect => (Reference(doc.add_object(off)), Reference(doc.add_object(on))),
        Lists::Dangling => (Reference((MISSING_OBJECT, 0)), Reference((MISSING_OBJECT, 0))),
        Lists::DanglingOn => (off, Reference((MISSING_OBJECT, 0))),
    };
    let config = dict(vec![("BaseState", base), ("OFF", off), ("ON", on)]);
    let groups = Array(vec![Reference(ocg), Reference(ocg_on), Reference(ocg_base)]);
    let catalog = doc.add_object(dict(vec![
        ("Type", name("Catalog")),
        ("Pages", Reference(pages_id)),
        ("OCProperties", dict(vec![("OCGs", groups), ("D", config)])),
    ]));
    doc.trailer.set(b"Root", Reference(catalog));
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).expect("save synthetic pdf");
    bytes
}

fn convert(content: &str) -> String {
    convert_with_base(content, false)
}

fn convert_with_base(content: &str, base_off: bool) -> String {
    convert_with_lists(content, base_off, Lists::Direct)
}

fn convert_with_lists(content: &str, base_off: bool, lists: Lists) -> String {
    convert_pdf_bytes_to_markdown(&page_pdf(content, base_off, lists), &ConversionOptions::default())
        .expect("synthetic pdf must convert")
        .markdown
}

fn assert_prose(md: &str, ctx: &str) {
    let plain = strip_emphasis(md);
    for (s, _) in PROSE {
        assert_eq!(count_occurrences(&plain, s), 1, "{ctx}: prose `{s}` stays:\n{md}");
    }
}

/// Opaque coloured bands, set every way a producer sets a fill colour.
const OPAQUE_BANDS: [(&str, &str); 8] = [
    ("rgb", BLUE_RGB),
    ("gray", "0.4 g"),
    ("cmyk", "1 0.4 0 0.45 k"),
    ("spot", "/CsSpot cs 1 scn"),
    ("devicen-spot", "/CsDnSpot cs 1 0 scn"),
    ("device-rgb-scn", "/DeviceRGB cs 0 0.33 0.55 sc"),
    ("initial-black", ""),
    ("explicit-opaque-gs", "/GsOpOff gs 0 0.33 0.55 rg"),
];

#[test]
fn caption_band_painted_over_template_caption_hides_it() {
    for (label, fill) in OPAQUE_BANDS {
        let md = convert(&caption(&band(fill)));
        let ctx = format!("band={label}");
        let plain = strip_emphasis(&md);
        assert_prose(&md, &ctx);
        assert_eq!(count_occurrences(&plain, TEMPLATE_KEY), 0, "{ctx}: covered template caption is hidden:\n{md}");
        assert_eq!(count_occurrences(&plain, REAL), 1, "{ctx}: real caption reads once, unspliced:\n{md}");
        assert!(!md.contains("F igure"), "{ctx}: no split word:\n{md}");
    }
}

#[test]
fn caption_band_painted_inside_a_form_xobject_hides_the_page_template() {
    let md = convert(&caption("/FmBand Do\n"));
    let plain = strip_emphasis(&md);
    assert_eq!(count_occurrences(&plain, TEMPLATE_KEY), 0, "form band hides:\n{md}");
    assert_eq!(count_occurrences(&plain, REAL), 1, "{md}");
}

/// Covered black lines inside the band area, with no caption drawn on top,
/// so a kept line reads cleanly.
const COVERED: [(&str, f64); 2] = [("Covered line alpha", 569.0), ("Covered line beta", 562.0)];

fn covered_lines() -> String {
    COVERED.iter().map(|(s, y)| run("0 g", (110.0, *y), s)).collect()
}

fn covered_count(md: &str) -> usize {
    let plain = strip_emphasis(md);
    COVERED.iter().map(|(s, _)| count_occurrences(&plain, s)).sum()
}

#[test]
fn fills_that_do_not_hide_keep_the_text() {
    // Control: the opaque band does hide both covered lines.
    let hidden = convert(&format!("{}{}{}", prose(), covered_lines(), band(BLUE_RGB)));
    assert_prose(&hidden, "control");
    assert_eq!(covered_count(&hidden), 0, "control: opaque band hides:\n{hidden}");
    let (x1, y1) = (BAND_X + BAND_W, BAND_Y + BAND_H);
    let keeps = [
        ("translucent", band(&format!("/GsHalf gs {BLUE_RGB}"))),
        ("multiply", band(&format!("/GsMul gs {BLUE_RGB}"))),
        ("soft-mask", band(&format!("/GsSoft gs {BLUE_RGB}"))),
        ("overprint", band("/GsOp gs /CsSpot cs 1 scn")),
        ("pattern", band("/Pattern cs /P0 scn")),
        // A pattern space selected but no pattern set paints nothing.
        ("pattern-space-initial", band("/Pattern cs")),
        ("separation-none", band("/CsNone cs 1 scn")),
        // DeviceN whose colorants are all `/None` paints nothing.
        ("devicen-none", band("/CsDnNone cs 1 1 scn")),
        ("stroke", format!("q {BLUE_RGB} 0 0.33 0.55 RG {BAND_X} {BAND_Y} {BAND_W} {BAND_H} re S Q\n")),
        ("optional-content", format!("/OC /Oc1 BDC {}EMC\n", band(BLUE_RGB))),
        ("optional-content-form", "/FmBandOc Do\n".to_string()),
        ("form-in-optional-content", "/OC /Oc1 BDC /FmBand Do EMC\n".to_string()),
        ("membership-dictionary", format!("/OC /OcMd BDC {}EMC\n", band(BLUE_RGB))),
        ("unresolved-property", format!("/OC /OcMissing BDC {}EMC\n", band(BLUE_RGB))),
        ("nested-in-optional-content", format!("/OC /Oc1 BDC /Span BMC {}EMC EMC\n", band(BLUE_RGB))),
        // A text clip: the fill paints only inside the glyphs `XX` (Tr 7).
        ("text-clip", format!("q BT 7 Tr /F1 30 Tf 1 0 0 1 400 300 Tm (XX) Tj ET {}Q\n", band(BLUE_RGB))),
        ("triangle", format!("q {BLUE_RGB} {BAND_X} {BAND_Y} m {x1} {BAND_Y} l {x1} {y1} l h f Q\n")),
    ];
    for (label, cover) in keeps {
        let md = convert(&format!("{}{}{cover}", prose(), covered_lines()));
        assert_prose(&md, label);
        assert_eq!(covered_count(&md), COVERED.len(), "{label}: covered lines are kept:\n{md}");
    }
}

#[test]
fn band_painted_before_the_text_does_not_hide_it() {
    let md = convert(&format!("{}{}{}", prose(), band(BLUE_RGB), covered_lines()));
    assert_eq!(covered_count(&md), COVERED.len(), "text on top of a band stays:\n{md}");
}

#[test]
fn optional_content_ends_at_its_emc() {
    // The band after the optional layer closes is painted and hides.
    let md = convert(&format!("{}{}/OC /Oc1 BDC EMC {}", prose(), covered_lines(), band(BLUE_RGB)));
    assert_eq!(covered_count(&md), 0, "band after EMC hides:\n{md}");
}

#[test]
fn text_clip_ends_with_its_saved_state() {
    // The glyph clip is undone by `Q`; a later band paints in full again.
    let clip = "q BT 7 Tr /F1 30 Tf 1 0 0 1 400 300 Tm (XX) Tj ET Q\n";
    let md = convert(&format!("{}{}{clip}{}", prose(), covered_lines(), band(BLUE_RGB)));
    assert_eq!(covered_count(&md), 0, "band after the clip's Q hides:\n{md}");
}

#[test]
fn partly_covered_line_keeps_its_uncovered_words() {
    // A band over only the left part of a line: the words right of it stay.
    let line = "Leftcovered words then visible tail words";
    let content = format!("{}{}q {BLUE_RGB} 100 555 40 20 re f Q\n", prose(), run("0 g", (102.0, 562.0), line));
    let md = convert(&content);
    assert!(strip_emphasis(&md).contains("visible tail words"), "uncovered words stay:\n{md}");
}

#[test]
fn layers_visible_by_default_still_hide() {
    // Layout producers put every object in a layer that is on by default.
    let covers = [
        ("listed-on", format!("/OC /OcOn BDC {}EMC\n", band(BLUE_RGB))),
        ("base-state-on", format!("/OC /OcBase BDC {}EMC\n", band(BLUE_RGB))),
        ("form-listed-on", "/FmBandOn Do\n".to_string()),
    ];
    for (label, cover) in covers {
        let md = convert(&format!("{}{}{cover}", prose(), covered_lines()));
        assert_prose(&md, label);
        assert_eq!(covered_count(&md), 0, "{label}: a visible layer hides:\n{md}");
    }
}

#[test]
fn base_state_off_hides_unlisted_layers_only() {
    let content = |oc: &str| format!("{}{}/OC /{oc} BDC {}EMC\n", prose(), covered_lines(), band(BLUE_RGB));
    let off = convert_with_base(&content("OcBase"), true);
    assert_eq!(covered_count(&off), COVERED.len(), "unlisted layer is off under BaseState OFF:\n{off}");
    let on = convert_with_base(&content("OcOn"), true);
    assert_eq!(covered_count(&on), 0, "a layer listed on stays on:\n{on}");
}

#[test]
fn layer_lists_stored_as_indirect_objects_are_read() {
    let content = |oc: &str| format!("{}{}/OC /{oc} BDC {}EMC\n", prose(), covered_lines(), band(BLUE_RGB));
    let off = convert_with_lists(&content("Oc1"), false, Lists::Indirect);
    assert_eq!(covered_count(&off), COVERED.len(), "layer in an indirect /OFF is off:\n{off}");
    let on = convert_with_lists(&content("OcOn"), true, Lists::Indirect);
    assert_eq!(covered_count(&on), 0, "layer in an indirect /ON stays on under BaseState OFF:\n{on}");
}

#[test]
fn unresolvable_layer_list_may_hide_the_layer() {
    // `/OFF` points at no object: whether `/OcBase` is off is unknown.
    let content = format!("{}{}/OC /OcBase BDC {}EMC\n", prose(), covered_lines(), band(BLUE_RGB));
    let md = convert_with_lists(&content, false, Lists::Dangling);
    assert_eq!(covered_count(&md), COVERED.len(), "unresolvable /OFF keeps the text:\n{md}");
    // Under `/BaseState /OFF` a layer is on only if `/ON` lists it.
    let content = format!("{}{}/OC /OcOn BDC {}EMC\n", prose(), covered_lines(), band(BLUE_RGB));
    let md = convert_with_lists(&content, true, Lists::DanglingOn);
    assert_eq!(covered_count(&md), COVERED.len(), "unresolvable /ON keeps the text:\n{md}");
}
