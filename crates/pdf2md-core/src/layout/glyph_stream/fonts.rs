// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! PDF content-stream glyph extraction, font metric resolution, and 2D span aggregation.

use super::*;

/// Reads a TrueType/OpenType `sfnt` font program and reports whether its real
/// weight is bold, or `None` when the program is missing or not a parseable
/// sfnt (e.g. a bare-CFF `/FontFile3` or a Type1 `/FontFile`).
///
/// The PDF `/StemV` hint is producer-controlled and is routinely wrong: the
/// ZUGFeRD/intarsys stylesheet writes the *same* `/StemV 600` (and `777`) on
/// both its Regular and Bold subsets, so a stem-width threshold alone marks
/// every run bold. The embedded `OS/2`/`head` tables carry the face's actual
/// weight and are authoritative when they are present.
pub(super) fn font_program_is_bold(data: &[u8]) -> Option<bool> {
    // sfnt header: version(4) numTables(2) searchRange(2) entrySelector(2)
    // rangeShift(2), followed by 16-byte table records. Reject anything that
    // is not a plain sfnt (e.g. bare-CFF `/FontFile3`) instead of reading
    // table tags out of unrelated bytes.
    if data.len() < 12 || !matches!(&data[0..4], [0x00, 0x01, 0x00, 0x00] | b"true" | b"OTTO") {
        return None;
    }
    let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;
    let mut dir = 12usize;
    let mut head: Option<(usize, usize)> = None;
    let mut os2: Option<(usize, usize)> = None;
    for _ in 0..num_tables {
        if dir + 16 > data.len() {
            break;
        }
        let tag = &data[dir..dir + 4];
        let offset = u32::from_be_bytes([
            data[dir + 8],
            data[dir + 9],
            data[dir + 10],
            data[dir + 11],
        ]) as usize;
        let length = u32::from_be_bytes([
            data[dir + 12],
            data[dir + 13],
            data[dir + 14],
            data[dir + 15],
        ]) as usize;
        match tag {
            b"OS/2" => os2 = Some((offset, length)),
            b"head" => head = Some((offset, length)),
            _ => {}
        }
        dir += 16;
    }

    // OS/2: usWeightClass (u16 @4) and fsSelection (u16 @62, BOLD bit 0x20).
    // Either a >=600 weight or the BOLD selection bit is definitive; a
    // non-zero weight below 600 is a definitive regular face.
    if let Some((o, len)) = os2 {
        if len >= 6 && o + 6 <= data.len() {
            let weight = u16::from_be_bytes([data[o + 4], data[o + 5]]);
            if weight >= 600 {
                return Some(true);
            }
            if len >= 64 && o + 64 <= data.len() {
                let fs_selection = u16::from_be_bytes([data[o + 62], data[o + 63]]);
                if fs_selection & 0x20 != 0 {
                    return Some(true);
                }
            }
            if weight != 0 {
                return Some(false);
            }
        }
    }

    // head.macStyle (u16 @44), bit 0 = Bold.
    if let Some((o, len)) = head {
        if len >= 46 && o + 46 <= data.len() {
            let mac_style = u16::from_be_bytes([data[o + 44], data[o + 45]]);
            return Some(mac_style & 1 != 0);
        }
    }

    None
}

/// Resolves a FontDescriptor's embedded font program to its real bold flag, if
/// the descriptor carries a parseable TrueType/OpenType program.
pub(super) fn embedded_font_bold(doc: &Document, fd: &Dictionary) -> Option<bool> {
    let data = fd
        .get(b"FontFile2")
        .or_else(|_| fd.get(b"FontFile3"))
        .or_else(|_| fd.get(b"FontFile"))
        .ok()
        .and_then(|o| deref(doc, o))
        .and_then(|o| o.as_stream().ok())
        .and_then(|s| s.get_plain_content_with_limit(32 << 20).ok())?;
    font_program_is_bold(&data)
}

