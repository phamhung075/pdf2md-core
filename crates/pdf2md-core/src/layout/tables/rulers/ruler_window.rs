// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The column rulers of one window of rows, as far as they are asked for.
//!
//! The grid scan tries a window for every row it may start at and for every
//! row it may grow by, and a long table is tried from each of its rows. Most
//! of those windows only have to answer "do two of your rulers hold the next
//! row?", which the first columns of a dense page settle.
//! [`RulerWindow::two_match`] therefore reads the page's edges from the left
//! and stops at the second such ruler; the whole list is built only for a
//! window whose rulers are used.

use super::*;
use std::cell::OnceCell;

/// Largest edge position the left-to-right reading is used for. Below it,
/// rounding is far smaller than any tolerance, so cluster means ascend and a
/// ruler read later can never lie left of one read before. No page gets near
/// it; a file with broken coordinates takes the full list instead.
const MAX_ORDERED_EDGE_PT: f64 = 1e7;
/// Smallest tolerance for the same guarantee (the scan never goes below
/// [`TOL_MIN_PT`]).
const MIN_ORDERED_TOL_PT: f64 = 0.1;

/// All word starts and ends of the scan, in ascending order.
struct PageEdges {
    starts: EdgeReader,
    ends: EdgeReader,
    /// Built by the first window of [`MIN_MEMO_ROWS`] rows.
    memo: OnceCell<SpotMemo>,
}

/// The rows of one scan, with the facts every window over them shares.
pub(super) struct RowIndex<'a> {
    info: &'a [RowInfo],
    rows: Vec<RowFacts<'a>>,
    tol: f64,
    /// Built by the first window that needs it; `None` inside when the edges
    /// do not allow reading left to right.
    edges: OnceCell<Option<PageEdges>>,
}

impl<'a> RowIndex<'a> {
    pub(super) fn new(info: &'a [RowInfo], tol: f64) -> Self {
        RowIndex { info, rows: info.iter().map(RowFacts::new).collect(), tol, edges: OnceCell::new() }
    }

    pub(super) fn row(&self, ri: usize) -> &RowFacts<'a> {
        &self.rows[ri]
    }

    /// The window of rows `lo..=hi`, `lo < hi`.
    pub(super) fn window(&self, lo: usize, hi: usize, min_gutter: f64, wide_ok: bool) -> RulerWindow<'_> {
        RulerWindow { index: self, lo, hi, min_gutter, wide_ok, col_starts: OnceCell::new(), rulers: OnceCell::new() }
    }

    fn edges(&self) -> Option<&PageEdges> {
        let build = || {
            let sorted = |edges: fn(&RowInfo) -> &[f64]| {
                let mut points = edge_points(self.info, 0, self.info.len().saturating_sub(1), edges);
                if !points.iter().all(|p| p.0.abs() <= MAX_ORDERED_EDGE_PT) {
                    return None;
                }
                sort_points(&mut points);
                Some(EdgeReader::new(points, self.info.len(), self.tol))
            };
            if self.tol < MIN_ORDERED_TOL_PT {
                return None;
            }
            Some(PageEdges { starts: sorted(|r| &r.starts)?, ends: sorted(|r| &r.ends)?, memo: OnceCell::new() })
        };
        self.edges.get_or_init(build).as_ref()
    }

    /// The row answers kept for long windows; none for edges that cannot be
    /// put in order.
    fn memo(&self) -> Option<&SpotMemo> {
        let PageEdges { starts, ends, memo } = self.edges()?;
        Some(memo.get_or_init(|| SpotMemo::new(self.info, starts.positions().collect(), ends.positions().collect(), self.tol)))
    }
}

/// The `(x, row)` points of one kind of edge in rows `lo..=hi`, row by row.
fn edge_points(info: &[RowInfo], lo: usize, hi: usize, edges: fn(&RowInfo) -> &[f64]) -> Vec<(f64, usize)> {
    let rows = info.iter().enumerate().take(hi + 1).skip(lo);
    rows.flat_map(|(ri, row)| edges(row).iter().map(move |&x| (x, ri))).collect()
}

