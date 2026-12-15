// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Stage 3 & Stage 3b ruler scanning, grid alignment, and column corridor analysis.

use super::*;
use std::cell::OnceCell;

/// [`scan_aligned_grids`] with the merged-cell `wide_ok` veto setting threaded
/// through to the rulers ([`RulerWindow`]).
pub(super) fn scan_aligned_grids_opts(
    lines: &[Vec<Span>],
    tol_mult: f64,
    covered: &[TableHit],
    wide_ok: bool,
) -> Vec<TableHit> {
    // A grid needs at least a header row and one data row (2 lines). A single
    // visual line can never hold a table, so reject below 2.
    if lines.len() < 2 {
        return Vec::new();
    }

    let info: Vec<RowInfo> = lines
        .iter()
        .map(|l| {
            let words = line_words(l);
            let mut starts: Vec<f64> = words.iter().map(|w| w.x0).collect();
            starts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut ends: Vec<f64> = words.iter().map(|w| w.x1).collect();
            ends.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            RowInfo {
                words,
                starts,
                ends,
                size: l[0].size.max(0.1),
            }
        })
        .collect();

    let tol = tol_mult
        * info
            .iter()
            .map(|r| tol_for(r.size))
            .fold(0.0f64, f64::max);

    let index = RowIndex::new(&info, tol);

    // Vertical bands of consecutive rows that could sit in one grid (tight line pitch,
    // no huge paragraph gap inside). Rows already claimed by a previous pass are excluded.
    let mut bands: Vec<Vec<usize>> = Vec::new();
    for (i, r) in info.iter().enumerate() {
        if r.words.is_empty() {
            continue;
        }
        if covered.iter().any(|h| h.start <= i && i <= h.end) {
            continue;
        }
        match bands.last_mut() {
            Some(band) => {
                let prev = *band.last().unwrap();
                let gap = lines[prev][0].y - lines[i][0].y;
                let scale = info[prev].size.max(r.size);
                let line_pitch = 1.2 * scale;
                // Never bridge a region another pass already claimed. A band
                // that spans a previous hit's rows keeps only the rows around
                // it, yet the resulting `TableHit` covers the whole contiguous
                // line range — so the covered rows are neither in the hit's
                // `rows` nor rendered as text. Split the band instead, leaving
                // the previous hit in place.
                let bridges_covered = (prev + 1..i)
                    .any(|k| covered.iter().any(|h| h.start <= k && k <= h.end));
                if !bridges_covered && gap >= 0.0 && (gap <= 3.8 * line_pitch || gap <= 38.0) {
                    band.push(i);
                } else {
                    bands.push(vec![i]);
                }
            }
            None => bands.push(vec![i]),
        }
    }

    let mut hits: Vec<TableHit> = Vec::new();
    for band in bands {
        if band.len() < 2 {
            continue;
        }
        t(&format!(
            "BAND [{}-{}] rows={}: {}",
            band[0],
            band[band.len() - 1],
            band.len(),
            band.iter()
                .map(|&i| format!("[{}:{}]", i, line_text(&lines[i])))
                .collect::<Vec<_>>()
                .join(" | ")
        ));
        let scan = BandScan { index: &index, info: &info, lines, band: &band, tol, tol_mult, wide_ok };
        let mut lo = 0usize;
        // The table emitted last: a later block's header climb stops at its body (`header_climb_floor`).
        let mut above = TableAbove::default();
        while lo + 1 < band.len() {
            let Some(Seed { hi, table, match_lo, match_hi }) = scan.seed(lo) else {
                t(&format!(
                    "  REJECT at lo={} (line {} '{}'): no seed hi within lookahead [seed check]",
                    lo, band[lo], line_text(&lines[band[lo]])
                ));
                lo += 1;
                continue;
            };
            t(&format!(
                "  SEED lo={} (line {} '{}') hi={} (line {} '{}'): rulers={:?} match_lo={} match_hi={}",
                lo, band[lo], line_text(&lines[band[lo]]),
                hi, band[hi], line_text(&lines[band[hi]]),
                table.rulers(), match_lo, match_hi
            ));
            let min_gutter = table.min_gutter();
            let (mut hi, table) = scan.grow(lo, hi, table);
            let rulers = table.rulers();
            // A wrapped/multi-line table header is often set immediately above
            // the first data row but produced none of the seed's shared rulers
            // (its multi-word cells left-align between the data columns), so it
            // was emitted as loose text above the table and every `top_heading`
            // relation failed. Annex up to four immediately-preceding header
            // lines from the same band when each is provably header-like (a
            // complex 3-line bilingual header is common in the French corpus).
            let mut win_lo = lo;
            let floor = header_climb_floor(&info, &band, lo, &above, tol);
            while win_lo > floor && lo - win_lo < 4 {
                let prev = band[win_lo - 1];
                let gap = lines[prev][0].y - lines[band[win_lo]][0].y;
                let size = info[prev].size.max(info[band[win_lo]].size).max(0.1);
                if !(gap > 0.0 && gap <= 2.2 * size) {
                    break;
                }
                if !header_like_row(&info, prev, rulers, tol, min_gutter) {
                    break;
                }
                win_lo -= 1;
            }
            // When the window opens with a two-line header, its columns are the
            // spine row's cells; deriving them from this row and growing over a
            // tall first-column cell keeps wrapped continuation lines inside
            // the row instead of letting them seed phantom rulers (and lets a
            // header column whose label starts on only one line survive).
            let spine_rulers = header_spine_refine(
                &info,
                lines,
                &band,
                &mut win_lo,
                &mut hi,
                tol,
                min_gutter,
                rulers,
            );
            let spine_active = spine_rulers.is_some();
            let rulers = with_stub_edge(&info, &band[win_lo..=hi], spine_rulers.unwrap_or_else(|| rulers.to_vec()), min_gutter, tol);
            let win_rows: Vec<usize> = band[win_lo..=hi].to_vec();
            t(&format!(
                "  WINDOW lo={} (line {}, '{}') hi={} (line {}, '{}') rulers={:?}",
                win_lo, band[win_lo], line_text(&lines[band[win_lo]]),
                hi, band[hi], line_text(&lines[band[hi]]),
                rulers
            ));

            // No indivisible word can straddle an interior column ruler,
            // except in a prose-only continuation row (see `RowFacts::straddle`)
            // or when the crossing word is a wide merged/spanning cell
            // (`straddles_wide_ok`). As in `RulerWindow`, a crossing
            // only vetoes a ruler the window genuinely agrees on; a spurious
            // candidate crossed by a header's edge cell must not reject the
            // whole window.
            let win_starts = OnceCell::new();
            let has_straddling_word = rulers[1..].iter().any(|&r| {
                let rows = || win_rows.iter().map(|&ri| index.row(ri));
                let straddled = |row: &RowFacts| {
                    if wide_ok {
                        row.straddles_wide_ok(r, tol, min_gutter, || win_starts.get_or_init(|| supported_starts(&info, &win_rows, tol)))
                    } else {
                        row.straddles(&rulers, r, tol, min_gutter)
                    }
                };
                rows().any(straddled) && rows().filter(|row| row.matches_ruler(r, tol)).take(2).count() == 2
            });
            if has_straddling_word {
                t(&format!(
                    "  REJECT window [{}-{}]: straddling word [straddle]",
                    band[lo], band[hi]
                ));
                lo += 1;
                continue;
            }

            let multi_col_rows = count_multi_col_rows(&info, &win_rows, &rulers);
            if multi_col_rows < 2 {
                t(&format!(
                    "  REJECT window [{}-{}]: multi_col_rows={} [multi_col<2]",
                    band[lo], band[hi], multi_col_rows
                ));
                lo += 1;
                continue;
            }
            if hi - lo + 1 >= 2 && rulers.len() >= 2 {
                let max_size = win_rows
                    .iter()
                    .map(|&i| info[i].size)
                    .fold(0.0f64, f64::max);
                let min_gutter = min_gutter_for(max_size);
                let ok_gutter = rulers.windows(2).all(|p| p[1] - p[0] >= min_gutter);
                if !ok_gutter {
                    t(&format!(
                        "  REJECT window [{}-{}]: min_gutter={} rulers={:?} [gutter]",
                        band[lo], band[hi], min_gutter, rulers
                    ));
                }
                if ok_gutter {
                    let mid1 = (rulers[0] + rulers[1]) / 2.0;
                    let mut distinct: std::collections::HashSet<String> =
                        std::collections::HashSet::new();
                    for &i in &win_rows {
                        let first: String = info[i]
                            .words
                            .iter()
                            .filter(|w| w.x0 < mid1)
                            .map(|w| w.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        if !first.trim().is_empty() {
                            distinct.insert(first);
                        }
                    }
                    if distinct.len() < 2 {
                        t(&format!(
                            "  REJECT window [{}-{}]: distinct_first_cols={} [no 2 distinct first cols]",
                            band[lo], band[hi], distinct.len()
                        ));
                    }
                    if distinct.len() >= 2 {
                        let flowing_rows = count_flowing_rows(&info, &win_rows, &rulers);
                        // The per-row `flowing` test fires on ANY tight
                        // adjacent pair, so a compact description cell or one
                        // overflowing word can mark a row "flowing" even in a
                        // clearly tabular grid (the 60-row, 16-column
                        // itinerary). A numeric/currency/time column is a
                        // structural table signal no paragraph has, and a grid
                        // whose adjacent columns are mostly separated by wide
                        // gutters is tabular too; either overrides the veto.
                        let table_has_data_tokens =
                            || win_rows.iter().any(|&ri| has_data_tokens(&bucket(&info, ri, &rulers)));
                        if flowing_rows >= 2
                            && flowing_rows * 2 >= multi_col_rows
                            && !table_has_data_tokens()
                            && !has_wide_column_majority(&info, &win_rows, &rulers)
                        {
                            t(&format!(
                                "  REJECT window [{}-{}]: flowing_rows={} multi_col_rows={} [flowing]",
                                band[lo], band[hi], flowing_rows, multi_col_rows
                            ));
                            lo += 1;
                            continue;
                        }

                        // Baseline acceptance gate: the *full* window must
                        // still read as a tabular grid exactly as it did
                        // before. This keeps the set of accepted windows
                        // identical to the previous release, so trimming can
                        // never promote a window the geometry rejected.
                        let full_rows: Vec<Vec<String>> =
                            bucket_rows_content_aware(&info, &win_rows, &rulers, tol, min_gutter);
                        let (full_rows, _) =
                            merge_complementary_columns(full_rows, &win_rows, &info, &rulers, tol);
                        let full_rows = drop_empty_edge_columns(full_rows);
                        if !is_tabular_rows(&full_rows) {
                            t(&format!(
                                "  REJECT window [{}-{}]: is_tabular_rows false [not_tabular]",
                                band[lo], band[hi]
                            ));
                            lo += 1;
                            continue;
                        }

                        // The window may have grown over leading/trailing
                        // caption or full-width prose rows: they helped it
                        // establish its columns, but they are not table rows.
                        // Trim them from the emitted grid so the paragraph is
                        // rendered as text instead of being swallowed.
                        let Some((emit_rows, consolidated_rows)) =
                            trimmed_table(&info, &win_rows, &rulers, lines, tol, min_gutter, spine_active)
                        else {
                            t(&format!(
                                "  REJECT window [{}-{}]: no table rows after trim [not_tabular]",
                                band[lo], band[hi]
                            ));
                            lo += 1;
                            continue;
                        };
                        let mut min_x = f64::INFINITY;
                        let mut max_x = f64::NEG_INFINITY;
                        let mut min_y = f64::INFINITY;
                        let mut max_y = f64::NEG_INFINITY;
                        for &i in &emit_rows {
                            for sp in &lines[i] {
                                min_x = min_x.min(sp.x);
                                max_x = max_x.max(sp.x + sp.advance);
                                min_y = min_y.min(sp.y);
                                max_y = max_y.max(sp.y);
                            }
                        }
                        hits.push(TableHit {
                            start: emit_rows[0],
                            end: *emit_rows.last().unwrap(),
                            rows: consolidated_rows,
                            bbox: BoundingBox::new(min_x, min_y, max_x, max_y),
                        });
                        lo = hi + 1;
                        above = TableAbove { end: lo, lefts: emit_rows.iter().filter_map(|&i| info[i].starts.first().copied()).collect() };
                        continue;
                    }
                }
            }
            lo += 1;
        }
    }
    hits
}
