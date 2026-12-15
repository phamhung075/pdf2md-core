// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! PDF content-stream glyph extraction, font metric resolution, and 2D span aggregation.

use super::*;

/// Raw glyph-extraction result shared by [`extract_page_glyphs`] and
/// [`page_glyph_spans`], produced by exactly the same prefix so both entry
/// points observe byte-identical spans.
struct GlyphPrefix {
    spans: Vec<Span>,
    underline_segs: Vec<(f64, f64, f64)>,
    vertical_segs: Vec<(f64, f64, f64)>,
    /// Drawn axis-aligned cell rectangles (see [`GlyphWalk`]).
    cell_rects: Vec<(f64, f64, f64, f64)>,
    /// Every painted subpath's bounding box (chart plot recognition).
    ink: Vec<InkBox>,
    /// Boxes drawn as a frame with `re` (cells of a closed grid).
    framed: Vec<(f64, f64, f64, f64)>,
    /// Filled rectangles with their colours (labelled bar charts).
    fills: Vec<FillRect>,
    /// Spans a later opaque cover hides, removed from `spans`.
    occluded: Vec<Span>,
    vertical_up_chars: usize,
    vertical_down_chars: usize,
    page_height: f64,
    page_width: f64,
    has_fonts: bool,
    text_ops_seen: bool,
    /// True when the walk hit a work bound or the content stream was truncated.
    budget_exhausted: bool,
}

/// One page's glyph walk clipped to its visible box (see [`page_box`]),
/// with the page facts the prefix reports alongside it.
struct PageWalk {
    walk: GlyphWalk,
    page_height: f64,
    page_width: f64,
    has_fonts: bool,
    text_ops_seen: bool,
    budget_exhausted: bool,
    /// Text runs drawn outside the visible box and dropped.
    off_page_runs: usize,
}

/// Resource chain, font table, bounded content decode, page display size and
/// the glyph walk, clipped to the page's visible box.
fn walk_page(doc: &Document, page_id: ObjectId) -> Result<PageWalk, String> {
    let chain = crate::text_extract::resource_dicts(doc, page_id);
    let mut raw_fonts: std::collections::BTreeMap<Vec<u8>, &Dictionary> =
        std::collections::BTreeMap::new();
    crate::text_extract::collect_fonts(doc, &chain, &mut raw_fonts);
    let has_fonts = !raw_fonts.is_empty();

    let (content, content_truncated) =
        crate::text_extract::decode_page_content_bounded(doc, page_id).map_err(|e| e.to_string())?;

    let (init_ctm, page_height, page_width) = page_display_size(doc, page_id);

    let font_key = chain
        .first()
        .map(|d| *d as *const Dictionary as usize)
        .unwrap_or(0);
    let mut font_cache: HashMap<usize, Vec<GlyphFontInfo>> = HashMap::new();
    font_cache.insert(font_key, build_glyph_font_table(doc, &raw_fonts));
    let mut text_ops_seen = false;
    let mut budget = GlyphBudget::new();
    let mut walk = walk_glyphs(
        doc,
        &chain,
        &content.operations,
        init_ctm,
        &mut Vec::new(),
        0,
        &mut text_ops_seen,
        &mut budget,
        &mut font_cache,
        PaintState::page(),
    );
    // What the content stream draws outside the visible box is not on the page.
    let off_page_runs = visible_box(doc, page_id, &init_ctm).map_or(0, |b| clip_walk_to_box(&mut walk, b));
    Ok(PageWalk {
        walk,
        page_height,
        page_width,
        has_fonts,
        text_ops_seen,
        budget_exhausted: budget.exhausted || content_truncated,
        off_page_runs,
    })
}

/// Number of text runs the page's content stream draws outside its visible
/// box (0 when the page cannot be walked). The string walker cannot tell where
/// a run lands, so a page with any such run is read by the geometry engine.
pub(crate) fn page_off_page_runs(doc: &Document, page_id: ObjectId) -> usize {
    walk_page(doc, page_id).map_or(0, |p| p.off_page_runs)
}