/// Of ascending positions, those at least `min_gutter` right of the last one
/// kept: near-duplicates collapse onto the leftmost of each group.
fn spaced(xs: impl Iterator<Item = f64>, min_gutter: f64) -> impl Iterator<Item = f64> {
    let mut last: Option<f64> = None;
    xs.filter(move |&x| {
        let keep = !last.is_some_and(|prev| x - prev < min_gutter);
        if keep {
            last = Some(x);
        }
        keep
    })
}

/// [`spaced`] for positions whose order is not known.
fn sorted_spaced(xs: impl Iterator<Item = f64>, min_gutter: f64) -> Vec<f64> {
    let mut xs: Vec<f64> = xs.collect();
    sort_rulers(&mut xs);
    spaced(xs.into_iter(), min_gutter).collect()
}

fn sort_rulers(rulers: &mut [f64]) {
    rulers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
}

/// Rows `lo..=hi` of a scan; see [`table_rulers`] for what makes a ruler.
/// With `wide_ok` false, a word crossing a candidate start ruler always vetoes
/// it (the original, geometrically strict behaviour); when true, a wide
/// merged/spanning cell that begins at a real column and covers another one is
/// tolerated (see [`RowFacts::straddles_wide_ok`]).
pub(super) struct RulerWindow<'i> {
    index: &'i RowIndex<'i>,
    lo: usize,
    hi: usize,
    min_gutter: f64,
    wide_ok: bool,
    col_starts: OnceCell<Vec<f64>>,
    rulers: OnceCell<Vec<f64>>,
}

impl<'i> RulerWindow<'i> {
    pub(super) fn min_gutter(&self) -> f64 {
        self.min_gutter
    }

    /// The positions two rows share among one kind of edge, left to right.
    fn shared_edges(&self, read: fn(&PageEdges) -> &EdgeReader, edges: fn(&RowInfo) -> &[f64]) -> Vec<f64> {
        match self.index.edges() {
            Some(page) => read(page).shared_means(self.lo, self.hi).collect(),
            None => cluster_positions(edge_points(self.index.info, self.lo, self.hi, edges), self.index.tol),
        }
    }

    /// Start positions shared by two rows: the candidates of the start pass,
    /// and what tells a merged cell from an ordinary one.
    fn col_starts(&self) -> &[f64] {
        self.col_starts.get_or_init(|| self.shared_edges(|page| &page.starts, |row| &row.starts))
    }

    /// The first row from `lo` down that says yes to `ask` about `x`, and how
    /// many do, counted up to `wanted` (one or two).
    fn yes_rows(&self, lo: usize, ask: Ask, wanted: usize, x: f64) -> Option<(usize, usize)> {
        let (hi, tol, min_gutter) = (self.hi, self.index.tol, self.min_gutter);
        if hi - self.lo >= MIN_MEMO_ROWS {
            if let Some(memo) = self.index.memo() {
                return memo.yes_rows(&self.index.rows, (lo, hi), (ask, wanted), (x, min_gutter));
            }
        }
        let mut yes = (lo..=hi).filter(|&ri| self.index.row(ri).answer(ask, x, tol, min_gutter));
        yes.next().map(|first| (first, 1 + yes.take(wanted - 1).count()))
    }

    /// Do `wanted` (one or two) of the window's rows say yes to `ask` about `x`?
    fn rows_say(&self, ask: Ask, wanted: usize, x: f64) -> bool {
        self.yes_rows(self.lo, ask, wanted, x).is_some_and(|(_, count)| count == wanted)
    }

    fn strong_support(&self, x: f64) -> bool {
        self.rows_say(Ask::Matches, if self.hi - self.lo < 2 { 1 } else { 2 }, x)
    }

    /// Straddle veto with isolated-cell tolerance: a cell that merely contains
    /// `x` is tolerated only in the table's header row (row 0 of the window),
    /// where a wide header label ("Dossard" 74..119) legitimately sits over a
    /// narrower numeric column (bibs 90..108 in 12ac87e6). In data or trailing
    /// rows, a crossing word indicates an interior word, not a column boundary.
    fn no_straddle(&self, x: f64) -> bool {
        let (tol, min_gutter) = (self.index.tol, self.min_gutter);
        // Below the header any crossing vetoes, whatever else it spans.
        if self.yes_rows(self.lo + 1, Ask::Straddled, 1, x).is_some() {
            return false;
        }
        match self.index.row(self.lo).straddle(x, tol, min_gutter, |w| spans_two(w, self.col_starts(), tol)) {
            Straddle::None => true,
            Straddle::Contained => self.strong_support(x),
            Straddle::Spanning | Straddle::Veto => false,
        }
    }

