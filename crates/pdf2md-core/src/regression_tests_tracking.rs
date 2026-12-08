// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Tracked (letter-spaced) text must keep its words whole.
//!
//! `Tc` is added once per character *code* (PDF 32000-1 §9.3.2). A running
//! title drawn through a two-byte CID font with `0.1 Tc` and a `TJ` kern inside
//! a word (`[(… Ser) 37.3 (vice Da) 18.1 (ta Book)]`) read `Ser vice Da ta`:
//! the glyph walker advanced the text matrix by `Tc` per *byte*, so every
//! fragment after a kern started one `Tc` per glyph too far right and the
//! word-gap test fired inside the word. Synthetic fixtures only: the CID font
//! is `text_gstate_fixture`'s standard-order font, every other font Helvetica.

use crate::text_gstate_fixture::{add_helvetica, add_standard_order_cid_font, gid_hex};
use crate::{convert_pdf_bytes_to_markdown, ConversionOptions};
use lopdf::{dictionary, Dictionary, Document, Object, Stream};

const TITLE: &str = "Internal Revenue Service Data Book";
/// Highest glyph id the fixture font draws (`z` in the standard order).
const LAST_GID: i64 = 0x5D;
/// Uniform glyph width of the fixture CID font, in 1/1000 em. The IRS font
/// carries a real `/W` table; a `/W`-less font measures runs by a fallback.
const GLYPH_WIDTH: i64 = 556;

/// One-page PDF over `content` with `F1` = the standard-order CID font (given
/// a `/W` table) and `F2` = Helvetica.
fn tracked_pdf(content: &str) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let f1 = add_standard_order_cid_font(&mut doc);
    let desc = doc
        .get_dictionary(f1)
        .and_then(|d| d.get(b"DescendantFonts"))
        .and_then(|o| o.as_array())
        .and_then(|a| a[0].as_reference())
        .expect("fixture CID font has a descendant");
    if let Ok(Object::Dictionary(d)) = doc.get_object_mut(desc) {
        d.set("W", vec![0.into(), LAST_GID.into(), GLYPH_WIDTH.into()]);
    }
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

fn convert(content: &str, detect_layout: bool) -> String {
    let opts = ConversionOptions { detect_layout, ..ConversionOptions::default() };
    let pdf = tracked_pdf(content);
    convert_pdf_bytes_to_markdown(&pdf, &opts).expect("synthetic pdf must convert").markdown
}

/// The IRS running-title shape: CID font, `0.1 Tc` (0.1 em of tracking at the
/// 10x text matrix), `-0.1 Tw`, and positive `TJ` kerns inside `Service` and
/// `Data`.
fn cid_tracked_tj_title() -> String {
    format!(
        "BT /F1 1 Tf 0.1 Tc -0.1 Tw 10 0 0 10 72 760 Tm [{} 37.3 {} 18.1 {}] TJ ET\n",
        gid_hex("Internal Revenue Ser"),
        gid_hex("vice Da"),
        gid_hex("ta Book"),
    )
}

/// The same title as consecutive `Tj` strings: the text matrix advance after a
/// `Tj` carries the same per-code `Tc` term.
fn cid_tracked_tj_strings() -> String {
    format!(
        "BT /F1 1 Tf 0.1 Tc -0.1 Tw 10 0 0 10 72 760 Tm {} Tj {} Tj {} Tj ET\n",
        gid_hex("Internal Revenue Ser"),
        gid_hex("vice Da"),
        gid_hex("ta Book"),
    )
}

#[test]
fn cid_tracked_title_with_tj_kerns_keeps_words_on_the_geometry_path() {
    let md = convert(&cid_tracked_tj_title(), true);
    assert!(md.contains(TITLE), "tracked CID title split inside words:\n{md}");
}

#[test]
fn cid_tracked_title_from_tj_strings_keeps_words_on_the_geometry_path() {
    let md = convert(&cid_tracked_tj_strings(), true);
    assert!(md.contains(TITLE), "tracked CID Tj strings split inside words:\n{md}");
}

#[test]
fn cid_tracked_title_keeps_words_on_the_string_path() {
    let md = convert(&cid_tracked_tj_title(), false);
    assert!(md.contains(TITLE), "tracked CID title split on the string path:\n{md}");
}

/// The same tracking through a one-byte font was already right (one code per
/// byte); it must stay right.
#[test]
fn simple_font_tracked_title_with_tj_kerns_keeps_words() {
    let content = "BT /F2 1 Tf 0.1 Tc -0.1 Tw 10 0 0 10 72 760 Tm \
                   [(Internal Revenue Ser) 37.3 (vice Da) 18.1 (ta Book)] TJ ET\n";
    let md = convert(content, true);
    assert!(md.contains(TITLE), "tracked simple-font title split:\n{md}");
}

