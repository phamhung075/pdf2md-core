// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Stage 3 & Stage 3b ruler scanning, grid alignment, and column corridor analysis.

use super::*;

/// Whether `words` (in left-to-right order) shows any column-like internal
/// spacing of its own — i.e. at least one gap between consecutive words is at
/// least `min_gutter`. A row where every word sits within ordinary
/// word-spacing of the next reads as one flowing sentence, not separate
/// cells.
pub(super) fn row_has_internal_gutter(words: &[WordTok], min_gutter: f64) -> bool {
    words.windows(2).any(|p| p[1].x0 - p[0].x1 >= min_gutter)
}

/// Whether `text` is a measurement/currency unit token — "Unit(s)", "Liter",
/// "kg", "€", "%" and the like. Used to keep a tight number+unit pair ("20
/// Unit(s)") inside one cell while letting a tight rank+name pair ("1 CAPIN")
/// split into two columns.
pub(super) fn is_unit_like(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    let clean = t.trim_matches(|c: char| !c.is_alphanumeric() && c != '%' && c != '€' && c != '$' && c != '£' && c != '°');
    if clean.is_empty() {
        return false;
    }
    let base = clean.replace("(s)", "").replace('(', "").replace(')', "");
    const KNOWN_UNITS: &[&str] = &[
        "unit", "units", "liter", "liters", "litre", "litres",
        "kg", "g", "mg", "t", "m", "cm", "mm", "km", "l", "ml", "cl", "dl",
        "s", "sec", "min", "h", "hr", "hrs",
        "eur", "usd", "gbp", "chf", "%", "€", "$", "£",
        "pcs", "pce", "pces", "stk", "un", "ex", "ct", "boite", "bte", "colis", "paq", "pkg",
        "bar", "kpa", "mpa", "pa", "mbar", "rpm", "hz", "khz", "mhz", "ghz",
        "kw", "kwh", "w", "v", "a", "kva", "var",
        "m³", "cm³", "mm²", "cm²", "m²", "µm", "μm", "da", "dan",
    ];
    KNOWN_UNITS.contains(&base.as_str()) || KNOWN_UNITS.contains(&clean)
}

/// [`RowFacts::start_is_separate_cell`] of one row.
#[cfg(test)]
pub(super) fn start_ruler_is_separate_cell(row: &RowInfo, x: f64, tol: f64, min_gutter: f64) -> bool {
    RowFacts::new(row).start_is_separate_cell(x, tol, min_gutter)
}

/// A running-prose line carries at least this many words: a full-width
/// justified body line holds roughly twelve to twenty, while a table header of
/// short labels rarely reaches it, and any row that shows its own column-like
/// internal gutter is excluded regardless of length.
const PROSE_MIN_WORDS: usize = 8;

/// A prose line must span at least this fraction of the ruler extent (the
/// distance from the grid's leftmost to rightmost detected column) to read as
/// full-width body text rather than a short label or a single cell. A wrapped
/// paragraph's last line is only partly filled and is handled separately by
/// [`row_is_body_text`], which follows a paragraph run.
const PROSE_SPAN_FRAC: f64 = 0.9;

/// Whether `row` opens with a figure/table caption prefix — "Table 2",
/// "Figure 3", "Fig. 4", or "Tableau 1" followed by a number. A caption labels
/// the grid it sits beside or below and must never be treated as one of its
/// rows: its words can accidentally align with the grid's own columns.
pub(super) fn has_caption_prefix(row: &RowInfo) -> bool {
    let first = match row.words.first() {
        Some(w) => w.text.trim().to_ascii_lowercase(),
        None => return false,
    };
    if !matches!(first.as_str(), "table" | "figure" | "fig" | "fig." | "tableau") {
        return false;
    }
    row.words.get(1).map_or(false, |n| {
        n.text
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .chars()
            .next()
            .map_or(false, |c| c.is_ascii_digit())
    })
}