/// Runs the shared glyph prefix: [`walk_page`], then the span clean-ups —
/// stopping before any vertical rotation, partitioning, table or layout work.
fn extract_glyph_prefix(doc: &Document, page_id: ObjectId) -> Result<GlyphPrefix, String> {
    let PageWalk { walk, page_height, page_width, has_fonts, text_ops_seen, budget_exhausted, .. } =
        walk_page(doc, page_id)?;
    let GlyphWalk {
        mut spans,
        occluders,
        underline_segs,
        vertical_segs,
        cell_rects,
        ink,
        framed,
        fills,
        vertical_up_chars,
        vertical_down_chars,
    } = walk;
    // Text a later opaque white-out paints over is invisible: drop it before
    // any line building (a chart exported twice, first copy whited out).
    let occluded = drop_occluded(&mut spans, &occluders);
    // The same text drawn twice at an offset on one baseline reads once.
    drop_offset_overprints(&mut spans);
    // A `Tc` gap that is a word space on its line becomes visible whitespace.
    resolve_word_spaced_tracking(&mut spans);
    Ok(GlyphPrefix {
        spans,
        underline_segs,
        vertical_segs,
        cell_rects,
        ink,
        framed,
        fills,
        occluded,
        vertical_up_chars,
        vertical_down_chars,
        page_height,
        page_width,
        has_fonts,
        text_ops_seen,
        budget_exhausted,
    })
}

/// Positioned glyph runs for one page, exactly as the engine's glyph walker
/// produced them, before any layout reconstruction.
///
/// `Span.x` / `Span.y` are the run's device-space origin in PDF points with a
/// **bottom-left origin (PDF user space, y grows upward)**, already transformed
/// by the page's initial CTM (so `/Rotate` and the media/crop box are applied).
/// `width` / `height` are the page's display size in points under that
/// transform.
#[derive(Debug, Clone)]
pub struct PageSpans {
    /// Positioned text runs in PDF user space (bottom-left origin, y upward).
    pub spans: Vec<Span>,
    /// Page display width in points.
    pub width: f64,
    /// Page display height in points.
    pub height: f64,
    /// True when the page's content stream issued a text-show operator.
    pub text_ops_seen: bool,
}

/// Returns the raw positioned spans of one page, before any vertical rotation,
/// partitioning, table or layout work — i.e. exactly what the engine's glyph
/// walker saw. Callers that need the reconstructed text should use
/// [`extract_page_glyphs`].
pub fn page_glyph_spans(doc: &Document, page_id: ObjectId) -> Result<PageSpans, String> {
    let prefix = extract_glyph_prefix(doc, page_id)?;
    Ok(PageSpans {
        spans: prefix.spans,
        width: prefix.page_width,
        height: prefix.page_height,
        text_ops_seen: prefix.text_ops_seen,
    })
}

