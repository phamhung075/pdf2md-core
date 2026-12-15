// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The clusters of one kind of word edge, read once while a window grows.
//!
//! [`clusters`] reads a window's edges from the left. The next window of the
//! same first row has one row more, and most of its clusters are the old ones
//! or the old ones with one edge added at their end. [`EdgeReader`] keeps the
//! clusters read so far and reads again only those a new edge falls into. The
//! sums are added up in the same order, so the means are the same to the bit.

use super::*;
use std::cell::RefCell;
use std::ops::Range;

/// The running mean of a cluster never leaves the cluster, apart from rounding
/// far below this part of the tolerance. Edges this much closer than the
/// tolerance are therefore always joined, and edges this much further never.
const MEAN_SLACK: f64 = 1.0 / 16.0;

/// One cluster of a window; `first` and `last` are places in the page's order.
#[derive(Clone, Copy)]
struct Run {
    first: usize,
    last: usize,
    sum: f64,
    len: usize,
    first_row: usize,
    shared: bool,
    /// An edge was added between others, so `sum` was not added up in order.
    stale: bool,
}

impl Run {
    fn mean(&self) -> f64 {
        self.sum / self.len as f64
    }

    fn holds(&self, x: f64, tol: f64) -> bool {
        work::step();
        (x - self.mean()).abs() <= tol
    }

    fn with(self, place: usize, (x, row): (f64, usize)) -> Run {
        let shared = self.shared || row != self.first_row;
        let stale = self.stale || place < self.last;
        Run { last: self.last.max(place), sum: self.sum + x, len: self.len + 1, shared, stale, ..self }
    }
}

/// The clusters of rows `lo..=hi` whose edges lie before place `read`. The
/// edge at `read` did not join the last of them.
#[derive(Default)]
struct Reading {
    lo: usize,
    hi: usize,
    runs: Vec<Run>,
    read: usize,
}

/// All word starts, or all word ends, of a scan.
pub(super) struct EdgeReader {
    /// Ascending `(x, row)` points.
    points: Vec<(f64, usize)>,
    /// The places of each row's edges in `points`, ascending, row after row;
    /// `row_from[ri]` is where row `ri` begins.
    places: Vec<usize>,
    row_from: Vec<usize>,
    tol: f64,
    reading: RefCell<Reading>,
}

impl EdgeReader {
    /// `points` in [`sort_points`] order, from `rows` rows.
    pub(super) fn new(points: Vec<(f64, usize)>, rows: usize, tol: f64) -> Self {
        let mut row_from = vec![0usize; rows + 1];
        points.iter().for_each(|&(_, ri)| row_from[ri + 1] += 1);
        for ri in 0..rows {
            row_from[ri + 1] += row_from[ri];
        }
        let mut free = row_from.clone();
        let mut places = vec![0usize; points.len()];
        for (place, &(_, ri)) in points.iter().enumerate() {
            places[free[ri]] = place;
            free[ri] += 1;
        }
        EdgeReader { points, places, row_from, tol, reading: RefCell::default() }
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = f64> + '_ {
        self.points.iter().map(|p| p.0)
    }

