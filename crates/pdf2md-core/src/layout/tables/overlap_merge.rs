// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Merge table hits that overlap on shared rows.
//!
//! The detectors run independently, so one table is sometimes found as two
//! hits that share their boundary rows: a header hit (`Population | Part |
//! Part` … `en milliers | en % | en %`) and the body hit that starts on that
//! same last header row, or a body cut in two. De-overlapping keeps only the
//! first hit, so the second one's data rows fall out of the table as loose
//! lines. When the last rows of the first hit *are* the first rows of the
//! second one, the two are one table: merge them on the finer of the two
//! column grids. Hits whose overlapping rows differ are left alone.

use super::value_cells::is_value;
use super::TableHit;

/// Column `j` of the coarser hit covers target columns `lo..hi`.
type ColMap = Vec<(usize, usize)>;

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn x_overlaps(a: &TableHit, b: &TableHit) -> bool {
    a.bbox.x0 < b.bbox.x1 && b.bbox.x0 < a.bbox.x1
}

fn has_text(row: &[String]) -> bool {
    row.iter().any(|c| !c.trim().is_empty())
}

/// Map each `src` cell onto the run of `tgt` cells whose joined text equals
/// it. Empty target cells before a non-empty source cell are skipped (a label
/// column the source never had). Target cells left unclaimed are checked by
/// [`row_matches`].
fn derive_map(src: &[String], tgt: &[String]) -> Option<ColMap> {
    let mut map = ColMap::new();
    let mut p = 0usize;
    for cell in src {
        let want = norm(cell);
        if want.is_empty() {
            if p < tgt.len() && norm(&tgt[p]).is_empty() {
                map.push((p, p + 1));
                p += 1;
                continue;
            }
            return None;
        }
        while p < tgt.len() && norm(&tgt[p]).is_empty() {
            p += 1;
        }
        let lo = p;
        let mut acc = String::new();
        while p < tgt.len() && acc.len() < want.len() {
            let t = norm(&tgt[p]);
            if !t.is_empty() {
                acc = if acc.is_empty() { t } else { format!("{acc} {t}") };
            }
            p += 1;
            if !want.starts_with(&acc) {
                return None;
            }
        }
        if acc != want {
            return None;
        }
        map.push((lo, p));
    }
    Some(map)
}

/// `src` row read through `map` equals `tgt` row: each source cell is the
/// joined text of its target run and no target cell is left unclaimed.
/// `partial` lets a label cell match the tail of its counterpart (a two-line
/// label only one hit read whole); values always match whole.
fn row_matches(src: &[String], tgt: &[String], map: &ColMap, partial: bool) -> bool {
    if src.len() != map.len() {
        return false;
    }
    let mut claimed = vec![false; tgt.len()];
    for (cell, &(lo, hi)) in src.iter().zip(map) {
        if hi > tgt.len() {
            return false;
        }
        let joined = norm(&tgt[lo..hi].join(" "));
        let s = norm(cell);
        let label = !s.is_empty() && !joined.is_empty() && !is_value(&s) && !is_value(&joined);
        let same = s == joined || (partial && label && (s.ends_with(&joined) || joined.ends_with(&s)));
        if !same {
            return false;
        }
        claimed[lo..hi].iter_mut().for_each(|c| *c = true);
    }
    tgt.iter().zip(&claimed).all(|(c, &k)| k || norm(c).is_empty())
}

/// Lay `row` of the coarser hit onto the target grid: each cell goes to the
/// first column of its run.
fn project(row: &[String], map: &ColMap, width: usize) -> Vec<String> {
    let mut out = vec![String::new(); width];
    for (cell, &(lo, _)) in row.iter().zip(map) {
        if lo < width {
            out[lo] = cell.clone();
        }
    }
    out
}

fn width(h: &TableHit) -> usize {
    h.rows.iter().map(|r| r.len()).max().unwrap_or(0)
}