/// Resolves whether a font dictionary represents a bold or italic typeface.
pub(crate) fn resolve_font_style(doc: &Document, font: &Dictionary) -> (bool, bool) {
    let mut is_bold = false;
    let mut is_italic = false;

    // 1. Inspect /BaseFont name
    if let Some(base_font) = font
        .get(b"BaseFont")
        .ok()
        .and_then(|o| deref(doc, o))
        .and_then(|o| o.as_name().ok())
    {
        let name = String::from_utf8_lossy(base_font).to_lowercase();
        // Widen beyond "bold"/"black"/"heavy" to the typeface conventions that
        // identify a bold face but never spell either word: URW suffixes
        // (`-Medi`, `-Bd`), Computer Modern `CMBX*`/`SFBX*` (which is what
        // `\textbf` maps to), and explicit `Semibold`/`Demi` names. Without
        // these, the whole LaTeX/academic document class loses its bold signal
        // and `detect_heading`'s H1/H3 rules never fire.
        if name.contains("bold")
            || name.contains("black")
            || name.contains("heavy")
            || name.contains("-medi")
            || name.contains("-bd")
            || name.contains("semibold")
            || name.contains("demi")
            || name.contains("cmbx")
            || name.contains("sfbx")
        {
            is_bold = true;
        }
        if name.contains("italic") || name.contains("oblique") || name.contains("slanted") {
            is_italic = true;
        }
    }

    // 2. Inspect /FontDescriptor
    let desc = font
        .get(b"FontDescriptor")
        .ok()
        .and_then(|o| deref(doc, o))
        .and_then(|o| o.as_dict().ok())
        .or_else(|| {
            font.get(b"DescendantFonts")
                .ok()
                .and_then(|o| deref(doc, o))
                .and_then(|o| o.as_array().ok())
                .and_then(|a| a.first())
                .and_then(|o| deref(doc, o))
                .and_then(|o| o.as_dict().ok())
                .and_then(|d| d.get(b"FontDescriptor").ok())
                .and_then(|o| deref(doc, o))
                .and_then(|o| o.as_dict().ok())
        });

    let mut embedded_bold: Option<bool> = None;

    if let Some(fd) = desc {
        // The embedded font program is the most reliable weight signal; the
        // `/StemV` fallback below is skipped whenever it gives an answer.
        embedded_bold = embedded_font_bold(doc, fd);
        if let Some(flags) = fd
            .get(b"Flags")
            .ok()
            .and_then(|o| deref(doc, o))
            .and_then(|o| o.as_i64().ok())
        {
            if (flags & (1 << 6)) != 0 {
                is_italic = true;
            }
            if (flags & (1 << 18)) != 0 {
                is_bold = true;
            }
        }
        if let Some(weight) = fd
            .get(b"FontWeight")
            .ok()
            .and_then(|o| deref(doc, o))
            .and_then(num)
        {
            if weight >= 600.0 {
                is_bold = true;
            }
        }
        // `/FontWeight` is rarely present in embedded subsets. `/StemV` (the
        // vertical stem width in 1/1000 em) is a practical bold signal in the
        // wild — roman faces sit near 70–90, bold faces ~120+ — but it is only
        // a fallback: a producer that writes one out-of-range StemV on every
        // subset (intarsys/ZUGFeRD emits 600 and 777 on its Regular face too)
        // would otherwise mark all text bold. When the embedded program gave a
        // definitive weight, that answer wins.
        if embedded_bold.is_none() {
            if let Some(stemv) = fd
                .get(b"StemV")
                .ok()
                .and_then(|o| deref(doc, o))
                .and_then(num)
            {
                if stemv >= 120.0 {
                    is_bold = true;
                }
            }
        }
    }

    if embedded_bold == Some(true) {
        is_bold = true;
    }

    (is_bold, is_italic)
}

/// Fold the Latin presentation-form ligatures (U+FB00–U+FB06) to their letter
/// sequences. A font's `/ToUnicode` map is allowed to return the ligature
/// codepoint itself, so "fi scal" comes out as "ﬁ scal"; the ligature carries
/// no meaning a reader wants and breaks text search, so normalise it on the
/// way out. `advance` is measured from the raw glyph widths and is unaffected.
pub(super) fn fold_ligatures(s: &mut String) {
    if !s.chars().any(|c| ('\u{FB00}'..='\u{FB06}').contains(&c)) {
        return;
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{FB00}' => out.push_str("ff"),
            '\u{FB01}' => out.push_str("fi"),
            '\u{FB02}' => out.push_str("fl"),
            '\u{FB03}' => out.push_str("ffi"),
            '\u{FB04}' => out.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => out.push_str("st"),
            _ => out.push(c),
        }
    }
    *s = out;
}

/// Decode one string operand into a positioned span (or nothing if it decodes
/// to no text). `em_offset` is a preceding TJ-array number in 1/1000 em units.
/// `hz` is the text state's horizontal scaling (`Tz / 100`): it scales every
/// horizontal displacement (glyph width, `Tc`/`Tw`, `TJ` kerns) but not the
/// glyph height, so it must reach the run's right edge as well as the text
/// matrix the shell walker advances.
///
/// Returns the reading direction of a *vertical* span: `Some(1)` when the glyph
/// advance runs upward (bottom-to-top), `Some(-1)` when it runs downward, and
/// `None` for a horizontal span (or empty text). The caller uses this to decide
/// whether a page whose text is dominantly vertical must be rotated upright;
/// the sign is returned rather than stored on `Span` so the ~40 `Span` literals
/// in the tree stay untouched.
pub(crate) fn push_span(
    codec: &Codec,
    width: &Widths,
    bytes: &[u8],
    em_offset: f64,
    tm: &Mtx,
    ctm: &Mtx,
    tfs: f64,
    hz: f64,
    tc: f64,
    tw: f64,
    style: (bool, bool),
    spans: &mut Vec<Span>,
) -> Option<i8> {
    push_tj_span(codec, width, bytes, em_offset, tm, ctm, tfs, hz, tc, tw, style, false, spans)
}

