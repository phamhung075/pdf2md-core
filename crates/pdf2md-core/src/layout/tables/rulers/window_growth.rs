// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Opening a table window on a seed row pair and growing it down the band.

use super::*;

/// One band of consecutive rows being scanned for tables.
pub(super) struct BandScan<'a> {
    pub index: &'a RowIndex<'a>,
    pub info: &'a [RowInfo],
    pub lines: &'a [Vec<Span>],
    pub band: &'a [usize],
    /// Alignment tolerance of the whole scan, and its multiple of a row's own.
    pub tol: f64,
    pub tol_mult: f64,
    pub wide_ok: bool,
}

/// The first row pair a table may open on.
pub(super) struct Seed<'a> {
    pub hi: usize,
    pub table: RulerWindow<'a>,
    pub match_lo: usize,
    pub match_hi: usize,
}

impl<'a> BandScan<'a> {
    /// A genuine two-row seed doesn't have to be two *adjacent* lines: a
    /// multi-line item description commonly wraps onto its own
    /// continuation row(s) between one numeric data row and the next
    /// (e.g. an invoice line item followed by "Période de 01/12/2018 au
    /// 31/12/2018" before the next item), and that continuation row
    /// shares no column position with either data row at all — it isn't
    /// pruned by the straddle veto, it simply contributes nothing to
    /// `cluster_positions`. Trying only `hi = lo + 1` therefore never
    /// finds a seed once real data rows are separated by such filler, and
    /// the whole table silently falls back to plain text. Search forward
    /// from `lo` for the nearest row that *does* share >= 2 rulers with
    /// it, skipping over non-participating rows in between (capped, so a
    /// page with no real table nearby doesn't pay for an unbounded scan).
    pub(super) fn seed(&self, lo: usize) -> Option<Seed<'a>> {
        const MAX_SEED_LOOKAHEAD: usize = 12;
        let (index, info, band) = (self.index, self.info, self.band);
        let hi_limit = band.len().min(lo + 1 + MAX_SEED_LOOKAHEAD);
        for hi in (lo + 1)..hi_limit {
            // Only skip PAST a row that has no column-like spacing of its
            // own (a filler/continuation line — see `row_has_internal_gutter`).
            // A row that DOES look like its own data row (multiple
            // cell-like gaps) but merely missed strict tolerance (e.g. a
            // few tenths of a point of jitter) must not be leapfrogged:
            // that's exactly the case the separate, looser stage-3b pass
            // (`find_gap_tables`) exists to recover on its own tolerance,
            // and skipping past it here would let the strict pass
            // absorb jittered grids it is deliberately too tight to see.
            if hi > lo + 1 {
                let mid = band[hi - 1];
                if index.row(mid).has_internal_gutter(min_gutter_for(info[mid].size)) {
                    break;
                }
            }
            let min_gutter = min_gutter_for(info[band[lo]].size.max(info[band[hi]].size));
            let table = index.window(band[lo], band[hi], min_gutter, self.wide_ok);
            let match_lo = table.matches(band[lo], self.tol * 1.5);
            let match_hi = table.matches(band[hi], self.tol * 1.5);
            if match_lo >= 2 && match_hi >= 2 {
                return Some(Seed { hi, table, match_lo, match_hi });
            }
        }
        None
    }

    /// Grow the seeded window `lo..=hi` while the next row belongs to it.
    /// Returns its last band position and the window its rulers come from
    /// (which ends earlier when single-column lines were annexed last).
    pub(super) fn grow(&self, lo: usize, seed_hi: usize, seed: RulerWindow<'a>) -> (usize, RulerWindow<'a>) {
        let (index, info, band, lines, tol) = (self.index, self.info, self.band, self.lines, self.tol);
        let (mut hi, mut table) = (seed_hi, seed);
        let min_gutter = table.min_gutter();
        // Whether this seed is a genuinely multi-column grid (3+ rulers).
        // A 2-column label/value block has no separate right-aligned
        // amount column for a totals block to share, so it keeps the
        // original (more permissive) growth rule.
        let seed_is_multi_col = table.rulers().len() >= 3;
        while hi + 1 < band.len() {
            let next_ri = band[hi + 1];
            // Grow only when the candidate row populates at least two
            // columns the table has *already* established. Judging the row
            // against the ruler set recomputed after adding it (the old
            // `next_match`) is circular: the row contributes its own new
            // rulers and then trivially "matches" them. An adjacent
            // totals/VAT/Règlement block under a multi-column line-item
            // grid shares only the right-aligned amount edge and would
            // otherwise be annexed wholesale. The membership test uses the
            // table's own font scale, not the pass-wide `tol` (inflated by
            // the largest title on the page). A genuine two-column
            // label/value grid has no amount column to be shared with a
            // totals block, so it keeps the original growth rule.
            let member_size = info[band[lo]].size.max(info[next_ri].size).max(0.1);
            let member_tol = (1.5 * self.tol_mult * tol_for(member_size)).min(tol * 1.5);
            let next = index.window(band[lo], next_ri, min_gutter, self.wide_ok);
            // The membership rule only kicks in for a genuinely
            // multi-column seed AND a candidate set in a *smaller* font
            // than the table's own anchor row: the signature of a
            // totals/VAT summary appended below a product grid. A table
            // whose rows keep the same size (or grow into a larger
            // header) grows exactly as before, so header/invoice blocks
            // and ordinary continuations are untouched.
            let candidate_smaller_font = info[next_ri].size < info[band[lo]].size;
            let grows = if seed_is_multi_col && candidate_smaller_font {
                table.two_match(next_ri, member_tol) && next.has_two()
            } else {
                next.two_match(next_ri, tol * 1.5)
            };
            if grows {
                hi += 1;
                table = next;
                continue;
            }
            // Single-column continuation row (e.g. wrapped airport name in a multi-line cell)
            if next.matches(next_ri, tol * 1.5) == 1 {
                let rulers = table.rulers();
                // Deliberately the strict (non-exempted) straddle check
                // here, unlike `table_rulers`'s own filter and the final
                // window gate below: this decides whether to keep
                // GROWING the table past its current end, and the
                // prose-only exemption exists to stop a *filler row
                // inside an already-bounded window* from vetoing the
                // table's rulers — not to let arbitrary trailing prose
                // (e.g. a legal disclaimer paragraph after the table)
                // get annexed as one more "continuation" row just
                // because it has no internal gutter of its own.
                let straddles = rulers[1..]
                    .iter()
                    .any(|&r| info[next_ri].words.iter().any(|w| w.x0 < r - tol && w.x1 > r + tol));
                if !straddles {
                    let has_future_match =
                        (hi + 2..band.len().min(hi + 4)).any(|fut_idx| table.two_match(band[fut_idx], tol * 1.5));
                    // A wrapped continuation of the *final* data row's
                    // cell has no future row to vouch for it — the table
                    // simply ends below. `has_future_match` alone therefore
                    // always drops it, splitting the cell value in two: the
                    // tail is emitted as a stray paragraph after the table.
                    // Annex it when it is a short, single-cell line that
                    // continues a *non-first* column the previous row
                    // actually populated, within the table's own line
                    // pitch. The first column is the row anchor (a lone
                    // first-column line below the table is new content, not
                    // an overflow of the cell above), and a trailing
                    // paragraph sits further down and/or spans a column
                    // gutter, so it is still left out.
                    let continues_populated_value_cell = {
                        let single_cell = !index.row(next_ri).has_internal_gutter(min_gutter);
                        let gap = lines[band[hi]][0].y - lines[next_ri][0].y;
                        let pitch = 2.2 * info[band[hi]].size.max(info[next_ri].size).max(1.0);
                        let within_pitch = gap > 0.0 && gap <= pitch;
                        let continues_nonfirst = rulers[1..].iter().any(|&r| {
                            index.row(next_ri).matches_ruler(r, tol * 1.5) && index.row(band[hi]).matches_ruler(r, tol * 1.5)
                        });
                        single_cell && within_pitch && continues_nonfirst
                    };
                    if has_future_match || continues_populated_value_cell {
                        hi += 1;
                        continue;
                    }
                }
            }
            break;
        }
        (hi, table)
    }
}