/// Whether `row` reads as a full-width running-prose line rather than a table
/// row: it shows no column-like internal gutter of its own (every word sits
/// within ordinary word-spacing of the next), carries at least
/// [`PROSE_MIN_WORDS`] words, and its text spans at least [`PROSE_SPAN_FRAC`]
/// of the ruler extent. Justified body text whose ragged word edges happen to
/// align with column positions would otherwise seed, be annexed as a header,
/// or be grown into a table window and swallow the paragraph.
///
/// The gutter threshold is taken from the row's *own* font, not the window's:
/// a body line set larger than the grid below it has wider word spaces that
/// must not be mistaken for the smaller grid's column gutters.
pub(super) fn row_is_prose(row: &RowInfo, rulers: &[f64]) -> bool {
    if row.words.len() < PROSE_MIN_WORDS {
        return false;
    }
    if row_has_internal_gutter(&row.words, min_gutter_for(row.size)) {
        return false;
    }
    let (Some(&first), Some(&last)) = (rulers.first(), rulers.last()) else {
        return false;
    };
    let extent = last - first;
    if extent <= 0.0 {
        return false;
    }
    let x0 = row.words.first().map_or(first, |w| w.x0);
    let x1 = row.words.last().map_or(last, |w| w.x1);
    (x1 - x0) >= PROSE_SPAN_FRAC * extent
}

/// [`row_is_prose`] plus the caption-prefix veto: neither a running-prose line
/// nor a figure/table caption may seed a table window, be annexed as its
/// header, or be grown into its body.
pub(super) fn row_is_prose_or_caption(row: &RowInfo, rulers: &[f64]) -> bool {
    has_caption_prefix(row) || row_is_prose(row, rulers)
}

/// Whether `row` is body text (prose or caption) that must not be emitted as a
/// table row, given whether the body-text run it may continue is already open.
///
/// A wrapped paragraph's last line is only partly filled, so it fails the
/// full-width test in [`row_is_prose`] on its own; a no-gutter, wordy line that
/// follows (or precedes) body text is still that paragraph's continuation.
pub(super) fn row_is_body_text(row: &RowInfo, rulers: &[f64], continues_body: bool) -> bool {
    if row_is_prose_or_caption(row, rulers) {
        return true;
    }
    continues_body
        && row.words.len() >= PROSE_MIN_WORDS
        && !row_has_internal_gutter(&row.words, min_gutter_for(row.size))
}

/// Drop fully-empty leading and trailing columns from a rectangular cell grid.
pub(super) fn drop_empty_edge_columns(rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let ncol = rows.first().map_or(0, |r| r.len());
    let mut c0 = 0usize;
    let mut c1 = ncol;
    while c0 < c1 && rows.iter().all(|r| r.get(c0).map_or(true, |c| c.trim().is_empty())) {
        c0 += 1;
    }
    while c1 > c0 && rows.iter().all(|r| r.get(c1 - 1).map_or(true, |c| c.trim().is_empty())) {
        c1 -= 1;
    }
    rows.into_iter().map(|r| r[c0..c1].to_vec()).collect()
}

/// Cells to emit for an already-accepted grid window, with the leading and
/// trailing body-text rows (see [`row_is_body_text`]) removed. Returns the
/// emitted line indices and the consolidated cells, or `None` when fewer than
/// two table rows remain or the trimmed rows no longer read as a table.
///
/// Detection and validation stay with the caller over the *full* window; only
/// the emission is trimmed, so no grid is invented and no accepted one is
/// dropped — the paragraph inside the window simply renders as text.
pub(super) fn trimmed_table(
    info: &[RowInfo],
    win_rows: &[usize],
    rulers: &[f64],
    lines: &[Vec<Span>],
    tol: f64,
    min_gutter: f64,
    spine: bool,
) -> Option<(Vec<usize>, Vec<Vec<String>>)> {
    let mut is_body: Vec<bool> = Vec::with_capacity(win_rows.len());
    let mut prev_body = false;
    for &ri in win_rows {
        let body = row_is_body_text(&info[ri], rulers, prev_body);
        is_body.push(body);
        prev_body = body;
    }
    let e0 = is_body.iter().position(|&b| !b).unwrap_or(win_rows.len());
    let e1 = is_body.iter().rposition(|&b| !b).map(|i| i + 1).unwrap_or(0);
    if e1 <= e0 + 1 {
        return None;
    }
    let emit_rows: Vec<usize> = win_rows[e0..e1].to_vec();
    let table_rows = bucket_rows_content_aware(info, &emit_rows, rulers, tol, min_gutter);
    let (table_rows, _) = merge_complementary_columns(table_rows, &emit_rows, info, rulers, tol);
    let rows2 = drop_empty_edge_columns(table_rows);
    if !is_tabular_rows(&rows2) {
        return None;
    }
    let consolidated = consolidate_table_rows(rows2, &emit_rows, lines, info, rulers, spine);
    Some((emit_rows, consolidated))
}

