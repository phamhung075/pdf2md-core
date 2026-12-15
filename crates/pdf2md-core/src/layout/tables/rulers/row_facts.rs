// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What one row of a ruler scan says about a candidate ruler.
//!
//! A scan asks the same questions of the same rows for many candidates: does a
//! word cross `x`, which word starts or ends on `x`, is the row one flowing
//! sentence. Words of a line nearly always run left to right, so the words
//! that can answer are found by bisection instead of by walking the row. A row
//! whose edges are out of order is walked, with the same tests.

use super::*;

/// How a row's words relate to a candidate ruler `x` — see
/// [`RowFacts::straddle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Straddle {
    /// No word crosses `x`.
    None,
    /// Only isolated single-cell words cross `x`, and each merely *contains*
    /// this one ruler (it does not span a second candidate). The cell is that
    /// column's own content, however wide, so it is not a fragmentation signal.
    Contained,
    /// Only isolated single-cell words cross `x`, but at least one spans two or
    /// more candidate rulers — a merged/spanning cell that does threaten to
    /// fragment the grid.
    Spanning,
    /// At least one crossing word is an interior token of a multi-word cell:
    /// the ruler is an interior word position, not a column boundary.
    Veto,
}

/// Does word `w` run across `x`, starting and ending more than `tol` from it?
fn crosses(w: &WordTok, x: f64, tol: f64) -> bool {
    w.x0 < x - tol && w.x1 > x + tol
}

/// Is `w` wide enough to be a merged cell over several columns?
fn is_wide(w: &WordTok, min_gutter: f64) -> bool {
    (w.x1 - w.x0) > 4.0 * min_gutter
}

/// Does `w` cross at least two of `rulers`?
pub(super) fn spans_two(w: &WordTok, rulers: &[f64], tol: f64) -> bool {
    rulers.iter().filter(|&&r| crosses(w, r, tol)).take(2).count() == 2
}

/// The first of `len` positions within `tol` of `x`. `sorted` tells that `at`
/// never decreases; subtracting `x` keeps that order in floating point too.
fn first_near(len: usize, sorted: bool, at: impl Fn(usize) -> f64, x: f64, tol: f64) -> Option<usize> {
    let near = |i: &usize| (at(*i) - x).abs() <= tol;
    if !sorted {
        return (0..len).find(near);
    }
    let (mut lo, mut hi) = (0usize, len);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if at(mid) - x < -tol {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(lo).filter(|&i| i < len && near(&i))
}

/// Is a value of the ascending `sorted` list within `tol` of `x`?
pub(super) fn sorted_has_near(sorted: &[f64], x: f64, tol: f64) -> bool {
    first_near(sorted.len(), true, |i| sorted[i], x, tol).is_some()
}

/// A row and the two facts about it that hold for every candidate ruler.
pub(super) struct RowFacts<'a> {
    row: &'a RowInfo,
    /// Word starts, word ends, `starts` and `ends` never decrease.
    sorted: bool,
    /// Widest gap between two consecutive words.
    widest_gap: f64,
}

impl<'a> RowFacts<'a> {
    pub(super) fn new(row: &'a RowInfo) -> Self {
        let ascending = |v: &[f64]| v.windows(2).all(|p| p[0] <= p[1]);
        let sorted = row.words.windows(2).all(|p| p[0].x0 <= p[1].x0 && p[0].x1 <= p[1].x1)
            && ascending(&row.starts)
            && ascending(&row.ends);
        let widest_gap = row.words.windows(2).map(|p| p[1].x0 - p[0].x1).fold(f64::NEG_INFINITY, f64::max);
        RowFacts { row, sorted, widest_gap }
    }

    /// [`row_has_internal_gutter`] of this row.
    pub(super) fn has_internal_gutter(&self, min_gutter: f64) -> bool {
        self.widest_gap >= min_gutter
    }

    /// The words crossing `x`, left to right.
    fn crossing(&self, x: f64, tol: f64) -> impl Iterator<Item = (usize, &'a WordTok)> {
        let words = &self.row.words;
        let (from, to) = if self.sorted {
            (words.partition_point(|w| w.x1 <= x + tol), words.partition_point(|w| w.x0 < x - tol))
        } else {
            (0, words.len())
        };
        (from..to).map(move |i| (i, &words[i])).filter(move |(_, w)| crosses(w, x, tol))
    }

    /// Is word `i` its own cell and centred on `x`? It is then the very
    /// evidence for a centre-alignment ruler, and must not veto the ruler it
    /// defines.
    fn is_centred_cell(&self, i: usize, x: f64, tol: f64, min_gutter: f64) -> bool {
        let w = &self.row.words[i];
        (0.5 * (w.x0 + w.x1) - x).abs() <= tol && word_may_define_center(self.row, i, min_gutter)
    }