    /// Does a row veto `x` even with merged cells tolerated? A row without a
    /// word as wide as a merged cell across `x` needs no look at the columns.
    fn straddled_wide_ok(&self, x: f64) -> bool {
        let vetoes = |ri: usize| self.index.row(ri).straddles_wide_ok(x, self.index.tol, self.min_gutter, || self.col_starts());
        if self.hi - self.lo < MIN_MEMO_ROWS {
            return (self.lo..=self.hi).any(vetoes);
        }
        self.rows_say(Ask::NarrowCrossing, 1, x)
            || self.yes_rows(self.lo, Ask::WideCrossing, 1, x).is_some_and(|(first, _)| (first..=self.hi).any(vetoes))
    }

    /// The straddle veto of the start and centre passes.
    fn may_start_column(&self, x: f64) -> bool {
        if self.wide_ok {
            !self.straddled_wide_ok(x)
        } else {
            self.no_straddle(x)
        }
    }

    /// Drop "rulers" that are actually interior word-starts of one cell.
    /// Start-derived candidates use the relaxed test (a wide merged cell may
    /// legitimately cover them).
    fn is_start_ruler(&self, x: f64) -> bool {
        self.may_start_column(x)
            // A column start must be a separate cell in at least one row; a
            // position that only ever falls between the second and later words
            // of a tight cell (an ordinary word space) is an interior
            // word-start, not a boundary. See `start_is_separate_cell`.
            && self.rows_say(Ask::StartIsSeparateCell, 1, x)
    }

    /// An end-derived ruler is a value column's own *right edge*: any word
    /// crossing it is a fragmentation signal, so the strict test applies even
    /// when wide merged cells are tolerated.
    ///
    /// The end pass exists for a *right-aligned value column*
    /// whose values are their own cells. A left-aligned text
    /// column whose two longest cells merely share a rendered
    /// width — the target fixture's "Gesamtbetrag der
    /// Zuschläge" / "…Abschläge" — ends on the same x with no
    /// cell boundary there: each is one contiguous multi-word
    /// label anchored at that column's own start ruler. Reading
    /// their shared right edge as a new column boundary splits
    /// the label column and strands the unit "EUR" in a phantom
    /// middle column, which the totals-row consolidator then
    /// folds into a bogus multi-row span. Require at least two
    /// rows where the word ending on x is itself a separate cell
    /// (the row's first word, or preceded by a column gutter), so
    /// a shared text right-edge cannot invent a column.
    fn is_end_ruler(&self, x: f64) -> bool {
        self.no_straddle(x) && self.rows_say(Ask::EndIsSeparateCell, 2, x)
    }

    /// Does one of `rulers` already stand for the column edge `e`?
    ///
    /// Start-aligned boundaries are the primary column signal, so never let an
    /// end-derived ruler displace a start-derived one. An end cluster is only a
    /// word's right edge; if it sits a few points to the left of the next
    /// column's start (a normal narrow gutter), the old x-order dedup dropped
    /// the *start* in favour of the *end* (`|start - end| < min_gutter`), which
    /// silently deleted the whole next column. That only became visible once
    /// `Span.advance` was measured correctly: with the old 1-em advances every
    /// end sat at `start + 10pt`, safely clear of the following start. Keeping
    /// starts first and only *adding* end-derived rulers that are at least
    /// `min_gutter` away preserves the right-aligned-column support that the
    /// end pass exists for.
    fn is_redundant_end(&self, e: f64, rulers: &[f64]) -> bool {
        rulers.iter().any(|&r| (e - r).abs() <= self.index.tol || (r < e && e - r < self.min_gutter))
    }

    /// The window's rulers, left to right.
    pub(super) fn rulers(&self) -> &[f64] {
        self.rulers.get_or_init(|| self.all_rulers())
    }

