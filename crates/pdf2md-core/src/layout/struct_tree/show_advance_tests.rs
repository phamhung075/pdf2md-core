// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A text-show moves the text position on the tagged-PDF path too (PDF 32000-1
//! §9.4.4): a show that follows another with no `Td`/`Tm` between them starts
//! where the first one ended. Word draws one line as many shows (a run per
//! formatting change, kerning in `TJ` arrays), so when every show restarted at
//! the line origin the runs of a line overlapped, and re-reading them by `x`
//! interleaved their letters ("bOillioctoben inr" for "billion in October").
//! Synthetic content.

use super::tests::build_tagged_doc;
use super::*;
use crate::text_gstate_fixture::gid_hex;
use lopdf::{dictionary, Object, Stream};

/// Every glyph of the fixture fonts is half an em wide.
const GLYPH_WIDTH: i64 = 500;
/// The fixture's font size and the line origin its content stream sets.
const SIZE: f64 = 12.0;
const ORIGIN_X: f64 = 72.0;
const ORIGIN_Y: f64 = 720.0;
/// Device-space slack for comparing run positions.
const EPS: f64 = 1e-6;

/// The tagged fixture with MCID 1 drawn by `shows` (text-state operators and
/// shows at 12 pt from `(72, 720)`) in the monospaced WinAnsi font `F1`, the
/// metric-less non-standard font `F2` (no `/Widths`) or the monospaced
/// Identity-H font `F3`.
fn tagged_doc_with_shows(shows: &str) -> (Document, ObjectId) {
    let (mut doc, page_id) = build_tagged_doc();
    let simple = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "SyntheticMono",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 126,
        "Widths" => Object::Array(vec![Object::Integer(GLYPH_WIDTH); 95]),
    });
    let cid_font = add_mono_cid_font(&mut doc);
    let no_metrics = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "SyntheticNoMetrics",
        "Encoding" => "WinAnsiEncoding",
    });
    let content = format!(
        "BT /F1 18 Tf 72 750 Td /H1 <</MCID 0>> BDC (Document Title) Tj EMC ET\n\
         BT /F1 {SIZE} Tf {ORIGIN_X} {ORIGIN_Y} Td /P <</MCID 1>> BDC {shows} EMC ET\n\
         BT /F1 12 Tf 72 700 Td /P <</MCID 2>> BDC (Second line keeps right on going.) Tj EMC ET\n"
    );
    let page = doc.get_dictionary(page_id).expect("fixture page").clone();
    let content_id = page.get(b"Contents").and_then(Object::as_reference).expect("contents ref");
    doc.objects
        .insert(content_id, Object::Stream(Stream::new(Dictionary::new(), content.into_bytes())));
    let fonts = doc
        .get_dictionary_mut(page_id)
        .expect("fixture page")
        .get_mut(b"Resources")
        .and_then(Object::as_dict_mut)
        .and_then(|r| r.get_mut(b"Font"))
        .and_then(Object::as_dict_mut)
        .expect("font dict");
    fonts.set(b"F1", Object::Reference(simple));
    fonts.set(b"F2", Object::Reference(no_metrics));
    fonts.set(b"F3", Object::Reference(cid_font));
    (doc, page_id)
}

/// A Type0 / Identity-H font (two bytes per code) whose every glyph is
/// [`GLYPH_WIDTH`] wide, with the standard-order `/ToUnicode` of
/// [`gid_hex`].
fn add_mono_cid_font(doc: &mut Document) -> ObjectId {
    let base = crate::text_gstate_fixture::add_standard_order_cid_font(doc);
    let desc_id = doc
        .get_dictionary(base)
        .ok()
        .and_then(|f| f.get(b"DescendantFonts").ok())
        .and_then(|d| d.as_array().ok())
        .and_then(|a| a.first())
        .and_then(|o| o.as_reference().ok())
        .expect("descendant font");
    let desc = doc.get_dictionary_mut(desc_id).expect("descendant dict");
    desc.set("DW", GLYPH_WIDTH);
    // One range covering every glyph id the fixture's `gid_hex` emits.
    desc.set("W", Object::Array(vec![0.into(), 0xFFFF.into(), GLYPH_WIDTH.into()]));
    base
}

/// The `x` of every run MCID 1 collected, in stream order, with its text.
fn run_starts(shows: &str) -> Vec<(String, f64)> {
    let (doc, page_id) = tagged_doc_with_shows(shows);
    let map = extract_marked_content(&doc, page_id);
    map.get(&1).expect("MCID 1 text").spans.iter().map(|s| (s.text.clone(), s.x)).collect()
}

