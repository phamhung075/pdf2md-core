// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Table recovery and text rendering of one reading region of a page (the
//! whole page, or one side of a side-by-side band).

use super::*;
use crate::layout::reading_order::{
    body_size_for, is_prose, is_value_token, scope_page_body_size, split_side_by_side_around, PageRegion,
};
use crate::layout::tables::TableHit;

/// Page-wide inputs of the region pipeline.
pub(super) struct RegionCtx<'a> {
    pub detect_tables: bool,
    pub detect_layout: bool,
    pub detect_math: bool,
    pub vertical_segs: &'a [(f64, f64, f64)],
    pub underline_segs: &'a [(f64, f64, f64)],
    pub cell_rects: &'a [(f64, f64, f64, f64)],
    pub page_height: f64,
    pub page_width: f64,
    /// The page's charts (their text left the lines for placeholders).
    pub charts: &'a [crate::layout::charts::ChartBlock],
    /// The page's closed grids: no region boundary runs through them.
    pub tables: &'a [crate::layout::tables::ruled_frame::TableArea],
}

/// Nesting limit of the side-by-side split: a half can itself hold two
/// regions side by side (a three-column directory page is split twice).
const MAX_REGION_DEPTH: usize = 3;
/// A table hit inside running prose holds brief cells: at most this many
/// words in any cell.
const MAX_PROSE_TABLE_CELL_WORDS: usize = 5;
/// A table hit inside a prose column with at least this share of rows holding
/// figures is a table of figures, however long its labels.
const PROSE_TABLE_VALUE_ROW_SHARE: f64 = 0.5;
/// A cell ending in at least this many numbers holds a row's figures (its
/// value columns fused into the label cell): running text quotes one figure
/// at a time, with its unit.
const ROW_TRAILING_FIGURES: usize = 2;

/// Whether a table hit has a consistent column count (at least two) and brief
/// cells: a real table inside running prose, not a paragraph whose justified
/// word gaps line up.
fn brief_grid(h: &TableHit) -> bool {
    let cols = h.rows.first().map(|r| r.len()).unwrap_or(0);
    let rectangular = cols >= 2 && h.rows.iter().all(|r| r.len() == cols);
    let max_cell_words = h.rows.iter().flat_map(|r| r.iter()).map(|c| c.split_whitespace().count()).max().unwrap_or(0);
    rectangular && max_cell_words <= MAX_PROSE_TABLE_CELL_WORDS
}

/// Whether a table hit found in a prose column reads as a table: a brief
/// grid, or rows that mostly hold figures (a cell of values, or a cell ending
/// in `ROW_TRAILING_FIGURES` numbers; a figure's labels may be long).
/// Anything else is sentence fragments of the column cut at word gaps that
/// happen to line up: a number in running text shares its cell with words.
fn reads_as_table(h: &TableHit) -> bool {
    let number = |t: &&&str| is_value_token(t) && t.chars().any(|c| c.is_ascii_digit());
    let holds_figures = |c: &String| {
        let tokens: Vec<&str> = c.split_whitespace().collect();
        let trailing = tokens.iter().rev().take_while(number).count();
        (!tokens.is_empty() && tokens.iter().all(|t| is_value_token(t))) || trailing >= ROW_TRAILING_FIGURES
    };
    let value_rows = h.rows.iter().filter(|r| r.iter().any(holds_figures)).count();
    brief_grid(h) || value_rows as f64 >= PROSE_TABLE_VALUE_ROW_SHARE * h.rows.len() as f64
}

/// Render a page's lines. A page whose content sits in side-by-side regions
/// (`split_side_by_side`) runs the whole table and text pipeline on each
/// region separately and reads them in order (left before right, each half
/// split again when it holds regions side by side itself); any other page runs
/// it once on all its lines, exactly as before. Headings in every region are
/// measured against the whole page's body size. Returns the text and every
/// recovered table.
pub(super) fn render_page_regions(ctx: &RegionCtx, lines: &mut Vec<Vec<Span>>) -> (String, Vec<TableHit>) {
    let regions = if ctx.detect_layout { split_side_by_side_around(lines, ctx.page_height, ctx.underline_segs, ctx.charts, ctx.tables) } else { None };
    let Some(regions) = regions else {
        return render_region(ctx, lines, false);
    };
    let _page_body = scope_page_body_size(body_size_for(lines));
    let mut parts: Vec<String> = Vec::new();
    let mut all_hits = Vec::new();
    render_regions(ctx, regions, 1, &mut parts, &mut all_hits);
    (parts.join("\n\n"), all_hits)
}

