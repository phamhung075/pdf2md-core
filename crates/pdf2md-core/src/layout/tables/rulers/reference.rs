// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The plain reading of [`super::table_rulers`]: every candidate against every
//! word of every row. [`super::RulerWindow`] must give the same rulers from far
//! less reading; `reference_tests` compares the two.

use super::{is_unit_like, row_has_internal_gutter, word_may_define_center, RowInfo, Straddle};

fn cluster_positions(mut points: Vec<(f64, usize)>, tol: f64) -> Vec<f64> {
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    struct Clust {
        sum_x: f64,
        count: usize,
        rows: std::collections::HashSet<usize>,
    }
    let mut clusters: Vec<Clust> = Vec::new();
    for (x, ri) in points {
        let mut matched = false;
        if let Some(last) = clusters.last_mut() {
            let mean = last.sum_x / last.count as f64;
            if (x - mean).abs() <= tol {
                last.sum_x += x;
                last.count += 1;
                last.rows.insert(ri);
                matched = true;
            }
        }
        if !matched {
            let mut rows = std::collections::HashSet::new();
            rows.insert(ri);
            clusters.push(Clust { sum_x: x, count: 1, rows });
        }
    }

    clusters
        .into_iter()
        .filter(|c| c.rows.len() >= 2)
        .map(|c| c.sum_x / c.count as f64)
        .collect()
}

fn row_matches_ruler(row: &RowInfo, r: f64, tol: f64) -> bool {
    row.starts.iter().any(|&s| (r - s).abs() <= tol)
        || row.ends.iter().any(|&e| (r - e).abs() <= tol)
        || row
            .words
            .iter()
            .any(|w| (0.5 * (w.x0 + w.x1) - r).abs() <= tol)
}

fn center_rulers(
    info: &[RowInfo],
    window_rows: &[usize],
    tol: f64,
    min_gutter: f64,
    start_rulers: &[f64],
    end_rulers: &[f64],
) -> Vec<f64> {
    let mut points: Vec<(f64, usize, f64, f64)> = Vec::new();
    for &ri in window_rows {
        let row = &info[ri];
        for i in 0..row.words.len() {
            if word_may_define_center(row, i, min_gutter) {
                let w = &row.words[i];
                points.push((0.5 * (w.x0 + w.x1), ri, w.x0, w.x1));
            }
        }
    }
    if points.len() < 2 {
        return Vec::new();
    }
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    struct Clust {
        sum_c: f64,
        n: usize,
        rows: std::collections::HashSet<usize>,
        members: Vec<(f64, f64)>,
    }
    let mut clusters: Vec<Clust> = Vec::new();
    for (c, ri, x0, x1) in points {
        if let Some(last) = clusters.last_mut() {
            let mean = last.sum_c / last.n as f64;
            if (c - mean).abs() <= tol {
                last.sum_c += c;
                last.n += 1;
                last.rows.insert(ri);
                last.members.push((x0, x1));
                continue;
            }
        }
        let mut rows = std::collections::HashSet::new();
        rows.insert(ri);
        clusters.push(Clust { sum_c: c, n: 1, rows, members: vec![(x0, x1)] });
    }

    let near = |x: f64, rulers: &[f64]| rulers.iter().any(|&r| (r - x).abs() <= tol * 1.5);
    clusters
        .into_iter()
        .filter(|c| c.rows.len() >= 2)
        .filter(|c| {
            let anchored = c
                .members
                .iter()
                .filter(|(x0, x1)| near(*x0, start_rulers) || near(*x1, end_rulers))
                .count();
            anchored * 2 <= c.members.len()
        })
        .map(|c| c.sum_c / c.n as f64)
        .collect()
}

fn end_ruler_is_separate_cell(row: &RowInfo, x: f64, tol: f64, min_gutter: f64) -> bool {
    let first_gutter = row
        .words
        .windows(2)
        .position(|p| p[1].x0 - p[0].x1 >= min_gutter)
        .map(|i| i + 1)
        .unwrap_or(row.words.len());
    if first_gutter >= row.words.len() {
        return false;
    }
    for (i, w) in row.words.iter().enumerate() {
        if (w.x1 - x).abs() <= tol {
            if i < first_gutter {
                return false;
            }
            if i + 1 < row.words.len() && row.words[i + 1].x0 - w.x1 < min_gutter {
                return false;
            }
            return true;
        }
    }
    false
}

fn start_ruler_is_separate_cell(row: &RowInfo, x: f64, tol: f64, min_gutter: f64) -> bool {
    for (i, w) in row.words.iter().enumerate() {
        if (w.x0 - x).abs() <= tol {
            if i == 0 {
                return true;
            }
            let prev = &row.words[i - 1];
            if w.x0 - prev.x1 >= min_gutter {
                return true;
            }
            if prev.text.chars().any(|c| c.is_ascii_digit()) {
                return !is_unit_like(&w.text);
            }
            return w.x0 - prev.x0 >= 2.0 * row.size.max(0.1);
        }
    }
    false
}

fn classify_straddle(
    row: &RowInfo,
    rulers: &[f64],
    x: f64,
    tol: f64,
    min_gutter: f64,
) -> Straddle {
    if !row_has_internal_gutter(&row.words, min_gutter) {
        return Straddle::None;
    }
    let mut kind = Straddle::None;
    for (i, w) in row.words.iter().enumerate() {
        if !(w.x0 < x - tol && w.x1 > x + tol) {
            continue;
        }
        let centered = (0.5 * (w.x0 + w.x1) - x).abs() <= tol;
        if centered && word_may_define_center(row, i, min_gutter) {
            continue;
        }
        if word_may_define_center(row, i, min_gutter) {
            let crossed = rulers
                .iter()
                .filter(|&&r| w.x0 < r - tol && w.x1 > r + tol)
                .count();
            kind = kind.max(if crossed >= 2 {
                Straddle::Spanning
            } else {
                Straddle::Contained
            });
            continue;
        }
        return Straddle::Veto;
    }
    kind
}

