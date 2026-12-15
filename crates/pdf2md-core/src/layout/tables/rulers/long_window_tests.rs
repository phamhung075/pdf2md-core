// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What long windows keep from one to the next ([`EdgeReader`], [`SpotMemo`])
//! against the plain [`reference`](super::reference) reading, over
//! pseudo-random pages with a fixed seed.

use super::reference::table_rulers_opts;
use super::reference_tests::{row_of, word, Random};
use super::*;

/// `count` rows of a grid in which a disturbance is rare enough for rulers to
/// hold over many rows. Positions repeat exactly, differ by rounding only, or
/// wander within and just beyond the tolerance.
fn long_page(r: &mut Random, count: usize) -> Vec<RowInfo> {
    let columns = 2 + r.below(4);
    let pitch = r.pick(&[18.0, 34.5, 60.0]);
    let align: Vec<usize> = (0..columns).map(|_| r.below(3)).collect();
    let wander = r.pick(&[&[0.0][..], &[0.0, 1e-13, -1e-13, 3e-13], &[0.0, 0.1, -0.1, 0.25], &[0.0, 0.55, -0.55, 0.61]]);
    let widths = r.pick(&[&[5.0][..], &[4.8, 9.6, 14.4], &[4.0, 4.4, 7.1, 9.3, 12.6]]);
    let rare = r.pick(&[15, 60, 400]);
    let row = |r: &mut Random| {
        let size = if r.one_in(rare) { 7.0 } else { 8.0 };
        if r.one_in(rare) {
            return row_of(Vec::new(), size);
        }
        let mut words = Vec::new();
        for (c, align) in align.iter().enumerate() {
            if r.one_in(rare) {
                continue;
            }
            let mut width = r.pick(widths);
            if r.one_in(rare) {
                width += pitch * (1 + r.below(3)) as f64;
            }
            let x = 30.0 + pitch * c as f64 - [0.0, width, 0.5 * width][*align] + r.pick(wander);
            words.push(word(r, x, width));
            if r.one_in(rare) {
                words.push(word(r, x + width + 2.5, 6.0));
            }
        }
        if r.one_in(rare) && words.len() > 1 {
            words.swap(0, 1);
        }
        row_of(words, size)
    };
    (0..count).map(|_| row(r)).collect()
}

fn bits(xs: &[f64]) -> Vec<u64> {
    xs.iter().map(|x| x.to_bits()).collect()
}

/// Windows in the order a scan opens them: down the page, each growing by a
/// row or two, now and then going back to a shorter one.
#[test]
fn long_windows_equal_the_plain_reading() {
    let mut r = Random(0x1234_5678_9ABC_DEF1);
    let (mut windows, mut with_two) = (0, 0);
    for _ in 0..60 {
        let count = 30 + r.below(50);
        let info = long_page(&mut r, count);
        let tol = r.pick(&[0.5, 0.6]);
        for wide_ok in [false, true] {
            let index = RowIndex::new(&info, tol);
            let mut lo = 0;
            while lo + 2 < info.len() {
                let min_gutter = r.pick(&[6.0, 8.8]);
                let mut hi = lo + 1;
                while hi < info.len() {
                    let expected = table_rulers_opts(&info, tol, lo, hi, min_gutter, wide_ok);
                    let probe = RowFacts::new(&info[hi]);
                    let matching = expected.iter().filter(|&&x| probe.matches_ruler(x, tol * 1.5)).count();
                    let window = index.window(lo, hi, min_gutter, wide_ok);
                    assert_eq!(window.two_match(hi, tol * 1.5), matching >= 2, "rows {lo}..={hi} {info:?}");
                    if r.one_in(3) {
                        assert_eq!(bits(window.rulers()), bits(&expected), "rows {lo}..={hi} wide_ok={wide_ok} {info:?}");
                    }
                    windows += 1;
                    with_two += usize::from(matching >= 2);
                    hi = if hi > lo + 4 && r.one_in(12) { hi - r.below(3) } else { hi + 1 + r.below(2) };
                }
                lo += 1 + r.below(12);
            }
        }
    }
    assert!(windows > 10_000 && with_two * 5 > windows, "{with_two} of {windows} windows have two rulers");
}

