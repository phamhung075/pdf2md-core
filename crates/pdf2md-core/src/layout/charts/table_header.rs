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
//! A value is a tick-shaped number or a figure only projection tables print:
//! a fraction or a figure with the previous forecast in brackets (`2 (1¾)`).
//! Decimal-comma figures stay out: the indicator tables that print them set
//! flags in the column gaps (`(p) 2,21`), a layout no table pass reads cell
//! by cell.

use super::tokens::{tick_value, Tok};
use crate::layout::tables::wrapped_stub_cells::is_projection_figure;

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
        let values = row.iter().filter(|t| tick_value(&t.text).is_some() || is_projection_figure(&t.text)).collect::<Vec<_>>();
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

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: f64 = 7.5;
    const YEARS: [(&str, f64); 5] = [("2014", 280.3), ("2015", 311.5), ("2016", 339.8), ("2017", 371.0), ("2018", 399.4)];

    fn tok(text: &str, x1: f64, y: f64) -> Tok {
        let x0 = x1 - 0.5 * SIZE * text.chars().count() as f64;
        Tok { text: text.into(), x0, x1, y, size: SIZE, bold: false, line: 0, span_lo: 0, span_hi: 0 }
    }

    /// Year heads over three labelled rows of `values` (one per year).
    fn heads(values: [&str; 5]) -> bool {
        let mut toks: Vec<Tok> = YEARS.iter().map(|(y, x)| tok(y, *x, 598.0)).collect();
        for k in 0..3 {
            let y = 572.0 - 15.0 * k as f64;
            toks.push(tok("Country", 120.0, y));
            toks.extend(YEARS.iter().zip(values).map(|((_, x), v)| tok(v, *x, y)));
        }
        let axis: Vec<usize> = (0..YEARS.len()).collect();
        heads_value_rows(&axis, 30.0, &toks)
    }

    #[test]
    fn tick_shaped_and_projection_figures_are_table_values() {
        assert!(heads(["63.2", "63.5", "63.7", "63.8", "64.2"]));
        assert!(heads(["2 (1¾)", "2¼", "2 (2)", "2¼ (2¼)", "1¾"]));
    }

    /// Decimal-comma figures do not veto the axis: the indicator tables that
    /// print them set flags in the column gaps, which no table pass reads.
    #[test]
    fn decimal_comma_figures_do_not_veto_an_axis() {
        assert!(!heads(["63,2", "63,5", "63,7", "63,8", "64,2"]));
    }
}