/// [`push_span`] for a string of a `TJ` array; `kerned_back` says the array
/// takes its `Tc` back somewhere ([`takes_tracking_back`]), so a smaller `Tc`
/// already marks a column pitch ([`cell_pitch_codes`]).
pub(super) fn push_tj_span(
    codec: &Codec,
    width: &Widths,
    bytes: &[u8],
    em_offset: f64,
    tm: &Mtx,
    ctm: &Mtx,
    tfs: f64,
    hz: f64,
    tc: f64,
    tw: f64,
    style: (bool, bool),
    kerned_back: bool,
    spans: &mut Vec<Span>,
) -> Option<i8> {
    let hscale = tm.h_scale() * ctm.h_scale();
    let eff_a = ctm.a * tm.a + ctm.c * tm.b;
    let eff_b = ctm.b * tm.a + ctm.d * tm.b;
    let is_vertical = eff_b.abs() > 0.7 * hscale && eff_a.abs() < 0.3 * hscale;
    // A run whose `Tc` is a column pitch: every glyph is its own value. Emit
    // each at its own position, so the cell assignment sees glyphs drawn
    // cells apart in their own cells, and with its ink as its word advance:
    // the pitch after it is the blank between values, not letter spacing.
    if let Some(lens) = cell_pitch_codes(codec, bytes, (tc, hz, tfs * width.em_scale()), kerned_back) {
        let (mut offset, mut rest, mut dir) = (em_offset, bytes, None);
        for len in lens {
            let (code, tail) = rest.split_at(len);
            let before = spans.len();
            let d = push_span(codec, width, code, offset, tm, ctm, tfs, hz, tc, tw, style, spans);
            spans[before..].iter_mut().for_each(|s| s.word_advance = s.advance);
            offset += width.width(code).unwrap_or(NO_METRICS_ADVANCE)
                + spacing_text_units(codec, code, tc, tw) / tfs * 1000.0;
            dir = dir.or(d);
            rest = tail;
        }
        return dir;
    }
    // A run whose `Tw` is column-sized: emit each word at its own position
    // (see `word_spacing`).
    let at = |off: f64| {
        let (ux, uy) = tm.apply(off / 1000.0 * tfs * hz, 0.0);
        ctm.apply(ux, uy)
    };
    let piece_advance = |piece: &[u8]| {
        width.width(piece).unwrap_or(NO_METRICS_ADVANCE) + spacing_text_units(codec, piece, tc, tw) / tfs * 1000.0
    };
    if let Some((pieces, on_ink)) = wide_word_spaced_pieces(codec, bytes, tw, hz, tfs * width.em_scale())
        .filter(|_| !is_vertical)
        .and_then(|p| {
            let on_ink = starts_on_earlier_ink(spans, at(em_offset), at(em_offset + piece_advance(&bytes[..p[0]])).0);
            let (start, end) = (at(0.0), at(1000.0));
            let level = end.0 > start.0 && (end.1 - start.1).abs() <= LEVEL_SLOPE * (end.0 - start.0);
            let em = tfs * width.em_scale();
            let on_ink = on_ink && is_column_spacing(tw, hz, em);
            pieces_to_place(codec, bytes, p, on_ink, level, tw * hz / em).map(|p| (p, on_ink))
        })
    {
        let (mut offset, mut rest, mut dir) = (em_offset, bytes, None);
        for len in pieces {
            let (piece, tail) = rest.split_at(len);
            let push = if on_ink { push_span } else { push_whole_span };
            let d = push(codec, width, piece, offset, tm, ctm, tfs, hz, tc, tw, style, spans);
            offset += piece_advance(piece);
            dir = dir.or(d);
            rest = tail;
        }
        return dir;
    }
    // A two-glyph run whose `Tc` is word-sized: emit each glyph at its own
    // position, so the line pass can tell a word space from letter spacing.
    if let Some(cut) = word_spaced_pair_split(codec, bytes, tc, hz, tfs * width.em_scale())
        .filter(|_| !is_vertical)
    {
        let (first, second) = bytes.split_at(cut);
        let first_adv = width.width(first).unwrap_or(NO_METRICS_ADVANCE)
            + spacing_text_units(codec, first, tc, tw) / tfs * 1000.0;
        let a = push_span(codec, width, first, em_offset, tm, ctm, tfs, hz, tc, tw, style, spans);
        let b = push_span(
            codec, width, second, em_offset + first_adv, tm, ctm, tfs, hz, tc, tw, style, spans,
        );
        return a.or(b);
    }
    push_whole_span(codec, width, bytes, em_offset, tm, ctm, tfs, hz, tc, tw, style, spans)
}

