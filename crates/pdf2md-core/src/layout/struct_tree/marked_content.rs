// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Tagged-PDF structure-tree reader (ISO 32000 §14.7).
//!
//! When a PDF carries a `/StructTreeRoot` (tagged / PDF/UA documents, plus many
//! Word/LibreOffice/Acrobat exports), the document already encodes the reading
//! order and the semantic role of every element (`H1..H6`, `P`, `Table`, `TR`,
//! `TD`, `Figure`, `Header`, `Footer`, `L`, …) together with `/ActualText`
//! overrides. Re-deriving those from glyph geometry (XY-cut + font-size
//! heuristics) is a guess; the structure tree is ground truth.
//!
//! This reader therefore recovers the block list *and* the markdown for a page
//! directly from the structure tree, using the text layer only to fill in what
//! each marked-content item actually says. It is deliberately conservative: a
//! page only takes this path when the tagged structure resolves to real,
//! non-empty marked-content text, and the caller validates coverage against the
//! geometry fast-path so the (already-tuned) geometric engine is never regressed
//! by a broken/decorative structure tree.
//!
//! Role handling follows the standard PDF role set after expanding the
//! `/RoleMap` (which maps producer-specific role names — e.g. EDF's
//! `SIMM_Lieu_Conso_7.2` — to `TD`/`Text`/…).

use super::*;

// One source of truth for reading a `/Name` entry (shared with `text_extract`).
pub(super) use crate::text_extract::get_name;

// NB: deliberately *not* shared with `text_extract::deref` — this reader uses a
// 20-hop reference limit where the text extractor uses 16, so the two are kept
// separate rather than silently changing structure-tree resolution depth.
pub(super) fn deref<'d>(doc: &'d Document, obj: &'d Object) -> Option<&'d Object> {
    let mut cur = obj;
    for _ in 0..20 {
        match cur {
            Object::Reference(id) => match doc.get_object(*id) {
                Ok(next) => cur = next,
                Err(_) => return None,
            },
            _ => return Some(cur),
        }
    }
    None
}

pub(super) fn as_dict<'d>(doc: &'d Document, obj: &'d Object) -> Option<&'d Dictionary> {
    deref(doc, obj).and_then(|o| o.as_dict().ok())
}

pub(super) fn mtx_from_op(op: &lopdf::content::Operation) -> Option<Mtx> {
    Some(Mtx::from_parts(
        num(op.operands.get(0)?)?,
        num(op.operands.get(1)?)?,
        num(op.operands.get(2)?)?,
        num(op.operands.get(3)?)?,
        num(op.operands.get(4)?)?,
        num(op.operands.get(5)?)?,
    ))
}

/// Find a `/MCID` in an operand list (the marked-content property dict, which a
/// generator may attach to the `BDC` or leak onto the following text-show op).
pub(super) fn mcid_in_operands(doc: &Document, operands: &[Object]) -> Option<i64> {
    operands.iter().find_map(|x| match deref(doc, x) {
        Some(Object::Dictionary(d)) => d.get(b"MCID").ok().and_then(|v| v.as_i64().ok()),
        _ => None,
    })
}

/// Advance, in 1/1000 em, of a string whose font has no width for it (the
/// glyph engine's fallback).
const NO_METRICS_ADVANCE: f64 = 500.0;

/// Horizontal displacement of one shown string in 1/1000 em before `Tz`: its
/// glyph widths plus `Tc` per character code and `Tw` per space code (PDF
/// 32000-1 §9.4.4), the same terms the glyph engine's walker advances by.
fn string_advance(codec: &Codec, width: &Widths, bytes: &[u8], no_metrics: f64, tfs: f64, tc: f64, tw: f64) -> f64 {
    let w = width.width(bytes).unwrap_or(no_metrics);
    if (tc != 0.0 || tw != 0.0) && tfs > 0.0 {
        w + spacing_text_units(codec, bytes, tc, tw) / tfs * 1000.0
    } else {
        w
    }
}

