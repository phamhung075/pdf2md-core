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
        && tick_value(&t.text).is_none()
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