    /// Classify whether the row straddles ruler `x`; `spans` tells whether a
    /// word crosses two or more candidate rulers.
    ///
    /// A row with no column-like spacing of its own (see `row_has_internal_gutter`)
    /// is exempt: it is typically a wrapped continuation line of a multi-line
    /// description with no aligned cells of its own, so it cannot testify about
    /// where the table's real columns are — letting it veto rulers that every
    /// numeric row agrees on would silently drop the whole table to plain text.
    ///
    /// A word that is its own cell (separated from both neighbours by a column
    /// gutter: `word_may_define_center`) and merely *encompasses* `x` is that
    /// column's content, not a boundary straddle — the wide header "Dossard"
    /// drawn over the narrower bib values "263" must not delete the bib ruler.
    /// Only when such a cell genuinely spans multiple candidate rulers is it a
    /// fragmentation signal.
    pub(super) fn straddle(&self, x: f64, tol: f64, min_gutter: f64, spans: impl Fn(&WordTok) -> bool) -> Straddle {
        work::step();
        if !self.has_internal_gutter(min_gutter) {
            return Straddle::None;
        }
        let mut kind = Straddle::None;
        for (i, w) in self.crossing(x, tol) {
            if self.is_centred_cell(i, x, tol, min_gutter) {
                continue;
            }
            if !word_may_define_center(self.row, i, min_gutter) {
                return Straddle::Veto;
            }
            kind = kind.max(if spans(w) { Straddle::Spanning } else { Straddle::Contained });
        }
        kind
    }

    /// Whether the row straddles ruler `x` in a way that should veto `x` as a
    /// column boundary. An isolated cell that merely contains the ruler
    /// ([`Straddle::Contained`]) does not veto; one spanning several `rulers`,
    /// or an interior word of a multi-word cell, does.
    pub(super) fn straddles(&self, rulers: &[f64], x: f64, tol: f64, min_gutter: f64) -> bool {
        self.straddle(x, tol, min_gutter, |w| spans_two(w, rulers, tol)) >= Straddle::Spanning
    }

    /// The row's answer to one of the questions [`SpotMemo`] keeps.
    pub(super) fn answer(&self, ask: Ask, x: f64, tol: f64, min_gutter: f64) -> bool {
        match ask {
            Ask::Straddled => self.straddle(x, tol, min_gutter, |_| true) != Straddle::None,
            Ask::NarrowCrossing => self.has_crossing(x, tol, min_gutter, false),
            Ask::WideCrossing => self.has_crossing(x, tol, min_gutter, true),
            Ask::StartIsSeparateCell => self.start_is_separate_cell(x, tol, min_gutter),
            Ask::EndIsSeparateCell => self.end_is_separate_cell(x, tol, min_gutter),
            Ask::Matches => self.matches_ruler(x, tol),
        }
    }

    /// Does a word that [`RowFacts::straddles_wide_ok`] looks at run across `x`
    /// and is it as `wide` as a merged cell, or not?
    fn has_crossing(&self, x: f64, tol: f64, min_gutter: f64, wide: bool) -> bool {
        work::step();
        self.has_internal_gutter(min_gutter)
            && self.crossing(x, tol).any(|(i, w)| is_wide(w, min_gutter) == wide && !self.is_centred_cell(i, x, tol, min_gutter))
    }