/// Decode every string/array operand of a text-show op into spans. Scanning the
/// whole operand list (rather than a fixed index) tolerates the marked-content
/// property dict that lopdf leaks onto the show operator.
///
/// Returns the show's horizontal displacement in text space, by which the
/// caller advances the text matrix: the next show without a `Td`/`Tm` between
/// starts where this one ended, not at the line origin (Word draws a line as
/// many shows; restarting each at the origin overlapped them).
pub(super) fn emit_show(
    fonts_info: &[(Vec<u8>, Codec, Widths, (bool, bool))],
    cur_font: Option<usize>,
    operands: &[Object],
    tm: &Mtx,
    ctm: &Mtx,
    tfs: f64,
    hz: f64,
    tc: f64,
    tw: f64,
    emit: &mut dyn FnMut(&Span),
) -> f64 {
    let Some(ci) = cur_font else { return 0.0 };
    let (_, codec, width, style) = &fonts_info[ci];
    // Running displacement from the show's start, in 1/1000 em. A `TJ` number
    // N moves the position left by N.
    let mut offset = 0.0f64;
    for operand in operands {
        match operand {
            Object::String(bytes, _) => {
                let mut spans = Vec::new();
                push_span(codec, width, bytes, offset, tm, ctm, tfs, hz, tc, tw, *style, &mut spans);
                for s in spans {
                    emit(&s);
                }
                let no_metrics = NO_METRICS_ADVANCE * bytes.len() as f64;
                offset += string_advance(codec, width, bytes, no_metrics, tfs, tc, tw);
            }
            Object::Array(items) => {
                for item in items {
                    match item {
                        Object::String(bytes, _) => {
                            let mut spans = Vec::new();
                            push_span(codec, width, bytes, offset, tm, ctm, tfs, hz, tc, tw, *style, &mut spans);
                            for s in spans {
                                emit(&s);
                            }
                            offset += string_advance(codec, width, bytes, NO_METRICS_ADVANCE, tfs, tc, tw);
                        }
                        Object::Integer(v) => offset -= *v as f64,
                        Object::Real(v) => offset -= *v as f64,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    offset / 1000.0 * tfs * hz
}

/// Marked-content tag of artifacts (pagination furniture, PDF 32000-1
/// §14.8.2.2): never part of the enclosing structure element's content.
const ARTIFACT_TAG: &[u8] = b"Artifact";

/// The MCID a newly opened marked-content sequence collects into: its own
/// `/MCID`, otherwise the enclosing sequence's (a nested `/Span` carrying only
/// `/ActualText` still belongs to the paragraph around it), and none for an
/// artifact. `-1` marks "no MCID".
fn nested_mcid(doc: &Document, op: &lopdf::content::Operation, stack: &[i64]) -> i64 {
    if let Some(m) = mcid_in_operands(doc, &op.operands) {
        return m;
    }
    if op.operands.first().and_then(|o| o.as_name().ok()) == Some(ARTIFACT_TAG) {
        return -1;
    }
    stack.last().copied().unwrap_or(-1)
}

/// Walk the page content stream, tracking the `/MCID` marked-content stack, and
/// return the decoded text + bbox accumulating under each MCID.
pub(super) fn extract_marked_content(doc: &Document, page_id: ObjectId) -> HashMap<usize, McidText> {
    let mut map: HashMap<usize, McidText> = HashMap::new();

    let fonts = match doc.get_page_fonts(page_id) {
        Ok(f) => f,
        Err(e) => {
            if std::env::var("PDF2MD_STRUCT_DEBUG").is_ok() {
                eprintln!("[struct] get_page_fonts error: {:?}", e);
            }
            return map;
        }
    };
    let mut fonts_info: Vec<(Vec<u8>, Codec, Widths, (bool, bool))> = Vec::new();
    for (name, fd) in &fonts {
        if let Some(c) = resolve_codec(doc, fd) {
            fonts_info.push((name.clone(), c, resolve_widths(doc, fd), resolve_font_style(doc, fd)));
        }
    }
    if fonts_info.is_empty() {
        return map;
    }
    let content = match crate::text_extract::decode_page_content(doc, page_id) {
        Ok(c) => c,
        Err(e) => {
            if std::env::var("PDF2MD_STRUCT_DEBUG").is_ok() {
                eprintln!("[struct] decode_page_content error: {:?}", e);
            }
            return map;
        }
    };

    let mut mcid_stack: Vec<i64> = Vec::new();
    let mut ctm = Mtx::ID;
    // `q` saves the CTM and the text state together; `Q` restores both.
    let mut ctm_stack: Vec<(Mtx, TextGState)> = Vec::new();
    let mut tlm = Mtx::ID;
    let mut tm = Mtx::ID;
    let mut tfs = 0.0f64;
    let mut leading = 0.0f64;
    let mut tc = 0.0f64;
    let mut tw = 0.0f64;
    let mut hz = 1.0f64;
    let mut cur_font: Option<usize> = None;

    let target = |stack: &[i64]| -> Option<usize> {
        stack.last().and_then(|&m| if m >= 0 { Some(m as usize) } else { None })
    };

    // `/ActualText` marked content replaces the text of the glyphs it wraps.
    let chain = crate::text_extract::resource_dicts(doc, page_id);
    // The walk stays in user space (identity CTM); what it draws outside the
    // page's visible box is not on the page.
    let visible = visible_box(doc, page_id, &Mtx::ID);
    let mut actual_text = ActualTextTracker::default();

    for op in &content.operations {
        actual_text.observe(doc, &chain, op);
        match op.operator.as_str() {
            "q" => ctm_stack.push((
                ctm,
                TextGState { font: cur_font, size: tfs, char_spacing: tc, word_spacing: tw, horiz_scale: hz, leading },
            )),
            "Q" => {
                if let Some((m, ts)) = ctm_stack.pop() {
                    ctm = m;
                    (cur_font, tfs, tc, tw, hz, leading) =
                        (ts.font, ts.size, ts.char_spacing, ts.word_spacing, ts.horiz_scale, ts.leading);
                }
            }
            "cm" => {
                if let Some(m) = mtx_from_op(op) {
                    ctm.pre_mul(&m);
                }
            }
            "BT" => {
                tlm = Mtx::ID;
                tm = Mtx::ID;
            }
            "Tm" => {
                if let Some(m) = mtx_from_op(op) {
                    tlm = m;
                    tm = m;
                }
            }
            "Td" | "TD" => {
                if let (Some(tx), Some(ty)) = (op.operands.first().and_then(num), op.operands.get(1).and_then(num)) {
                    tlm.pre_mul(&Mtx::translate(tx, ty));
                    tm = tlm;
                    if op.operator == "TD" {
                        leading = -ty;
                    }
                }
            }
            "T*" => {
                tlm.pre_mul(&Mtx::translate(0.0, -leading));
                tm = tlm;
            }
            "TL" => {
                if let Some(v) = op.operands.first().and_then(num) {
                    leading = v;
                }
            }
            "Tc" => {
                if let Some(v) = op.operands.first().and_then(num) {
                    tc = v;
                }
            }
            "Tw" => {
                if let Some(v) = op.operands.first().and_then(num) {
                    tw = v;
                }
            }
            "Tz" => {
                if let Some(v) = op.operands.first().and_then(num) {
                    hz = v / 100.0;
                }
            }
            "Tf" => {
                let name = op.operands.first().and_then(|o| o.as_name().ok());
                cur_font = name.and_then(|nm| fonts_info.iter().position(|f| f.0.as_slice() == nm));
                if let Some(sz) = op.operands.get(1).and_then(num) {
                    tfs = sz;
                }
            }
            "BMC" | "BDC" => {
                let m = nested_mcid(doc, op, &mcid_stack);
                mcid_stack.push(m);
            }
            "EMC" => {
                mcid_stack.pop();
            }
            "Tj" | "'" | "\"" => {
                if op.operator == "'" {
                    tlm.pre_mul(&Mtx::translate(0.0, -leading));
                    tm = tlm;
                }
                // Dual MCID resolution. A generator may attach the property dict
                // to the `BDC` (EDF: operands *before* the operator) or leak it
                // onto this text-show itself (standard `BDC /Tag << /MCID n >>`).
                let own_mcid = mcid_in_operands(doc, &op.operands);
                if let Some(m) = own_mcid {
                    if let Some(top) = mcid_stack.last_mut() {
                        *top = m;
                    }
                }
                let eff = own_mcid.map(|m| m as usize).or_else(|| target(&mcid_stack));
                let adv = emit_show(&fonts_info, cur_font, &op.operands, &tm, &ctm, tfs, hz, tc, tw, &mut |s: &Span| {
                    if let Some(m) = eff {
                        add_rewritten_span(&mut map, m, s, &mut actual_text, visible);
                    }
                });
                tm.pre_mul(&Mtx::translate(adv, 0.0));
            }
            "TJ" => {
                let own_mcid = mcid_in_operands(doc, &op.operands);
                if let Some(m) = own_mcid {
                    if let Some(top) = mcid_stack.last_mut() {
                        *top = m;
                    }
                }
                let eff = own_mcid.map(|m| m as usize).or_else(|| target(&mcid_stack));
                let adv = emit_show(&fonts_info, cur_font, &op.operands, &tm, &ctm, tfs, hz, tc, tw, &mut |s: &Span| {
                    if let Some(m) = eff {
                        add_rewritten_span(&mut map, m, s, &mut actual_text, visible);
                    }
                });
                tm.pre_mul(&Mtx::translate(adv, 0.0));
            }
            _ => {}
        }
    }

    map
}

/// Add one decoded run to its MCID after `/ActualText` substitution: the open
/// span's replacement for its first run, nothing for the runs after it.
/// A run off the page's visible box still consumes its replacement, but adds nothing.
fn add_rewritten_span(
    map: &mut HashMap<usize, McidText>,
    mcid: usize,
    s: &Span,
    tracker: &mut ActualTextTracker,
    visible: Option<BoxRect>,
) {
    let mut run = s.clone();
    if tracker.rewrite(&mut run.text) && run.text.is_empty() {
        return;
    }
    if visible.is_some_and(|b| !span_on_page(s, b)) {
        return;
    }
    map.entry(mcid).or_default().add_span(&run);
}

// ---------------------------------------------------------------------------
// Block building + markdown rendering
// ---------------------------------------------------------------------------