fn render_regions(
    ctx: &RegionCtx,
    regions: Vec<PageRegion>,
    depth: usize,
    parts: &mut Vec<String>,
    all_hits: &mut Vec<TableHit>,
) {
    let run = |mut region: Vec<Vec<Span>>, parts: &mut Vec<String>, all_hits: &mut Vec<TableHit>| {
        let nested = if depth < MAX_REGION_DEPTH { split_side_by_side_around(&region, ctx.page_height, ctx.underline_segs, ctx.charts, ctx.tables) } else { None };
        if let Some(nested) = nested {
            render_regions(ctx, nested, depth + 1, parts, all_hits);
            return;
        }
        // One side of a split band that reads as running prose is one column
        // of text: the whole-page two-column test that drops a paragraph's
        // lined-up word gaps as table hits cannot see it, so say so.
        let prose_column = is_prose(&region);
        let (text, hits) = render_region(ctx, &mut region, prose_column);
        if !text.trim().is_empty() {
            parts.push(text);
        }
        all_hits.extend(hits);
    };
    for region in regions {
        match region {
            // A full-width stretch was already searched for bands.
            PageRegion::Full(mut rows) => {
                let (text, hits) = render_region(ctx, &mut rows, false);
                if !text.trim().is_empty() {
                    parts.push(text);
                }
                all_hits.extend(hits);
            }
            PageRegion::Split { left, right } => {
                run(left, parts, all_hits);
                run(right, parts, all_hits);
            }
        }
    }
}

