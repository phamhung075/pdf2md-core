// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Legend entries: a small filled swatch with its series name right beside
//! it, the name running on in lines stacked under its first line.

use super::tokens::{tick_value, Tok};
use crate::layout::glyph_stream::{FillColour, FillRect};

/// A swatch is at most this many em of its name on a side.
const SWATCH_MAX_EM: f64 = 2.5;
/// The name starts within this many em right of the swatch.
const NAME_GAP_EM: f64 = 1.5;
/// The name may start this many em over the swatch's right edge.
const NAME_OVERLAP_EM: f64 = 0.25;
/// A name's next line sits at most this many em under the line above.
const STACK_PITCH_EM: f64 = 1.5;
/// A name's lines start within this many em of each other.
const STACK_ALIGN_EM: f64 = 0.5;
/// A name runs on along its line across gaps of up to this many em.
const NAME_JOIN_EM: f64 = 1.0;
/// A number set at most this fraction of the name's size off its baseline
/// is a script: above it a footnote marker (`SARL¹`), below it a subscript
/// (`CO₂`).
const SCRIPT_MAX_SIZE: f64 = 0.85;
/// A chart's legend entries lie within this many em of its bars.
const LEGEND_REACH_EM: f64 = 8.0;
/// Legend entries whose swatches' tops are this many em apart are on
/// different legend rows.
const LEGEND_ROW_EM: f64 = 0.5;
/// A four-digit number in this range names a series by its year (`2016`).
const YEAR_MIN: f64 = 1900.0;
const YEAR_MAX: f64 = 2100.0;
const YEAR_DIGITS: usize = 4;

/// One legend entry: the swatch (index into the fills), its colour, and the
/// name's tokens top-down.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub colour: FillColour,
    pub swatch: usize,
    pub names: Vec<usize>,
}

impl Entry {
    /// The series name, footnote markers set as `$^{1}$` and subscripts as
    /// `$_{2}$` like body text.
    pub fn name(&self, toks: &[Tok]) -> String {
        let first = &toks[self.names[0]];
        let mut out = String::new();
        for &t in &self.names {
            let text = toks[t].text.trim();
            if let Some(mark) = script(first, &toks[t]) {
                out.push_str(&format!("${mark}{{{text}}}$"));
            } else {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(text);
            }
        }
        out
    }
}

/// `^` for a raised small number after a name, `_` for a lowered one.
fn script(first: &Tok, t: &Tok) -> Option<char> {
    if tick_value(t.text.trim()).is_none() || t.size > SCRIPT_MAX_SIZE * first.size {
        return None;
    }
    if t.y > first.y {
        Some('^')
    } else if t.y < first.y {
        Some('_')
    } else {
        None
    }
}

/// The token that runs `line` on along its baseline, if any.
fn runs_on(toks: &[Tok], line: &Tok, last: &Tok, taken: &[usize]) -> Option<usize> {
    toks.iter().enumerate().position(|(i, u)| {
        !taken.contains(&i)
            && u.x0 >= last.x1 - STACK_ALIGN_EM * line.size
            && u.x0 - last.x1 <= NAME_JOIN_EM * line.size
            && u.bottom() < line.top()
            && u.top() > line.bottom()
            && (tick_value(&u.text).is_none() || script(line, u).is_some())
    })
}

fn is_swatch_for(f: &FillRect, t: &Tok) -> bool {
    let (w, h) = (f.x1 - f.x0, f.y1 - f.y0);
    let gap = t.x0 - f.x1;
    w <= SWATCH_MAX_EM * t.size
        && h <= SWATCH_MAX_EM * t.size
        && gap >= -NAME_OVERLAP_EM * t.size
        && gap <= NAME_GAP_EM * t.size
        && t.bottom() <= f.y1
        && t.top() >= f.y0
        && (tick_value(&t.text).is_none() || is_year(&t.text))
}

/// A bare year (`2016`), which names a series as well as a word does.
fn is_year(text: &str) -> bool {
    let t = text.trim();
    t.len() == YEAR_DIGITS && t.bytes().all(|b| b.is_ascii_digit()) && tick_value(t).is_some_and(|v| (YEAR_MIN..=YEAR_MAX).contains(&v))
}