/// Real word gaps in tracked CID text still separate: an explicit `TJ` gap of
/// half an em between two tracked words is a space.
#[test]
fn cid_tracked_words_with_a_real_gap_still_split() {
    let content = format!(
        "BT /F1 1 Tf 0.1 Tc 10 0 0 10 72 760 Tm [{} -500 {}] TJ ET\n",
        gid_hex("Data"),
        gid_hex("Book"),
    );
    let md = convert(&content, true);
    assert!(md.contains("Data Book"), "real gap in tracked CID text lost:\n{md}");
}

// --- Word spaces drawn as `Tc` inside two-glyph runs (chart axis labels) ---
//
// The Fed Financial Stability Report draws axis labels `July Oct. Jan. Apr.`
// as two-glyph runs whose `Tc` *is* the word space (`0.705 Tc (yO) Tj`), and
// places every next run with `Td` from the glyph ends, ignoring that run's
// trailing `Tc`. Measured against the tracked advance the gap after `y` never
// showed, so the output read `JulyO ct.J an.A pr.` (pdfium: `JulyOct.Jan.`).

/// Helvetica widths (1/1000 em) of the glyphs the label fixture draws.
fn helvetica_width(c: char) -> f64 {
    match c {
        'J' | 'y' | 'c' => 500.0,
        'u' | 'a' | 'n' => 556.0,
        'l' => 222.0,
        'O' => 778.0,
        't' | '.' => 278.0,
        _ => panic!("fixture glyph without a width: {c:?}"),
    }
}

/// Axis-label runs `(text, Tc in em)` as the producer draws `July Oct. Jan.`:
/// each run is placed with `Td` at the previous run's glyph end plus its
/// interior tracking, never its trailing `Tc`.
const LABEL_RUNS: [(&str, f64); 6] =
    [("Jul", 0.009), ("yO", 0.705), ("ct", 0.034), (".J", 0.669), ("an", 0.008), (".", 0.0)];

fn label_content(runs: &[(&str, f64)]) -> String {
    let mut s = String::from("BT /F2 1 Tf 8 0 0 8 100 136 Tm ");
    for (i, (text, tc)) in runs.iter().enumerate() {
        if i > 0 {
            let (prev, prev_tc) = runs[i - 1];
            let n = prev.chars().count() as f64;
            let w: f64 = prev.chars().map(helvetica_width).sum::<f64>() / 1000.0;
            s += &format!("{:.4} 0 Td ", w + prev_tc * (n - 1.0));
        }
        s += &format!("{tc} Tc ({text}) Tj ");
    }
    s + "ET\n"
}

#[test]
fn tc_word_space_inside_two_glyph_label_runs_splits_the_labels() {
    let md = convert(&label_content(&LABEL_RUNS), true);
    assert!(md.contains("July Oct. Jan."), "label word spaces lost:\n{md}");
}

/// pdfium reference: a word drawn in one `Tj` with uniform wide `Tc` reads as
/// one word (`SPACED`), its tracking is letter spacing, not word spaces.
#[test]
fn uniformly_tracked_word_stays_one_word() {
    let content = "BT /F2 20 Tf 10 Tc 1 0 0 1 72 700 Tm (SPACED) Tj ET\n\
                   BT /F2 12 Tf 1 0 0 1 72 650 Tm (Body text line here.) Tj ET\n";
    let md = convert(content, true);
    assert!(md.contains("SPACED"), "uniformly tracked word split:\n{md}");
}

/// The same tracked word drawn as two-glyph `TJ` fragments (kerned pairs) is
/// still one word: every glyph of the line carries the same wide tracking, so
/// none of its gaps stands out from the line's letter spacing.
#[test]
fn tracked_word_in_two_glyph_fragments_stays_one_word() {
    let content = "BT /F2 20 Tf 10 Tc 1 0 0 1 72 700 Tm [(SP) 20 (AC) 20 (ED)] TJ ET\n";
    let md = convert(content, true);
    assert!(md.contains("SPACED"), "tracked two-glyph fragments split:\n{md}");
}

/// pdfium reference: single letters each placed by `Td` with wide equal gaps
/// (display spacing `S P A C E D`) read as separate letters.
#[test]
fn letters_placed_with_wide_equal_gaps_stay_separate() {
    let widths = [("S", 667.0), ("P", 667.0), ("A", 667.0), ("C", 722.0), ("E", 667.0), ("D", 722.0)];
    let mut content = String::from("BT /F2 20 Tf 1 0 0 1 72 700 Tm ");
    for (ch, w) in widths {
        content += &format!("({ch}) Tj {} 0 Td ", w / 1000.0 * 20.0 + 10.0);
    }
    content += "ET\n";
    let md = convert(&content, true);
    assert!(md.contains("S P A C E D"), "display-spaced letters joined:\n{md}");
}