/// The table and text pipeline over one region's lines. `prose_column`: the
/// region is one column of running prose (a side of a split band), where only
/// hits that read as tables (`reads_as_table`) are kept.
fn render_region(ctx: &RegionCtx, lines: &mut Vec<Vec<Span>>, prose_column: bool) -> (String, Vec<TableHit>) {
    let RegionCtx {
        detect_tables,
        detect_layout,
        detect_math,
        vertical_segs,
        underline_segs,
        cell_rects,
        page_height,
        page_width,
        ..
    } = *ctx;
    let mut hits = if detect_tables {
        find_tables(&lines)
    } else {
        Vec::new()
    };
    // Stage-3b: re-run the grid scan with a wider alignment tolerance over
    // rows the strict pass missed (jittered / borderless tables).
    if detect_tables {
        let gap_hits = find_gap_tables(&lines, &hits);
        if std::env::var("PDF2MD_DEBUG").is_ok() {
            eprintln!("DBG: find_tables hits={}, gap_hits={}", hits.len(), gap_hits.len());
        }
        hits.extend(gap_hits);
        hits.sort_by(|a, b| a.start.cmp(&b.start));
    }
    if std::env::var("PDF2MD_DEBUG").is_ok() {
        eprintln!("DBG: total hits before 2col filter: {}", hits.len());
    }
    // When a page contains a 2-column prose reading block, filter out any
    // 2-column table hits that lie inside the prose block (false positive prose).
    // Genuine tables with >= 3 columns or outside the prose block are kept.
    if detect_layout {
        if let Some(pc) = page_two_columns(&lines) {
            let col_top = pc.left.iter().chain(pc.right.iter())
                .map(|l| l[0].y).fold(f64::NEG_INFINITY, f64::max);
            let col_bottom = pc.left.iter().chain(pc.right.iter())
                .map(|l| l[0].y).fold(f64::INFINITY, f64::min);
            hits.retain(|h| {
                let num_cols = h.rows.iter().map(|r| r.len()).max().unwrap_or(0);
                if num_cols >= 3 {
                    return true;
                }
                let hit_y0 = lines[h.end][0].y;
                let hit_y1 = lines[h.start][0].y;
                let outside_prose = hit_y0 > col_top || hit_y1 < col_bottom;
                if outside_prose {
                    return true;
                }
                // Inside the two-column block: a genuine 2/3-column *table*
                // should be kept even when `page_two_columns` misreads the
                // table's own aligned columns as a prose gutter. Only drop a
                // hit that is actually prose noise: ragged columns, or cells
                // that hold long flowing text (a paragraph fragment). A real
                // table has a consistent column count and brief cells.
                brief_grid(h)
            });
        }
    }
    if prose_column {
        hits.retain(reads_as_table);
    }
    // A region enclosed by drawn rules (an outer left/right pair plus >= 2
    // interior vertical rules spanning most of the region height) defines its
    // own columns exactly. Rebuild it as one table before the ledger re-anchors
    // on a statement header: this keeps a sidebar outside the right rule out of
    // the grid, carries rows across an empty ruled gap to the frame bottom, and
    // joins a multi-line header cell instead of emitting it as headings.
    let hits = if detect_tables {
        crate::layout::tables::apply_ruled_frame_model_with_rules(
            &lines,
            hits,
            vertical_segs,
            underline_segs,
            cell_rects,
        )
    } else {
        hits
    };
    // A grid whose every cell is bounded by drawn rules states its rows,
    // columns and spanning cells exactly; it is read cell by cell whatever the
    // passes above made of its text.
    let hits = if detect_tables {
        crate::layout::tables::ruled_frame::apply_closed_grid_model(&lines, hits, ctx.tables)
    } else {
        hits
    };
    // A statement operations ledger is not always a ruler-aligned grid: its
    // header labels can sit off-baseline and off-centre, so the generic passes
    // above either miss it or split it into 2/3-column fragments. When a ledger
    // header is present, rebuild the whole ledger region from it as one table,
    // replacing the fragment hits inside that region. The page's drawn vertical
    // rules, when they fully separate the columns, give the exact cuts. Gated on
    // `detect_tables` so `--no-tables` still renders the page as plain text.
    let hits = if detect_tables {
        crate::layout::tables::apply_ledger_model_with_rules(&lines, hits, vertical_segs)
    } else {
        hits
    };
    // A statistical table whose labels run out in dot leaders over many
    // right-aligned value columns fuses each leader with its first value and
    // leaves its short-code header rows ("Q1", "2025") outside the generic
    // grid; rebuild that region from its own leader/column model.
    let hits = if detect_tables {
        crate::layout::tables::apply_leader_table_model_with_rules(&lines, hits, underline_segs)
    } else {
        hits
    };
    // A key/value summary box (short labels, each with an amount beside or below
    // it) is not a ruler grid and is not a ledger; detect it on whatever the
    // passes above did not already claim.
    let hits = if detect_tables {
        crate::layout::tables::append_key_value_boxes(&lines, hits)
    } else {
        hits
    };
    // A header row whose labels share no ruler with right-aligned value columns
    // (or sit centred over a column group) was left above the table; attach it
    // back as the table's header rows. Footnote letters on values are marked
    // first (`1 990^b`), so a marked value still reads as a value.
    let hits = if detect_tables {
        let hits = crate::layout::tables::mark_value_footnotes(&lines, hits);
        crate::layout::tables::attach_header_rows(&lines, hits)
    } else {
        hits
    };
    // A grid whose rows are separated by thin full-width rules states its
    // rows exactly; a region the passes above left fragmented (a wrapped,
    // vertically centred header band split off, a spacer or sub-header band
    // splitting the body) is rebuilt from its rule bands.
    let hits = if detect_tables {
        crate::layout::tables::apply_rule_band_model(&lines, hits, underline_segs)
    } else {
        hits
    };
    // A header drawn as shaded (or boxed) cells states the table's columns and
    // header levels exactly; a table under one is rebuilt from it, its
    // vertically centred and grouped header labels attached as header rows.
    let hits = if detect_tables {
        crate::layout::tables::apply_header_grid_model(&lines, hits, cell_rects, underline_segs, detect_math)
    } else {
        hits
    };
    // A row of `(1) (2) ... (n)` markers numbers the value columns exactly; the
    // header band above it and the body below are rebuilt on those columns,
    // replacing the fragments the passes above left (header band loose above
    // the table, body split at a wrapped stub label).
    let hits = if detect_tables {
        crate::layout::tables::apply_column_number_model_with_rules(&lines, hits, vertical_segs)
    } else {
        hits
    };
    // Row labels wrapped in a narrow stub column, the row's figures on the
    // label's first line, split the generic grid at every run of label lines
    // and leave the header band above loose; that region is rebuilt with each
    // label joined to its row and the band as the header.
    let hits = if detect_tables {
        crate::layout::tables::apply_wrapped_stub_model(&lines, hits, underline_segs)
    } else {
        hits
    };
    // A header band framed by two full-width rules right above the body states
    // the table's column labels; band lines the passes above left outside the
    // table are folded back into its header rows.
    let hits = if detect_tables {
        crate::layout::tables::attach_rule_framed_header_bands_with_math(&lines, hits, underline_segs, detect_math)
    } else {
        hits
    };
    // Footnote markers glued onto cell labels render as in prose (`word$^{1}$`)
    // when inline math is on.
    let hits = if detect_tables && detect_math {
        crate::layout::tables::mark_cell_footnotes(&lines, hits)
    } else {
        hits
    };
    // A lone `*` note under a table that stars its values keeps its mark
    // instead of turning into a list bullet.
    crate::layout::tables::escape_star_notes(lines, &hits);
    // Underline: match collected thin horizontal rules to spans, skipping any
    // visual line already claimed by a recovered table (whose row borders are
    // the same sort of thin rule).
    if !underline_segs.is_empty() {
        let covered: std::collections::HashSet<usize> =
            hits.iter().flat_map(|h| h.start..=h.end).collect();
        mark_underlines(lines, underline_segs, &covered);
    }
    let table_rendered = !hits.is_empty();
    let text = if table_rendered {
        // Byte-identical to the plain text renderer when no table is found.
        let render: crate::layout::reading_order::LineRenderer = if detect_math {
            crate::layout::latex_math::render_math_line
        } else {
            crate::layout::reading_order::render_line_text
        };
        crate::layout::tables::render_with_tables_using(&lines, &hits, page_height, Some(page_width), render)
    } else if detect_layout {
        if detect_math {
            render_math(&lines, underline_segs, page_height, true, Some(page_width))
        } else {
            render_human_order(&lines, page_height, true, Some(page_width))
        }
    } else if detect_math {
        render_math(&lines, underline_segs, page_height, false, Some(page_width))
    } else {
        render_cluster(&lines, Some(page_width))
    };

    (text, hits)
}