    /// The means of the clusters of rows `lo..=hi` that two rows share, left
    /// to right. Nothing is read past the first edge of the next cluster.
    pub(super) fn shared_means(&self, lo: usize, hi: usize) -> impl Iterator<Item = f64> + '_ {
        let mut next = 0usize;
        std::iter::from_fn(move || {
            let mut reading = self.reading.borrow_mut();
            self.open(&mut reading, lo, hi);
            loop {
                let run = self.run(&mut reading, next)?;
                next += 1;
                if run.shared {
                    return Some(run.mean());
                }
            }
        })
    }

    /// Turn `reading` to rows `lo..=hi`.
    fn open(&self, reading: &mut Reading, lo: usize, hi: usize) {
        if lo != reading.lo || hi < reading.hi {
            reading.runs.clear();
            (reading.lo, reading.hi, reading.read) = (lo, hi, 0);
        }
        while reading.hi < hi {
            reading.hi += 1;
            for &place in &self.places[self.row_from[reading.hi]..self.row_from[reading.hi + 1]] {
                if place >= reading.read {
                    break;
                }
                self.insert(reading, place);
            }
        }
    }

    fn run(&self, reading: &mut Reading, i: usize) -> Option<Run> {
        while reading.runs.len() <= i {
            let rows = reading.lo..reading.hi + 1;
            let read = self.read_run(reading.read, |_, row| rows.contains(&row));
            reading.read = read.map_or(self.points.len(), |(_, next)| next);
            reading.runs.push(read?.0);
        }
        self.add_up(reading, i);
        Some(reading.runs[i])
    }

    /// Bring the sum of cluster `i` up to date. While the edges of the last row
    /// are being added, the ones still missing lie right of the cluster.
    fn add_up(&self, reading: &mut Reading, i: usize) {
        let (lo, hi, run) = (reading.lo, reading.hi, &mut reading.runs[i]);
        if !run.stale {
            return;
        }
        let members = &self.points[run.first + 1..=run.last];
        // Adding zero for the other rows' edges is quicker than skipping them.
        let add = |sum: f64, &(x, row): &(f64, usize)| {
            work::step();
            sum + if lo <= row && row <= hi { x } else { 0.0 }
        };
        run.sum = members.iter().fold(self.points[run.first].0, add);
        run.stale = false;
    }

    /// The cluster beginning at the first edge from `place` on that `counts`,
    /// and the place of the first edge after it.
    fn read_run(&self, place: usize, counts: impl Fn(usize, usize) -> bool) -> Option<(Run, usize)> {
        let counted = |from: usize| (from..self.points.len()).find(|&p| counts(p, self.points[p].1));
        let first = counted(place)?;
        let (x, row) = self.points[first];
        let mut run = Run { first, last: first, sum: x, len: 1, first_row: row, shared: false, stale: false };
        work::step();
        while let Some(next) = counted(run.last + 1) {
            if !run.holds(self.points[next].0, self.tol) {
                return Some((run, next));
            }
            run = run.with(next, self.points[next]);
        }
        Some((run, self.points.len()))
    }

    /// Add the edge at `place`, of the reading's last row, whose edges are
    /// added from the left.
    fn insert(&self, reading: &mut Reading, place: usize) {
        let runs = &mut reading.runs;
        let after = runs.partition_point(|run| run.first <= place);
        let Some(i) = after.checked_sub(1) else { return self.read_again(reading, 0, place, place) };
        let x = |place: usize| self.points[place].0;
        let next = runs.get(after).map_or(reading.read, |next| next.first);
        let last = place.max(runs[i].last);
        if x(last) - x(runs[i].first) <= (1.0 - MEAN_SLACK) * self.tol
            && (next == self.points.len() || x(next) - x(last) > (1.0 + MEAN_SLACK) * self.tol)
        {
            runs[i] = runs[i].with(place, self.points[place]);
            return;
        }
        self.add_up(reading, i);
        let runs = &mut reading.runs;
        let run = runs[i];
        if place < run.last {
            return self.read_again(reading, i, run.first, place);
        }
        if !run.holds(self.points[place].0, self.tol) {
            return self.read_again(reading, after, place, place);
        }
        // The edge joins at the end. That moves the mean to the right, where
        // the next cluster's first edge may now be near enough.
        let run = run.with(place, self.points[place]);
        if self.points.get(next).is_some_and(|&(x, _)| run.holds(x, self.tol)) {
            return self.read_again(reading, i, run.first, place);
        }
        runs[i] = run;
    }

    /// Read clusters from place `from` on, in place of `runs[at..]`, until one
    /// ends where an old one begins: from there on nothing changes. Edges of
    /// the last row right of the one just `added` do not count yet.
    fn read_again(&self, reading: &mut Reading, at: usize, mut from: usize, added: usize) {
        let (rows, last_row) = (reading.lo..reading.hi + 1, reading.hi);
        let counts = |place: usize, row: usize| rows.contains(&row) && (row != last_row || place <= added);
        let mut replaced: Range<usize> = at..at;
        let mut fresh = Vec::new();
        while let Some((run, next)) = self.read_run(from, counts) {
            fresh.push(run);
            while reading.runs.get(replaced.end).is_some_and(|old| old.first < next) {
                replaced.end += 1;
            }
            match reading.runs.get(replaced.end) {
                Some(old) if old.first == next => break,
                None if next >= reading.read => {
                    reading.read = next;
                    break;
                }
                _ => from = next,
            }
        }
        reading.runs.splice(replaced, fresh);
    }
}