/// Whether the row at `row_idx` is a plausible table header that sits directly
/// above a detected grid and may be annexed to it.
///
/// A wrapped/multi-line table header is often set immediately above the first
/// data row yet contributes none of the `>= 2` shared rulers the seed needs —
/// its cells are multi-word and their left edges fall between the data
/// columns' rulers — so the seed starts at the first data row and the header
/// is emitted as loose text above the table, failing every `top_heading`
/// relation. Annexing it must not promote an unrelated caption or prose line,
/// so the row is accepted only when:
///   * it aligns with at least two of the table's own column rulers (a
///     left-margin title matches only column 0);
///   * no word straddles an interior ruler (a spanning cell would fragment the
///     emitted cells);
///   * it is a short label row, not a sentence: every bucketed cell holds
///     fewer than five words and the row does not exceed a column-proportional
///     word budget (a 10- or 15-column grid necessarily has 10+ header words).
pub(super) fn header_like_row(
    info: &[RowInfo],
    row_idx: usize,
    rulers: &[f64],
    tol: f64,
    min_gutter: f64,
) -> bool {
    if rulers.len() < 2 {
        return false;
    }
    let row = &info[row_idx];
    if row.words.is_empty() {
        return false;
    }
    // NOTE: no `row_has_internal_gutter` gate here. Many real multi-column
    // headers use compact spacing or short column labels whose consecutive
    // words are separated by less than `min_gutter`; the `matched >= 2`
    // test below already guarantees alignment with at least two columns.
    // The previous hard cap of eight words rejected every wide grid's header
    // out of hand (a 10- or 15-column table has at least that many header
    // tokens). Scale the budget with the detected column count instead.
    let max_header_words = (3 * rulers.len()).max(12);
    if row.words.len() > max_header_words {
        return false;
    }
    // Header cells are frequently centred over their column rather than
    // left-aligned on the data's start ruler, so a label such as the Mistral
    // table's `MT Bench` starts ~1.5pt right of the `6.84` value ruler below
    // it. The pass-wide `tol` is derived from the smallest font on the page
    // (often < 1pt), so the exact `tol * 1.5` test rejected the only row that
    // would have kept the header attached, leaving `Guardrails`/`MT Bench` as
    // detached bold body text. A floor of 2pt keeps a genuine two-cell header
    // matching while the no-straddle and short-cell gates below still reject
    // prose and captions.
    let match_tol = (tol * 1.5).max(2.0);
    let facts = RowFacts::new(row);
    let matched = rulers.iter().filter(|&&r| facts.matches_ruler(r, match_tol)).count();
    if matched < 2 {
        return false;
    }
    // A header row may legitimately carry a wide merged cell that spans
    // several columns ("ClGlt Dossard" over the rank/bib rulers), so a
    // `Spanning` crossing is tolerated here; only an interior word of a
    // multi-word cell (`Veto`) would truly fragment the emitted cells.
    if rulers[1..].iter().any(|&r| facts.straddles(rulers, r, tol, min_gutter)) {
        return false;
    }
    bucket(info, row_idx, rulers)
        .iter()
        .all(|c| c.split_whitespace().count() < 5)
}

/// Start positions shared by at least two of `rows` (the column-start
/// candidates for a window), used to tell a genuine merged cell from a
/// fragmenting interior word-start.
pub(super) fn supported_starts(info: &[RowInfo], rows: &[usize], tol: f64) -> Vec<f64> {
    let mut pts: Vec<(f64, usize)> = Vec::new();
    for &ri in rows {
        for &s in &info[ri].starts {
            pts.push((s, ri));
        }
    }
    cluster_positions(pts, tol)
}