fn row_straddles_wide_ok(
    info: &[RowInfo],
    col_starts: &[f64],
    ri: usize,
    x: f64,
    tol: f64,
    min_gutter: f64,
) -> bool {
    let row = &info[ri];
    if !row_has_internal_gutter(&row.words, min_gutter) {
        return false;
    }
    let row_is_continuation = row.words.len() < col_starts.len();
    row.words.iter().enumerate().any(|(i, w)| {
        let crosses = w.x0 < x - tol && w.x1 > x + tol;
        if !crosses {
            return false;
        }
        if (0.5 * (w.x0 + w.x1) - x).abs() <= tol && word_may_define_center(row, i, min_gutter) {
            return false;
        }
        let wide = (w.x1 - w.x0) > 4.0 * min_gutter;
        if !wide {
            return true;
        }
        let begins_at_column = col_starts
            .iter()
            .any(|&s| (s - w.x0).abs() <= tol * 1.5);
        let well_inside = (x - w.x0) > 2.0 * min_gutter && (w.x1 - x) > 2.0 * min_gutter;
        !(row_is_continuation && begins_at_column && well_inside)
    })
}

pub(super) fn table_rulers_opts(
    info: &[RowInfo],
    tol: f64,
    lo: usize,
    hi: usize,
    min_gutter: f64,
    wide_ok: bool,
) -> Vec<f64> {
    let num_rows = hi - lo + 1;
    if num_rows < 2 {
        return Vec::new();
    }
    let mut starts_with_row: Vec<(f64, usize)> = Vec::new();
    let mut ends_with_row: Vec<(f64, usize)> = Vec::new();
    for ri in lo..=hi {
        for &s in &info[ri].starts {
            starts_with_row.push((s, ri));
        }
        for &e in &info[ri].ends {
            ends_with_row.push((e, ri));
        }
    }
    if starts_with_row.is_empty() && ends_with_row.is_empty() {
        return Vec::new();
    }

    let start_candidates = cluster_positions(starts_with_row, tol);
    let end_candidates = cluster_positions(ends_with_row, tol);

    let dedup = |mut v: Vec<f64>| -> Vec<f64> {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut out: Vec<f64> = Vec::new();
        for r in v {
            match out.last() {
                Some(prev) if r - *prev < min_gutter => {}
                _ => out.push(r),
            }
        }
        out
    };

    let window_rows: Vec<usize> = (lo..=hi).collect();
    let col_starts = start_candidates.clone();

    let strong_support = |x: f64| -> bool {
        let n = window_rows
            .iter()
            .filter(|&&ri| row_matches_ruler(&info[ri], x, tol))
            .count();
        if window_rows.len() <= 2 {
            n >= 1
        } else {
            n >= 2
        }
    };
    let straddle_ok = |ri: usize, x: f64| -> bool {
        match classify_straddle(&info[ri], &col_starts, x, tol, min_gutter) {
            Straddle::None => true,
            Straddle::Contained => ri == window_rows[0] && strong_support(x),
            Straddle::Spanning | Straddle::Veto => false,
        }
    };
    let end_straddle_ok = |ri: usize, x: f64| -> bool {
        match classify_straddle(&info[ri], &col_starts, x, tol, min_gutter) {
            Straddle::None => true,
            Straddle::Contained => ri == window_rows[0] && strong_support(x),
            Straddle::Spanning | Straddle::Veto => false,
        }
    };
    let start_rulers = dedup(
        start_candidates
            .into_iter()
            .filter(|&x| {
                window_rows.iter().all(|&ri| {
                    if wide_ok {
                        !row_straddles_wide_ok(info, &col_starts, ri, x, tol, min_gutter)
                    } else {
                        straddle_ok(ri, x)
                    }
                })
            })
            .filter(|&x| {
                window_rows
                    .iter()
                    .any(|&ri| start_ruler_is_separate_cell(&info[ri], x, tol, min_gutter))
            })
            .collect(),
    );
    let end_rulers = dedup(
        end_candidates
            .into_iter()
            .filter(|&x| {
                window_rows.iter().all(|&ri| end_straddle_ok(ri, x))
                    && window_rows
                        .iter()
                        .filter(|&&ri| end_ruler_is_separate_cell(&info[ri], x, tol, min_gutter))
                        .count()
                        >= 2
            })
            .collect(),
    );

    let center_candidates =
        center_rulers(info, &window_rows, tol, min_gutter, &start_rulers, &end_rulers);
    let mut merged = start_rulers;
    for e in end_rulers {
        let redundant = merged.iter().any(|&r| (e - r).abs() <= tol || (r < e && e - r < min_gutter));
        if !redundant {
            merged.push(e);
        }
    }
    for c in center_candidates {
        let straddled = window_rows.iter().any(|&ri| {
            if wide_ok {
                row_straddles_wide_ok(info, &col_starts, ri, c, tol, min_gutter)
            } else {
                !straddle_ok(ri, c)
            }
        });
        if !straddled && merged.iter().all(|&r| (c - r).abs() >= min_gutter) {
            merged.push(c);
        }
    }
    merged.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    merged
}