/// `a`'s last `k` rows are `b`'s first `k` rows, read on the finer grid. The
/// first shared pair may match on a label tail only when the grids agree.
fn shared_map(a: &TableHit, b: &TableHit, k: usize, a_is_target: bool) -> Option<ColMap> {
    let a_rows = &a.rows[a.rows.len() - k..];
    let b_rows = &b.rows[..k];
    let pairs: Vec<(&Vec<String>, &Vec<String>)> = if a_is_target {
        b_rows.iter().zip(a_rows).collect()
    } else {
        a_rows.iter().zip(b_rows).collect()
    };
    if !pairs.iter().any(|(s, t)| has_text(s) && has_text(t)) {
        return None;
    }
    let same_grid = width(a) == width(b);
    let map = if same_grid {
        (0..width(a)).map(|j| (j, j + 1)).collect()
    } else {
        let (s, t) = pairs.iter().max_by_key(|(s, _)| s.iter().filter(|c| !c.trim().is_empty()).count())?;
        derive_map(s, t)?
    };
    let ok = pairs.iter().enumerate().all(|(i, (s, t))| {
        let s_full: Vec<String> = (0..map.len()).map(|j| s.get(j).cloned().unwrap_or_default()).collect();
        row_matches(&s_full, t, &map, same_grid && i == 0)
    });
    ok.then_some(map)
}

/// `target` row with each cell replaced by `other`'s where that one is longer:
/// of a label read whole by one hit and in part by the other, the whole one.
fn fuller(target: &[String], other: &[String]) -> Vec<String> {
    target
        .iter()
        .enumerate()
        .map(|(j, c)| match other.get(j) {
            Some(o) if norm(o).len() > norm(c).len() => o.clone(),
            _ => c.clone(),
        })
        .collect()
}

/// One table out of `a` and `b` (`b` starts inside `a` and ends after it),
/// or `None` when their overlapping rows are not the same rows.
fn merge_pair(a: &TableHit, b: &TableHit) -> Option<TableHit> {
    let line_overlap = a.end.checked_sub(b.start)? + 1;
    let k_max = line_overlap.min(a.rows.len()).min(b.rows.len());
    let a_is_target = width(a) >= width(b);
    for k in (1..=k_max).rev() {
        let Some(map) = shared_map(a, b, k, a_is_target) else { continue };
        let rows = if a_is_target {
            // Same grid: the shared rows keep the fuller text of each cell.
            let w = width(a);
            let first = a.rows.len() - k;
            let shared = a.rows[first..].iter().zip(&b.rows[..k]).map(|(ra, rb)| if width(b) == w { fuller(ra, rb) } else { ra.clone() });
            a.rows[..first].iter().cloned().chain(shared).chain(b.rows[k..].iter().map(|r| project(r, &map, w))).collect()
        } else {
            let w = width(b);
            a.rows[..a.rows.len() - k].iter().map(|r| project(r, &map, w)).chain(b.rows.iter().cloned()).collect()
        };
        let mut bbox = a.bbox.clone();
        bbox.x0 = bbox.x0.min(b.bbox.x0);
        bbox.y0 = bbox.y0.min(b.bbox.y0);
        bbox.x1 = bbox.x1.max(b.bbox.x1);
        bbox.y1 = bbox.y1.max(b.bbox.y1);
        return Some(TableHit { start: a.start, end: b.end, rows, bbox });
    }
    None
}

/// Merge every hit that continues an earlier one on shared rows; all other
/// hits pass through unchanged.
pub(super) fn merge_overlapping_hits(tables: &[TableHit]) -> Vec<TableHit> {
    let mut sorted = tables.to_vec();
    sorted.sort_by(|a, b| a.start.cmp(&b.start).then(a.end.cmp(&b.end)));
    let mut out: Vec<TableHit> = Vec::new();
    for h in sorted {
        let merged = out.iter().enumerate().rev().find_map(|(i, a)| {
            let continues = h.start >= a.start && h.start <= a.end && h.end > a.end && x_overlaps(a, &h);
            if continues { merge_pair(a, &h).map(|m| (i, m)) } else { None }
        });
        match merged {
            Some((i, m)) => out[i] = m,
            None => out.push(h),
        }
    }
    out
}