/// A box `(x0, y0, x1, y1)`.
pub(super) type Zone = (f64, f64, f64, f64);

/// Distance between a box and a fill.
pub(super) fn rect_gap(a: Zone, b: &FillRect) -> f64 {
    let dx = (b.x0 - a.2).max(a.0 - b.x1).max(0.0);
    let dy = (b.y0 - a.3).max(a.1 - b.y1).max(0.0);
    dx.hypot(dy)
}

/// The legend entries that name `colours`, in the legend's reading order,
/// and the chart's extent grown over them; `None` when a colour has no entry
/// near the chart. The legend grows from `extent` one entry at a time, each
/// the nearest entry of a colour still unnamed (a legend listed down the
/// side, or set wide along a row, reaches the chart through its own entries
/// and their names).
pub(super) fn series<'a>(
    legend: &'a [Entry],
    colours: &[FillColour],
    extent: Zone,
    fills: &[FillRect],
    toks: &[Tok],
    em: f64,
) -> Option<(Vec<&'a Entry>, Zone)> {
    let mut series: Vec<&Entry> = Vec::new();
    let mut zone = extent;
    while series.len() < colours.len() {
        let gap = |e: &Entry| rect_gap(zone, &fills[e.swatch]);
        let e = legend
            .iter()
            .filter(|e| colours.contains(&e.colour) && !series.iter().any(|s| s.colour == e.colour))
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        if gap(e) > LEGEND_REACH_EM * em {
            return None;
        }
        // The entry's name reaches on to the next entry.
        for t in e.names.iter().map(|&t| &toks[t]) {
            zone = (zone.0.min(t.x0), zone.1.min(t.bottom()), zone.2.max(t.x1), zone.3.max(t.top()));
        }
        series.push(e);
    }
    let tol = LEGEND_ROW_EM * em;
    series.sort_by(|a, b| {
        let (fa, fb) = (&fills[a.swatch], &fills[b.swatch]);
        if (fa.y1 - fb.y1).abs() <= tol {
            fa.x0.total_cmp(&fb.x0)
        } else {
            fb.y1.total_cmp(&fa.y1)
        }
    });
    Some((series, zone))
}

/// Every legend entry on the page.
pub(super) fn entries(toks: &[Tok], fills: &[FillRect]) -> Vec<Entry> {
    // Each name token goes to the nearest swatch left of it.
    let mut best: Vec<Option<(usize, f64)>> = vec![None; toks.len()];
    for (fi, f) in fills.iter().enumerate() {
        for (ti, t) in toks.iter().enumerate() {
            let gap = (t.x0 - f.x1).abs();
            if is_swatch_for(f, t) && best[ti].is_none_or(|(_, g)| gap < g) {
                best[ti] = Some((fi, gap));
            }
        }
    }
    let mut out: Vec<Entry> = Vec::new();
    for (ti, b) in best.iter().enumerate() {
        let Some((fi, _)) = *b else { continue };
        // One swatch, one first line: the first token beside it.
        if !out.iter().any(|e| e.swatch == fi) {
            out.push(Entry { colour: fills[fi].colour, swatch: fi, names: vec![ti] });
        }
    }
    let firsts: Vec<usize> = out.iter().map(|e| e.names[0]).collect();
    let mut taken = firsts.clone();
    for e in out.iter_mut() {
        let mut line = e.names[0];
        loop {
            // Along the line first, then down to the next line.
            if let Some(i) = runs_on(toks, &toks[line], &toks[*e.names.last().unwrap_or(&line)], &taken) {
                e.names.push(i);
                taken.push(i);
                continue;
            }
            let start = &toks[line];
            let next = toks.iter().enumerate().find(|(i, u)| {
                !taken.contains(i)
                    && tick_value(&u.text).is_none()
                    && (u.x0 - start.x0).abs() <= STACK_ALIGN_EM * start.size
                    && start.y - u.y > 0.0
                    && start.y - u.y <= STACK_PITCH_EM * start.size
            });
            match next {
                Some((i, _)) => {
                    e.names.push(i);
                    taken.push(i);
                    line = i;
                }
                None => break,
            }
        }
    }
    out
}