    fn all_rulers(&self) -> Vec<f64> {
        let (tol, min_gutter) = (self.index.tol, self.min_gutter);
        let start_rulers = sorted_spaced(self.col_starts().iter().copied().filter(|&x| self.is_start_ruler(x)), min_gutter);
        let end_candidates = self.shared_edges(|page| &page.ends, |row| &row.ends);
        let end_rulers = sorted_spaced(end_candidates.into_iter().filter(|&x| self.is_end_ruler(x)), min_gutter);

        let window_rows: Vec<usize> = (self.lo..=self.hi).collect();
        let centers = center_rulers(self.index.info, &window_rows, tol, min_gutter, &start_rulers, &end_rulers);
        let mut merged = start_rulers;
        for e in end_rulers {
            if !self.is_redundant_end(e, &merged) {
                merged.push(e);
            }
        }
        for c in centers {
            // A centre candidate is only as good as its weakest row: a word that
            // spans the centre in *any* window row — e.g. a long label whose two
            // word-spans happen to fall either side of the candidate — means the x
            // is interior to a cell, not a column boundary. Start/end candidates
            // already pass this veto above; centre candidates must too, or the
            // recovered centre ruler fragments that row's label column.
            if merged.iter().all(|&r| (c - r).abs() >= min_gutter) && self.may_start_column(c) {
                merged.push(c);
            }
        }
        sort_rulers(&mut merged);
        merged
    }

    /// How many of the window's rulers row `probe` populates.
    pub(super) fn matches(&self, probe: usize, match_tol: f64) -> usize {
        let row = self.index.row(probe);
        self.rulers().iter().filter(|&&r| row.matches_ruler(r, match_tol)).count()
    }

    /// Does row `probe` populate at least two of the window's rulers?
    pub(super) fn two_match(&self, probe: usize, match_tol: f64) -> bool {
        let row = self.index.row(probe);
        self.two_rulers_where(|r| row.matches_ruler(r, match_tol))
    }

    /// Has the window at least two rulers?
    pub(super) fn has_two(&self) -> bool {
        self.two_rulers_where(|_| true)
    }

    /// Do at least two of the window's rulers satisfy `wanted`?
    fn two_rulers_where(&self, wanted: impl Fn(f64) -> bool) -> bool {
        (self.rulers.get().is_none() && self.finds_two(&wanted))
            || self.rulers().iter().filter(|&&r| wanted(r)).take(2).count() == 2
    }

    /// Read the start and end candidates left to right and keep rulers as
    /// [`Self::all_rulers`] does, until two satisfy `wanted`. A start ruler
    /// always stays; an end ruler stays unless a ruler up to `tol` right of it
    /// stands for it, so it is judged after the starts up to that point. False
    /// means "not found here": the centre pass may still add one.
    fn finds_two(&self, wanted: impl Fn(f64) -> bool) -> bool {
        let Some(edges) = self.index.edges() else { return false };
        let tol = self.index.tol;
        let mut starts = edges.starts.shared_means(self.lo, self.hi).peekable();
        let mut ends = edges.ends.shared_means(self.lo, self.hi).peekable();
        let far = |last: Option<f64>, x: f64| !last.is_some_and(|prev| x - prev < self.min_gutter);
        let (mut last_start, mut last_end) = (None, None);
        let mut kept: Vec<f64> = Vec::new();
        let mut found = 0usize;
        loop {
            let next_end = ends.peek().copied();
            let ruler = if let Some(s) = starts.next_if(|&s| next_end.is_none_or(|e| s - e <= tol)) {
                let stays = far(last_start, s) && self.is_start_ruler(s);
                if stays {
                    last_start = Some(s);
                }
                stays.then_some(s)
            } else if let Some(e) = ends.next() {
                let stays = far(last_end, e) && self.is_end_ruler(e);
                if stays {
                    last_end = Some(e);
                }
                (stays && !self.is_redundant_end(e, &kept)).then_some(e)
            } else {
                return false;
            };
            if let Some(r) = ruler {
                kept.push(r);
                found += usize::from(wanted(r));
                if found == 2 {
                    return true;
                }
            }
        }
    }
}