/// The `x` at which the run `text` starts.
fn start_of(runs: &[(String, f64)], text: &str) -> f64 {
    runs.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("no run {text:?} in {runs:?}")).1
}

/// Device width of `glyphs` monospaced glyphs at the fixture size.
fn glyphs(n: usize) -> f64 {
    n as f64 * GLYPH_WIDTH as f64 / 1000.0 * SIZE
}

#[test]
fn a_show_after_a_plain_show_starts_where_it_ended() {
    let runs = run_starts("(billion in ) Tj (October) Tj");
    let want = ORIGIN_X + glyphs("billion in ".len());
    assert!((start_of(&runs, "October") - want).abs() < EPS, "{runs:?}");
}

#[test]
fn a_show_after_an_array_keeps_its_kerning() {
    // 3 + 8 glyphs, and the -100 kern moves the position right by 0.1 em.
    let runs = run_starts("[(bil) -100 (lion in )] TJ (October) Tj");
    let want = ORIGIN_X + glyphs(11) + 0.1 * SIZE;
    assert!((start_of(&runs, "October") - want).abs() < EPS, "{runs:?}");
}

#[test]
fn char_and_word_spacing_move_the_next_show() {
    // "in " is three codes and one space: 3 Tc and 1 Tw beyond its glyphs.
    let (tc, tw) = (2.0, 3.0);
    let want = ORIGIN_X + glyphs(3) + 3.0 * tc + tw;
    for shows in [
        format!("{tc} Tc {tw} Tw (in ) Tj (October) Tj"),
        format!("{tc} Tc {tw} Tw [(in )] TJ (October) Tj"),
    ] {
        let runs = run_starts(&shows);
        assert!((start_of(&runs, "October") - want).abs() < EPS, "{shows}: {runs:?}");
    }
}

#[test]
fn horizontal_scaling_moves_the_next_show() {
    let (tc, scale) = (2.0, 0.5);
    let want = ORIGIN_X + (glyphs(3) + 3.0 * tc) * scale;
    for shows in [
        format!("{tc} Tc 50 Tz (in ) Tj (October) Tj"),
        format!("{tc} Tc 50 Tz [(in )] TJ (October) Tj"),
    ] {
        let runs = run_starts(&shows);
        assert!((start_of(&runs, "October") - want).abs() < EPS, "{shows}: {runs:?}");
    }
}

#[test]
fn char_spacing_counts_codes_not_bytes_in_a_two_byte_font() {
    // "in" is two codes (four bytes) in the Identity-H font.
    let tc = 2.0;
    let want = ORIGIN_X + glyphs(2) + 2.0 * tc;
    for (shows, next) in [
        (format!("/F3 {SIZE} Tf {tc} Tc {} Tj {} Tj", gid_hex("in"), gid_hex("Oct")), "Oct"),
        (format!("/F3 {SIZE} Tf {tc} Tc [{} {}] TJ", gid_hex("in"), gid_hex("Oct")), "Oct"),
    ] {
        let runs = run_starts(&shows);
        assert!((start_of(&runs, next) - want).abs() < EPS, "{shows}: {runs:?}");
    }
}

#[test]
fn a_string_without_widths_advances_half_an_em_per_code() {
    // The glyph engine's fallback for a font with no metrics: 500/1000 em for
    // every code of a plain show, not once per string.
    let runs = run_starts(&format!("/F2 {SIZE} Tf (in ) Tj (October) Tj"));
    let want = ORIGIN_X + glyphs("in ".len());
    assert!((start_of(&runs, "October") - want).abs() < EPS, "{runs:?}");
}

#[test]
fn a_currency_line_drawn_as_several_shows_reads_in_order() {
    // A literal `$` sends the paragraph through the span-ordered math
    // renderer, which reads the runs by `x`.
    let (doc, page_id) = tagged_doc_with_shows(
        "($8.3) Tj ( ) Tj [(billion) -4 ( to )] TJ ($33.7) Tj ( ) Tj [(billion in )] TJ (October.) Tj",
    );
    let tagged = extract_tagged_page(&doc, page_id, true).expect("tagged extraction must succeed");
    assert!(
        tagged.text.contains("$8.3 billion to $33.7 billion in October."),
        "{}",
        tagged.text
    );
}