/// The run as one span at its place, whatever its spacing.
fn push_whole_span(
    codec: &Codec,
    width: &Widths,
    bytes: &[u8],
    em_offset: f64,
    tm: &Mtx,
    ctm: &Mtx,
    tfs: f64,
    hz: f64,
    tc: f64,
    tw: f64,
    style: (bool, bool),
    spans: &mut Vec<Span>,
) -> Option<i8> {
    let hscale = tm.h_scale() * ctm.h_scale();
    let eff_a = ctm.a * tm.a + ctm.c * tm.b;
    let eff_b = ctm.b * tm.a + ctm.d * tm.b;
    let is_vertical = eff_b.abs() > 0.7 * hscale && eff_a.abs() < 0.3 * hscale;
    let mut text = String::new();
    // Raw decode: keep private-use code points so the span geometry and table
    // detection below see exactly the pre-mapping bytes. `normalize_decoded_text`
    // maps them afterwards through the font-unknown union.
    codec.decode_raw(bytes, &mut text);
    fold_ligatures(&mut text);
    if text.is_empty() {
        return None;
    }
    // `Tz` scales the horizontal glyph displacement (PDF 32000-1 §9.3.3); the
    // shell walker already folds it into the text matrix it advances, so without
    // it here `span.advance` overshoots the run's rendered right edge by
    // `1 / hz`. On the Courier/Franklin forms that set `Tz` ~50 these runs then
    // swallowed the following word space and the column gutter whole.
    let hx = hscale * hz;
    // A Type3 font's `Tf` operand is a size in the font's own glyph space, not
    // an em: the font's `/FontMatrix` and `/FontBBox` give the real one, which
    // travels on the width table. Every other font leaves this 1.0.
    let size = tfs * hscale * width.em_scale();
    let (ux, uy) = tm.apply(em_offset / 1000.0 * tfs * hz, 0.0);
    let (x, y) = ctm.apply(ux, uy);
    let advance = width
        .width(bytes)
        .map(|w| w / 1000.0 * tfs * hx)
        .unwrap_or_else(|| {
            // No metrics: assume a typical letter advance (~0.5 em) so the
            // gap detector still separates words reasonably.
            NO_METRICS_ADVANCE / 1000.0 * size * hz
        });
    // Text-matrix advance of this run including `Tc`/`Tw`, in the same device
    // units as `span.x`. `Tc`/`Tw` are added after every code and are *not*
    // part of the glyph outline width, so a TJ run split mid-word would look
    // like it stops short of the next fragment and get a spurious space. The
    // walker advances its text matrix by the same [`spacing_text_units`] term, so
    // the two agree on where the next run starts.
    let word_advance = advance + spacing_text_units(codec, bytes, tc, tw) * hx;
    spans.push(Span {
        text,
        x,
        y,
        size,
        advance,
        word_advance,
        is_bold: style.0,
        is_italic: style.1,
        is_underline: false,
        is_vertical,
    });
    if is_vertical {
        Some(if eff_b >= 0.0 { 1 } else { -1 })
    } else {
        None
    }
}

/// The `Tc`/`Tw` part of a show-string's horizontal advance, in unscaled text
/// space units (before `Tz` and the text matrix): `Tc` once per character
/// *code* and `Tw` once per space code (PDF 32000-1 §9.3.2-§9.3.3).
///
/// Codes, not bytes: a two-byte CID / Identity-H font has `bytes.len() == 2 *
/// codes`, so a byte count doubled `Tc`. In the glyph walker that pushed every
/// run after a `TJ` kern one `Tc` per glyph too far right, and a tracked CID
/// running title read `Ser vice Da ta` (IRS Data Book). [`push_span`] and the
/// walker's text-matrix advance both use this one count, so the gap between
/// two runs of one word is the producer's kern alone.
pub(crate) fn spacing_text_units(codec: &Codec, bytes: &[u8], tc: f64, tw: f64) -> f64 {
    if tc == 0.0 && tw == 0.0 {
        return 0.0;
    }
    let (codes, spaces) = codec.code_metrics(bytes);
    tc * codes as f64 + tw * spaces as f64
}