/// Text of the runs a later opaque fill hides on this page (one run per line),
/// which the geometry engine drops before any layout work. Empty when the
/// page cannot be walked.
pub(crate) fn page_occluded_text(doc: &Document, page_id: ObjectId) -> String {
    extract_glyph_prefix(doc, page_id)
        .map(|p| p.occluded.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

/// Extract text for a glyph-positioned page using geometry reconstruction.
/// When `detect_tables` is false, returns the plain reading-order text with
/// no table recovery (byte-identical to the table-less renderer).
pub fn extract_page_glyphs(
    doc: &Document,
    page_id: ObjectId,
    detect_tables: bool,
    detect_layout: bool,
    detect_math: bool,
) -> Result<PageText, String> {
    let prefix = extract_glyph_prefix(doc, page_id)?;
    let GlyphPrefix {
        mut spans,
        mut underline_segs,
        mut vertical_segs,
        mut cell_rects,
        mut ink,
        mut framed,
        fills,
        occluded: _,
        vertical_up_chars,
        vertical_down_chars,
        mut page_height,
        mut page_width,
        has_fonts,
        text_ops_seen,
        budget_exhausted,
    } = prefix;

    // A page whose text is dominantly vertical (a sideways OCR layer, or a
    // producer that draws the whole page rotated 90° with a text matrix instead
    // of `/Rotate`) is otherwise emptied: every run is classified vertical and
    // dropped as margin furniture by `append_vertical_text`. Rotate such a page
    // upright and run the normal horizontal pipeline. A horizontal-majority
    // page keeps the existing margin behaviour for its minority vertical runs
    // (side stamps, letterheads).
    // The page's rules turn with its text; text set across it (a running
    // footer along the sheet's edge) is read in its own frame after the body.
    let total_chars: usize = spans.iter().map(|s| s.text.chars().count()).sum();
    let vertical_chars = vertical_up_chars + vertical_down_chars;
    let mut cross = CrossText::default();
    if total_chars > 0 && vertical_chars * 5 >= total_chars * 3 {
        let (old_height, old_width) = (page_height, page_width);
        let rules = PageRules {
            underline_segs: &mut underline_segs,
            vertical_segs: &mut vertical_segs,
            cell_rects: &mut cell_rects,
            framed: &mut framed,
            ink: &mut ink,
        };
        let upright = turn_page_upright(&mut spans, vertical_up_chars >= vertical_down_chars, rules);
        page_height = upright.page_height;
        // Rotating a dominantly-vertical page upright swaps its display box.
        page_width = old_height;
        cross = read_cross_text(&upright.cross_spans, old_height, old_width, detect_layout);
    }

    let (horizontal_spans, vertical_spans): (Vec<Span>, Vec<Span>) =
        spans.into_iter().partition(|s| !s.is_vertical);


    let mut vertical_blocks: Vec<crate::layout::reading_order::DocBlock> = Vec::new();
    let mut vertical_text = String::new();
    if !vertical_spans.is_empty() {
        let mut runs: Vec<Vec<Span>> = Vec::new();
        for s in vertical_spans {
            match runs.last_mut() {
                Some(last) => {
                    let last_sp = last.last().unwrap();
                    let dist = ((s.x - last_sp.x).powi(2) + (s.y - last_sp.y).powi(2)).sqrt();
                    if dist <= 3.5 * s.size.max(last_sp.size) {
                        last.push(s);
                    } else {
                        runs.push(vec![s]);
                    }
                }
                None => runs.push(vec![s]),
            }
        }
        for run in runs {
            let mut run_text = String::new();
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for sp in &run {
                min_x = min_x.min(sp.x);
                min_y = min_y.min(sp.y);
                max_x = max_x.max(sp.x + sp.advance);
                max_y = max_y.max(sp.y + sp.size);
                if sp.text == " " {
                    if !run_text.is_empty() && !run_text.ends_with(' ') {
                        run_text.push(' ');
                    }
                } else {
                    run_text.push_str(&sp.text);
                }
            }
            let trimmed = run_text.trim();
            if !trimmed.is_empty() {
                if !vertical_text.is_empty() {
                    vertical_text.push('\n');
                }
                vertical_text.push_str(trimmed);
                vertical_blocks.push(crate::layout::reading_order::DocBlock {
                    page: 0,
                    kind: "margin".to_string(),
                    x0: min_x,
                    y0: min_y,
                    x1: max_x,
                    y1: max_y,
                    text: trimmed.to_string(),
                    is_bold: false,
                    is_italic: false,
                    is_underline: false,
                });
            }
        }
    }

    // Lightweight Hough/Radon skew correction, applied BEFORE line clustering.
    // `build_lines` groups spans by their baseline `y`, so a page tilted by
    // even a couple of degrees fragments rows (spans on one visual line no
    // longer share a `y`) and smears column gutters. Estimate the tilt from the
    // raw span cloud — no line grouping required — and rotate the spans back
    // onto the page axes, so clustering, two-column detection and grid
    // recovery all see axis-aligned rows. On an axis-aligned page the estimator
    // returns a sub-threshold angle and the spans pass through untouched.
    // A page that draws an axis-aligned ruled grid states its own axes: its
    // text is not tilted against them, whatever pattern its baselines form
    // (two side-by-side tables whose rows are offset read as a slope).
    let skew_deg = if crate::layout::skew::rules_pin_page_axes(&vertical_segs, &underline_segs) {
        0.0
    } else {
        crate::layout::skew::estimate_skew_angle_deg_from_spans(
            &horizontal_spans,
            crate::layout::skew::DEFAULT_MAX_SKEW_DEG,
            crate::layout::skew::COARSE_STEP_DEG,
        )
    };
    let lines = if skew_deg.abs() >= crate::layout::skew::MIN_SKEW_TO_CORRECT_DEG {
        build_lines(&crate::layout::skew::deskew_spans(&horizontal_spans, skew_deg))
    } else {
        build_lines(&horizontal_spans)
    };
    // A closed grid is a table: its rules are no plot ink beside its row
    // numbers, and its columns are no reading columns.
    let tables = if detect_tables {
        framed.extend(&cell_rects);
        crate::layout::tables::ruled_frame::closed_table_areas(&lines, &vertical_segs, &underline_segs, &framed)
    } else {
        Vec::new()
    };
    ink.retain(|b| !tables.iter().any(|t| t.draws(b)));
    // Vector charts: their tick, data and legend labels leave the page's lines
    // before table, heading and reading-order analysis (one placeholder line
    // keeps each chart's place) and come back as one block after rendering.
    let (mut lines, charts) = if detect_layout {
        crate::layout::charts::split_charts(lines, &ink, &fills)
    } else {
        (lines, Vec::new())
    };
    if std::env::var("PDF2MD_DEBUG").is_ok() {
        for (i, l) in lines.iter().enumerate() {
            let txt: String = l.iter().map(|s| format!("({},{}) '{}'", s.x.round(), s.y.round(), s.text)).collect::<Vec<_>>().join(" | ");
            eprintln!("Line {}: {}", i, txt);
        }
    }
    let ctx = RegionCtx {
        detect_tables,
        detect_layout,
        detect_math,
        vertical_segs: &vertical_segs,
        underline_segs: &underline_segs,
        cell_rects: &cell_rects,
        page_height,
        page_width,
        charts: &charts,
        tables: &tables,
    };
    let (mut text, hits) = render_page_regions(&ctx, &mut lines);
    let table_rendered = !hits.is_empty();

    let mut blocks = if detect_layout {
        build_doc_blocks(&lines, page_height, Some(page_width))
    } else {
        Vec::new()
    };
    if !charts.is_empty() {
        text = crate::layout::charts::splice_text(&text, &charts);
        crate::layout::charts::splice_blocks(&mut blocks, &charts);
    }

    // Emit one "table" zone per recovered canvas grid so callers can visualise
    // the detected layer. Reading-order fragments (body/list text) that fall
    // entirely inside a recovered table bbox are suppressed so the zone view
    // shows the table as a single region rather than scattered cells.
    if detect_tables && !hits.is_empty() {
        append_table_zones(&mut blocks, &hits);
    }

    append_cross_text(&mut text, &cross.text);
    append_cross_blocks(&mut blocks, cross.blocks);

    if !vertical_text.is_empty() {
        // Side furniture/margin stamps stay out of the reading-order body text
        // when layout analysis is on (their blocks are still emitted below for
        // zone inspectors). Without layout analysis, preserve legacy behavior.
        append_vertical_text(&mut text, &vertical_text, detect_layout);
        blocks.extend(vertical_blocks);
    }

    Ok(PageText {
        text,
        text_ops_seen,
        has_fonts,
        tables: if table_rendered { hits.len() } else { 0 },
        blocks,
        budget_exhausted,
    })
}
