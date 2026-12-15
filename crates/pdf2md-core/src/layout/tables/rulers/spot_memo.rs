// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Row answers kept from one window to the next.
//!
//! A long table is tried from each of its rows and grown one row at a time,
//! so the same rows are asked about the same ruler by window after window.
//! The ruler is a cluster mean and moves a little with each row added, but a
//! row only compares it with word edges and centres. Two positions with the
//! same edges and centres within, left and right of the tolerance (one *spot*)
//! get the same answer from every row.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// Windows of fewer rows ask their rows directly: finding the spot costs about
/// as much as asking this many.
pub(super) const MIN_MEMO_ROWS: usize = 12;

/// Where a position lies among the page's word starts, ends and centres: how
/// many of each lie before every comparison a row makes.
type Spot = [u32; 8];

/// A question about a row and a position whose answer is kept.
#[derive(Clone, Copy)]
pub(super) enum Ask {
    /// Is the position straddled at all ([`RowFacts::straddle`])?
    Straddled,
    /// Does a word too narrow for a merged cell run across it?
    NarrowCrossing,
    /// Does a word as wide as a merged cell run across it?
    WideCrossing,
    StartIsSeparateCell,
    EndIsSeparateCell,
    Matches,
}

/// The search for the next row that says yes, going down the page: rows
/// `from..upto` say no, and row `upto` says yes if `hit`.
#[derive(Clone, Copy, Default)]
struct Search {
    from: u32,
    upto: u32,
    hit: bool,
}

impl Search {
    /// The first row of `lo..=hi` that says yes. Windows open further and
    /// further down, so a row is asked again only when the search turns back.
    fn first(&mut self, lo: usize, hi: usize, says_yes: impl Fn(usize) -> bool) -> Option<usize> {
        let (lo, hi) = (lo as u32, hi as u32);
        if lo < self.from || lo > self.upto {
            *self = Search { from: lo, upto: lo, hit: false };
        }
        while !self.hit && self.upto <= hi {
            if says_yes(self.upto as usize) {
                self.hit = true;
            } else {
                self.upto += 1;
            }
        }
        (self.hit && self.upto <= hi).then_some(self.upto as usize)
    }
}

/// For each question the searches for the first and for the second row.
type Searches = [[Search; 2]; 6];

/// The spots asked about so far with one gutter, left to right.
#[derive(Default)]
struct KnownSpots {
    /// The leftmost and rightmost position asked about in each spot, and where
    /// `kept` has the spot.
    spans: Vec<(f64, f64, usize)>,
    kept: Vec<(Spot, Searches)>,
}

impl KnownSpots {
    /// The searches of the spot `x` is in. Counts never decrease from left to
    /// right, so everything between two positions of a spot is in it too.
    fn searches(&mut self, x: f64, spot: impl FnOnce() -> Spot) -> &mut Searches {
        let i = self.spans.partition_point(|&(_, right, _)| right < x);
        let at = match self.spans.get(i) {
            Some(&(left, _, at)) if left <= x => at,
            _ => self.place(i, x, spot()),
        };
        &mut self.kept[at].1
    }

    /// Note that `x`, between the spans `i - 1` and `i`, is in `spot`.
    fn place(&mut self, i: usize, x: f64, spot: Spot) -> usize {
        if let Some((left, _, at)) = self.spans.get_mut(i).filter(|span| self.kept[span.2].0 == spot) {
            *left = x;
            return *at;
        }
        if let Some((_, right, at)) = i.checked_sub(1).map(|i| &mut self.spans[i]).filter(|span| self.kept[span.2].0 == spot) {
            *right = x;
            return *at;
        }
        let at = self.kept.len();
        self.spans.insert(i, (x, x, at));
        self.kept.push((spot, Searches::default()));
        at
    }
}

/// The answers kept for one scan. All positions are finite.
pub(super) struct SpotMemo {
    /// Distinct positions, ascending.
    starts: Vec<f64>,
    ends: Vec<f64>,
    centres: Vec<f64>,
    tol: f64,
    /// By the bits of the gutter asked with.
    known: RefCell<HashMap<u64, KnownSpots>>,
}

impl SpotMemo {
    /// `starts` and `ends` are all word starts and ends, ascending.
    pub(super) fn new(info: &[RowInfo], mut starts: Vec<f64>, mut ends: Vec<f64>, tol: f64) -> Self {
        let mut centres: Vec<f64> = info.iter().flat_map(|row| row.words.iter().map(|w| 0.5 * (w.x0 + w.x1))).collect();
        centres.sort_by(f64::total_cmp);
        for xs in [&mut starts, &mut ends, &mut centres] {
            xs.dedup();
        }
        SpotMemo { starts, ends, centres, tol, known: RefCell::default() }
    }

    /// The comparisons are the ones [`RowFacts`] makes, down to the rounding:
    /// each holds for a leading part of the ascending edges, so equal counts
    /// mean equal answers for every word.
    fn spot(&self, x: f64) -> Spot {
        work::step();
        let tol = self.tol;
        let before = |edges: &[f64], test: &dyn Fn(f64) -> bool| edges.partition_point(|&e| test(e)) as u32;
        let left_of_near = |e: f64| e - x < -tol;
        let up_to_near = |e: f64| e - x <= tol;
        [
            before(&self.starts, &|e| e < x - tol),
            before(&self.ends, &|e| e <= x + tol),
            before(&self.starts, &left_of_near),
            before(&self.starts, &up_to_near),
            before(&self.ends, &left_of_near),
            before(&self.ends, &up_to_near),
            before(&self.centres, &left_of_near),
            before(&self.centres, &up_to_near),
        ]
    }

    /// Up to `wanted` (one or two) rows of `lo..=hi` that say yes, as the
    /// first of them and their number.
    pub(super) fn yes_rows(
        &self,
        rows: &[RowFacts],
        (lo, hi): (usize, usize),
        (ask, wanted): (Ask, usize),
        (x, min_gutter): (f64, f64),
    ) -> Option<(usize, usize)> {
        work::step();
        let mut known = self.known.borrow_mut();
        let searches = known.entry(min_gutter.to_bits()).or_default().searches(x, || self.spot(x));
        let [first, second] = &mut searches[ask as usize];
        let says_yes = |ri: usize| rows[ri].answer(ask, x, self.tol, min_gutter);
        let row = first.first(lo, hi, says_yes)?;
        let more = wanted > 1 && second.first(row + 1, hi, says_yes).is_some();
        Some((row, 1 + usize::from(more)))
    }
}
