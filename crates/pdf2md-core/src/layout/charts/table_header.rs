// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A table's column header row that looks like a category axis.
//!
//! A header of consecutive years over value columns is an evenly stepped,
//! evenly spaced row of numbers with drawn ink (the header band, row rules)
//! beside it: the shape of a chart's category axis. The near-window check in
//! [`super::axis`] catches it when the first value row sits right under the
//! header, but a statistics table often puts label-only group rows ("Assets of
//! more than ...") between them, so the values start several em down.
//!
//! What a chart never has under its category axis is a run of rows that each
//! carry a text row label left of the axis and a value under most of the
//! ticks: that is a table body, and its header is no axis. Rows are followed
//! down from the axis while each lies within a normal row gap of the one
//! above, so a separate table further down the page cannot veto a chart.

use super::tokens::{tick_value, Tok};

/// Two tokens share a row when their baselines are this close, in em.
const ROW_TOL_EM: f64 = 0.35;
/// Rows below the header chain while consecutive baselines are at most this
/// many em apart; a wider gap ends the region under the header.
const ROW_CHAIN_EM: f64 = 4.0;
/// A value lines up with a tick when its centre or right edge is within this
/// fraction of the tick pitch (numbers are right-aligned or centred under
/// their header).
const ALIGN_PITCH_FRACTION: f64 = 0.3;
/// A body row holds values under at least this fraction of the ticks.
const BODY_ROW_FRACTION: f64 = 0.6;
/// This many body rows under the header make it a table header.
const MIN_BODY_ROWS: usize = 3;

/// Whether the horizontal run `axis` (token indices, left to right, with tick
/// `pitch`) heads a table body: [`MIN_BODY_ROWS`] chained rows below it each
/// with a text row label left of the run and values under most of its ticks.
pub(super) fn heads_value_rows(axis: &[usize], pitch: f64, toks: &[Tok]) -> bool {
    let ticks: Vec<&Tok> = axis.iter().map(|&i| &toks[i]).collect();
    let Some(first) = ticks.first() else { return false };
    let size = first.size;
    let left = ticks.iter().map(|t| t.x0).fold(f64::INFINITY, f64::min);
    let base = ticks.iter().map(|t| t.y).sum::<f64>() / ticks.len() as f64;
    let mut below: Vec<&Tok> =
        toks.iter().enumerate().filter(|(i, t)| !axis.contains(i) && t.y < base - ROW_TOL_EM * size).map(|(_, t)| t).collect();
    below.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut rows: Vec<Vec<&Tok>> = Vec::new();
    for t in below {
        match rows.last_mut() {
            Some(r) if (r[0].y - t.y).abs() <= ROW_TOL_EM * size => r.push(t),
            _ => rows.push(vec![t]),
        }
    }
    let need = (BODY_ROW_FRACTION * ticks.len() as f64).ceil() as usize;
    let tol = ALIGN_PITCH_FRACTION * pitch;
    let aligned = |tick: &Tok, v: &Tok| (v.cx() - tick.cx()).abs() <= tol || (v.x1 - tick.x1).abs() <= tol;
    let mut prev = base;
    let mut body = 0;
    for row in rows {
        if prev - row[0].y > ROW_CHAIN_EM * size {
            break;
        }
        prev = row[0].y;
        let labelled = row.iter().any(|t| t.x1 <= left && tick_value(&t.text).is_none());
        let values = row.iter().filter(|t| tick_value(&t.text).is_some()).collect::<Vec<_>>();
        let filled = ticks.iter().filter(|tick| values.iter().any(|v| aligned(tick, v))).count();
        if labelled && filled >= need {
            body += 1;
            if body >= MIN_BODY_ROWS {
                return true;
            }
        }
    }
    false
}