    /// Like [`RowFacts::straddles`], but tolerating a *wide merged-cell* word on a
    /// continuation row. A word much wider than a normal column gutter, which
    /// begins at a genuine column position (present in `col_starts`, i.e. shared
    /// by at least two rows) and crosses the ruler comfortably inside its extent,
    /// is a merged/spanning cell whose content legitimately covers several
    /// columns; it must not veto a *start*-derived column boundary, because that
    /// would delete real columns. Every other crossing word — a narrow word, a
    /// word on a full header/data row, or a word that only grazes the ruler near
    /// its start — is still an interior word-start/end and vetoes. This only
    /// matters once run advances are measured correctly: with the old 1-em
    /// advances every word was ~10pt wide, so a wrapped continuation word never
    /// reached the next column and this distinction was invisible.
    pub(super) fn straddles_wide_ok<'c>(&self, x: f64, tol: f64, min_gutter: f64, col_starts: impl Fn() -> &'c [f64]) -> bool {
        work::step();
        if !self.has_internal_gutter(min_gutter) {
            return false;
        }
        self.crossing(x, tol).any(|(i, w)| {
            if self.is_centred_cell(i, x, tol, min_gutter) {
                return false;
            }
            let wide = is_wide(w, min_gutter);
            // The crossed ruler must sit comfortably *inside* the word, well clear
            // of both its start and its end. A ruler only a few points from the
            // word's start is an interior near-start (fragmentation); a merged
            // cell that continues a neighbouring column has the inner rulers deep
            // in its extent.
            let well_inside = (x - w.x0) > 2.0 * min_gutter && (w.x1 - x) > 2.0 * min_gutter;
            if !wide || !well_inside {
                return true;
            }
            // Only a continuation row — one carrying fewer words than there are
            // column starts — can plausibly hold a merged cell that overflows several
            // columns. A full header/data row (as many words as columns) that crosses
            // a boundary is a genuine fragmentation signal and keeps vetoing.
            let starts = col_starts();
            let row_is_continuation = self.row.words.len() < starts.len();
            let begins_at_column = starts.iter().any(|&s| (s - w.x0).abs() <= tol * 1.5);
            !(row_is_continuation && begins_at_column)
        })
    }

    /// Whether the word starting on `x` is a *separate cell* rather than
    /// an interior word of a multi-word cell. Only a word at the row's own start
    /// (index 0) or one separated from the preceding word by a column-like gutter
    /// can testify that `x` is a real column boundary; a word that is merely the
    /// second token of one cell ("20 Unit(s)") must not become one.
    pub(super) fn start_is_separate_cell(&self, x: f64, tol: f64, min_gutter: f64) -> bool {
        work::step();
        let words = &self.row.words;
        let Some(i) = first_near(words.len(), self.sorted, |i| words[i].x0, x, tol) else { return false };
        if i == 0 {
            return true;
        }
        let (prev, w) = (&words[i - 1], &words[i]);
        if w.x0 - prev.x1 >= min_gutter {
            return true;
        }
        // When the previous token carries a digit, the pair is either a
        // number+unit cell ("20 Unit(s)"), which must stay one cell, or a
        // tight rank/id followed by a name ("1 CAPIN"), which is a real
        // column boundary. Only a unit word keeps the pair together; any
        // other token after the digit starts a new column.
        if prev.text.chars().any(|c| c.is_ascii_digit()) {
            return !is_unit_like(&w.text);
        }
        // The token starts only an ordinary word space after the previous
        // one. Treat it as an interior word of the same cell (not a column
        // boundary) only when the two tokens form a *tight* pair — a
        // number+unit cell like "20 Unit(s)" (both tokens start within
        // ~2em). A distant label whose last word merely abuts the next
        // column is left as its own start.
        w.x0 - prev.x0 >= 2.0 * self.row.size.max(0.1)
    }

    /// Whether the word ending on `x` is a *separate value cell* rather
    /// than part of the row's leading (label) cell. The leading cell is the run of
    /// words from the row's start up to the first column-like gutter; a right edge
    /// inside that run is just the label column's ragged extent. Only a word at or
    /// after the first gutter — a standalone value, or the last token of a
    /// multi-word value such as "1 200,00 €" — can testify that `x` is a
    /// right-aligned column edge. A row that is one contiguous cell throughout has
    /// no separate value cell at all.
    pub(super) fn end_is_separate_cell(&self, x: f64, tol: f64, min_gutter: f64) -> bool {
        work::step();
        let words = &self.row.words;
        let Some(i) = first_near(words.len(), self.sorted, |i| words[i].x1, x, tol) else { return false };
        // The word must also *end* its cell: either it is the row's last
        // word, or the next word is separated by a column-like gutter.
        // Otherwise this right edge sits between two words of one cell
        // ("20 Unit(s)": the edge of "20" a word space before "Unit(s)"),
        // which must not become a column boundary.
        let runs_on = i + 1 < words.len() && words[i + 1].x0 - words[i].x1 < min_gutter;
        !runs_on && row_has_internal_gutter(&words[..=i], min_gutter)
    }

    /// Whether the row has a word aligned to ruler `r` — by its start (an
    /// ordinary left-aligned column), its end (a right-aligned numeric
    /// column) or its centre. Used wherever a row is checked for "does it actually
    /// populate this column", so seed/continuation validation accepts a right-aligned
    /// ruler on the same footing as a left-aligned one — checking only `starts`
    /// would reject every row of a financial table whose only reliable column
    /// signal is its aligned right edge.
    pub(super) fn matches_ruler(&self, r: f64, tol: f64) -> bool {
        work::step();
        let RowInfo { words, starts, ends, .. } = self.row;
        first_near(starts.len(), self.sorted, |i| starts[i], r, tol).is_some()
            || first_near(ends.len(), self.sorted, |i| ends[i], r, tol).is_some()
            || first_near(words.len(), self.sorted, |i| 0.5 * (words[i].x0 + words[i].x1), r, tol).is_some()
    }
}

/// Questions put to a row and edges read into clusters, counted in tests only:
/// a speed test on work done does not depend on the machine.
pub(super) mod work {
    #[cfg(test)]
    thread_local!(static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    #[inline(always)]
    pub(in crate::layout::tables::rulers) fn step() {
        #[cfg(test)]
        STEPS.with(|s| s.set(s.get() + 1));
    }

    /// The steps `run` takes on this thread.
    #[cfg(test)]
    pub(in crate::layout::tables::rulers) fn steps_of(run: impl FnOnce()) -> usize {
        STEPS.with(|s| s.set(0));
        run();
        STEPS.with(|s| s.get())
    }
}