/// The kept clusters, read to a random depth by each window, against reading
/// the window's edges afresh.
#[test]
fn kept_clusters_equal_fresh_ones() {
    let mut r = Random(0x0F1E_2D3C_4B5A_6978);
    for round in 0..1500 {
        let count = 5 + r.below(60);
        // Every other page is a smear of positions with no columns at all.
        let info: Vec<RowInfo> = if round % 2 == 0 {
            long_page(&mut r, count)
        } else {
            let span = r.pick(&[30, 300, 3000]);
            let smear = |r: &mut Random| {
                let x0 = 0.1 * r.below(span) as f64;
                word(r, x0, 5.0)
            };
            let row = |r: &mut Random| (0..r.below(6)).map(|_| smear(r)).collect();
            (0..count).map(|_| row_of(row(&mut r), 8.0)).collect()
        };
        let tol = r.pick(&[0.5, 0.6, 1.2]);
        let points = |lo: usize, hi: usize| -> Vec<(f64, usize)> {
            (lo..=hi).flat_map(|ri| info[ri].starts.iter().map(move |&x| (x, ri))).collect()
        };
        let mut page = points(0, info.len() - 1);
        sort_points(&mut page);
        let reader = EdgeReader::new(page, info.len(), tol);
        let mut lo = 0;
        while lo < info.len() {
            let mut hi = lo;
            while hi < info.len() {
                let depth = if r.one_in(4) { usize::MAX } else { r.below(8) };
                let kept: Vec<f64> = reader.shared_means(lo, hi).take(depth).collect();
                let fresh: Vec<f64> = cluster_positions(points(lo, hi), tol).into_iter().take(depth).collect();
                assert_eq!(bits(&kept), bits(&fresh), "rows {lo}..={hi} tol={tol} {info:?}");
                hi += 1 + r.below(3);
            }
            lo += 1 + r.below(9);
        }
    }
}

/// Positions on and right beside every border a row can tell apart: edges and
/// centres, with and without the tolerance.
#[test]
fn kept_row_answers_equal_fresh_ones() {
    const ASKS: [Ask; 6] = [
        Ask::Straddled,
        Ask::NarrowCrossing,
        Ask::WideCrossing,
        Ask::StartIsSeparateCell,
        Ask::EndIsSeparateCell,
        Ask::Matches,
    ];
    let mut r = Random(0x7777_1234_ABCD_0001);
    for _ in 0..300 {
        let count = 4 + r.below(20);
        let info = long_page(&mut r, count);
        let rows: Vec<RowFacts> = info.iter().map(RowFacts::new).collect();
        let words: Vec<&WordTok> = info.iter().flat_map(|row| &row.words).collect();
        if words.is_empty() {
            continue;
        }
        let edges = |edge: fn(&WordTok) -> f64| {
            let mut xs: Vec<f64> = words.iter().map(|w| edge(w)).collect();
            xs.sort_by(f64::total_cmp);
            xs
        };
        let tol = r.pick(&[0.5, 0.6]);
        let memo = SpotMemo::new(&info, edges(|w| w.x0), edges(|w| w.x1), tol);
        for _ in 0..400 {
            let w = words[r.below(words.len())];
            let at = r.pick(&[w.x0, w.x1, 0.5 * (w.x0 + w.x1)]) + r.pick(&[0.0, tol, -tol, 3.0]);
            let x = at + r.pick(&[0.0, 1e-14, -1e-14, 1e-9, -1e-9, 0.07]);
            let min_gutter = r.pick(&[6.0, 8.8]);
            let lo = r.below(info.len());
            let hi = lo + r.below(info.len() - lo);
            for (wanted, ask) in [1, 2].into_iter().flat_map(|wanted| ASKS.map(|ask| (wanted, ask))) {
                let yes: Vec<usize> = (lo..=hi).filter(|&ri| rows[ri].answer(ask, x, tol, min_gutter)).take(wanted).collect();
                let kept = memo.yes_rows(&rows, (lo, hi), (ask, wanted), (x, min_gutter));
                assert_eq!(kept, yes.first().map(|&first| (first, yes.len())), "x={x} rows {lo}..={hi} {info:?}");
            }
        }
    }
}