/// Justified text: wide `Tw` word spaces stay single spaces, words stay whole.
#[test]
fn justified_line_with_wide_word_spacing_keeps_words() {
    let content = "BT /F2 10 Tf 6 Tw 1 0 0 1 72 700 Tm (The service data book) Tj ET\n";
    let md = convert(content, true);
    assert!(md.contains("The service data book"), "justified words damaged:\n{md}");
}

/// Close table columns drawn as separate runs keep their cell gap even when a
/// label on the same line carries a `Tc` word space.
#[test]
fn close_columns_on_a_label_line_do_not_join() {
    let content = format!(
        "{}BT /F2 8 Tf 1 0 0 1 300 136 Tm (12.5) Tj ET\n\
         BT /F2 8 Tf 1 0 0 1 320 136 Tm (13.7) Tj ET\n",
        label_content(&LABEL_RUNS)
    );
    let md = convert(&content, true);
    assert!(md.contains("12.5") && md.contains("13.7"), "close cells joined:\n{md}");
    assert!(!md.contains("12.513.7"), "close cells joined:\n{md}");
}

// --- Letter spacing among untracked runs on the same line stays joined ---
//
// A wide `Tc` is a word space only when the producer's own placement shows it
// (the next run starts at the pair's glyph end, ignoring its trailing `Tc`).
// Real letter spacing is followed at the full tracked advance, so a tracked
// word or number among per-word TeX runs or untracked table cells is one token.

/// A TeX-style body line drawn one word per `TJ` fragment, untracked, on the
/// 700 baseline from x = 300.
const TEX_WORDS: &str = "BT /F2 12 Tf 0 Tc 1 0 0 1 300 700 Tm \
     [(Annual) -333 (report) -333 (of) -333 (the) -333 (federal) -333 (reserve)] TJ ET\n";

#[test]
fn per_glyph_tracked_heading_beside_tex_words_stays_one_word() {
    let content = format!(
        "BT /F2 12 Tf 3 Tc 1 0 0 1 72 700 Tm \
         [(C) -10 (H) -10 (A) -10 (P) -10 (T) -10 (E) -10 (R)] TJ ET\n{TEX_WORDS}"
    );
    let md = convert(&content, true);
    assert!(md.contains("CHAPTER"), "tracked heading split into letters:\n{md}");
}

#[test]
fn pair_run_tracked_heading_beside_tex_words_stays_one_word() {
    let content = format!(
        "BT /F2 12 Tf 3 Tc 1 0 0 1 72 700 Tm (CH) Tj (AP) Tj (TE) Tj (R) Tj ET\n{TEX_WORDS}"
    );
    let md = convert(&content, true);
    assert!(md.contains("CHAPTER"), "tracked pair-run heading split into letters:\n{md}");
}

#[test]
fn inline_letter_spaced_word_in_a_tex_line_stays_one_word() {
    let content = "BT /F2 12 Tf 1 0 0 1 72 700 Tm [(The) -333 (word) -333] TJ \
                   3 Tc [(N) -5 (O) -5 (T) -5 (E)] TJ \
                   0 Tc [-333 (is) -333 (letterspaced) -333 (in) -333 (this) -333 (sentence)] TJ ET\n";
    let md = convert(content, true);
    assert!(md.contains("The word NOTE is"), "inline tracked word split:\n{md}");
}

#[test]
fn two_letter_tracked_token_in_a_tex_line_stays_one_word() {
    let content = "BT /F2 12 Tf 1 0 0 1 72 700 Tm [(The) -333 (state) -333] TJ 3 Tc (NY) Tj \
                   0 Tc [-333 (is) -333 (letterspaced) -333 (in) -333 (this) -333 (sentence)] TJ ET\n";
    let md = convert(content, true);
    assert!(md.contains("The state NY is"), "two-letter tracked token split:\n{md}");
}

#[test]
fn tracked_two_digit_cell_among_untracked_cells_keeps_its_value() {
    let content = "BT /F2 10 Tf 1 0 0 1 72 700 Tm (Total) Tj ET \
                   BT /F2 10 Tf 2 Tc 1 0 0 1 200 700 Tm (12) Tj ET \
                   BT /F2 10 Tf 0 Tc 1 0 0 1 260 700 Tm (345) Tj ET \
                   BT /F2 10 Tf 0 Tc 1 0 0 1 320 700 Tm (678) Tj ET\n";
    let md = convert(content, true);
    assert!(md.contains("12"), "tracked numeric cell lost:\n{md}");
    assert!(!md.contains("1 2"), "tracked numeric cell split into digits:\n{md}");
}
