// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! [`RulerWindow`] against the plain [`reference`](super::reference) reading,
//! over pseudo-random rows with a fixed seed.

use super::reference::table_rulers_opts;
use super::*;

/// A xorshift generator: the same rows on every run.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    pub(super) fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub(super) fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

pub(super) fn row_of(words: Vec<WordTok>, size: f64) -> RowInfo {
    let sorted = |edge: fn(&WordTok) -> f64| {
        let mut xs: Vec<f64> = words.iter().map(edge).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        xs
    };
    let (starts, ends) = (sorted(|w| w.x0), sorted(|w| w.x1));
    RowInfo { words, starts, ends, size }
}

/// Rows of a grid with left, right and centre aligned columns, disturbed:
/// missing cells, jitter, unit words, wide cells over several columns,
/// overlapping words, words out of order, prose rows and empty rows.
fn rows(r: &mut Random) -> Vec<RowInfo> {
    let columns = 1 + r.below(7);
    let pitch = r.pick(&[9.0, 20.0, 34.5, 60.0]);
    let align: Vec<usize> = (0..columns).map(|_| r.below(3)).collect();
    let widths = r.pick(&[&[5.0][..], &[4.0, 8.0, 12.0], &[3.3, 17.1, 25.0, 40.0]]);
    let messy = r.one_in(2);
    let count = 2 + r.below(9);
    (0..count)
        .map(|_| {
            let size = r.pick(&[5.0, 8.0, 10.0, 10.0]);
            if r.one_in(12) {
                return row_of(Vec::new(), size);
            }
            if r.one_in(10) {
                let words = (0..6 + r.below(6)).map(|i| word(r, 30.0 + 14.0 * i as f64, 11.5));
                return row_of(words.collect(), size);
            }
            let mut words = Vec::new();
            for (c, align) in align.iter().enumerate() {
                if r.one_in(6) {
                    continue;
                }
                let mut width = r.pick(widths);
                if r.one_in(15) {
                    width += pitch * r.below(4) as f64;
                }
                let mut x = 30.0 + pitch * c as f64 - [0.0, width, 0.5 * width][*align];
                if messy && r.one_in(3) {
                    x += r.pick(&[-1.3, -0.6, -0.3, 0.3, 0.6, 1.3]);
                }
                words.push(word(r, x, width));
                if r.one_in(8) {
                    let gap = r.pick(&[0.0, 2.5, 6.0]);
                    words.push(word(r, x + width + gap, 6.0));
                }
            }
            if messy && r.one_in(4) && words.len() > 1 {
                let (a, b) = (r.below(words.len()), r.below(words.len()));
                words.swap(a, b);
            }
            row_of(words, size)
        })
        .collect()
}

pub(super) fn word(r: &mut Random, x0: f64, width: f64) -> WordTok {
    let text = r.pick(&["12", "7", "kg", "Unit(s)", "total", "a-b", "3,50"]);
    WordTok { text: text.to_string(), x0, x1: x0 + width }
}

/// Compare every window of `info` that starts at its first or second row.
fn compare(info: &[RowInfo], tol: f64, min_gutter: f64) -> usize {
    let bits = |xs: &[f64]| xs.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let mut found = 0;
    for wide_ok in [false, true] {
        let index = RowIndex::new(info, tol);
        for lo in 0..info.len().min(3) - 1 {
            for hi in lo + 1..info.len() {
                let expected = table_rulers_opts(info, tol, lo, hi, min_gutter, wide_ok);
                found += expected.len();
                let window = index.window(lo, hi, min_gutter, wide_ok);
                // Asked first, while the window has not built its list.
                let matching = |probe: usize, t: f64| {
                    expected.iter().filter(|&&x| RowFacts::new(&info[probe]).matches_ruler(x, t)).count()
                };
                for probe in [hi, info.len() - 1] {
                    let fresh = index.window(lo, hi, min_gutter, wide_ok);
                    assert_eq!(fresh.two_match(probe, tol * 1.5), matching(probe, tol * 1.5) >= 2, "two_match {info:?}");
                }
                assert_eq!(window.has_two(), expected.len() >= 2, "has_two {info:?}");
                assert_eq!(bits(window.rulers()), bits(&expected), "rows {lo}..={hi} wide_ok={wide_ok} tol={tol} {info:?}");
                assert_eq!(window.matches(hi, tol), matching(hi, tol));
            }
        }
    }
    found
}

#[test]
fn window_rulers_equal_the_plain_reading() {
    let mut r = Random(0x2545_F491_4F6C_DD1D);
    let mut found = 0;
    for _ in 0..6000 {
        let info = rows(&mut r);
        let tol = r.pick(&[0.5, 0.6, 1.2, 2.4]);
        let min_gutter = r.pick(&[6.0, 8.8, 11.0]);
        found += compare(&info, tol, min_gutter);
    }
    assert!(found > 100_000, "the rows hold too few rulers to compare: {found}");
}

/// Coordinates no page has: the list must not depend on reading left to right.
#[test]
fn window_rulers_equal_the_plain_reading_on_broken_coordinates() {
    let mut r = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..2000 {
        let mut info = rows(&mut r);
        if round % 4 == 3 {
            // Few enough points that the sort does not refuse an unordered one.
            info.truncate(2);
            info.iter_mut().for_each(|row| row.words.truncate(9));
        }
        for row in &mut info {
            for w in &mut row.words {
                let x = match round % 4 {
                    0 if r.one_in(4) => r.pick(&[f64::INFINITY, f64::NEG_INFINITY]),
                    3 if r.one_in(4) => f64::NAN,
                    1 => w.x0 * 1e16,
                    2 if r.one_in(4) => 1e300,
                    _ => w.x0,
                };
                w.x1 += x - w.x0;
                w.x0 = x;
            }
            *row = row_of(std::mem::take(&mut row.words), row.size);
        }
        compare(&info, if round % 5 == 0 { 0.0 } else { 0.6 }, 6.0);
    }
}
