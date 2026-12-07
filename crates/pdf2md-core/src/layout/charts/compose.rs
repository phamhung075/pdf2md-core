// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! A chart's text as one compact block: the title line(s), then one line per
//! label clump (an axis, a multi-line legend entry, a source note), clumps in
//! top-down, left-to-right order.

use super::region::Chart;
use super::tokens::{tick_value, Tok};

/// Two tokens share a row when their baselines are this close, in em.
const ROW_TOL_EM: f64 = 0.35;
/// Tokens of one row join a clump across a gap of up to this many em.
const ROW_JOIN_EM: f64 = 1.0;
/// Stacked lines join a clump up to this baseline pitch, in em.
const STACK_PITCH_EM: f64 = 1.5;
/// A horizontal axis takes stray value labels of its row up to this many
/// tick pitches beyond its first and last tick.
const ROW_EXTEND_PITCHES: f64 = 1.5;
/// Stacked lines whose left edges differ by at most this many em are aligned.
const STACK_ALIGN_EM: f64 = 0.5;

/// Tokens grouped into rows (top-down), each row left to right, joined.
fn rows_text(toks: &[Tok], mut idx: Vec<usize>, bold: bool) -> Vec<String> {
    idx.sort_by(|&a, &b| toks[b].y.total_cmp(&toks[a].y));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for i in idx {
        match rows.last_mut() {
            Some(r) if (toks[r[0]].y - toks[i].y).abs() <= ROW_TOL_EM * toks[i].size => r.push(i),
            _ => rows.push(vec![i]),
        }
    }
    rows.into_iter()
        .map(|mut r| {
            r.sort_by(|&a, &b| toks[a].x0.total_cmp(&toks[b].x0));
            let line = r.iter().map(|&i| toks[i].text.as_str()).collect::<Vec<_>>().join(" ");
            if bold {
                format!("**{line}**")
            } else {
                line
            }
        })
        .collect()
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut c = i;
    while parent[c] != r {
        let n = parent[c];
        parent[c] = r;
        c = n;
    }
    r
}

/// Whether two labels belong to one clump.
fn joined(a: &Tok, b: &Tok) -> bool {
    let size = a.size.max(b.size);
    let dy = (a.y - b.y).abs();
    if dy <= ROW_TOL_EM * size {
        let gap = (b.x0 - a.x1).max(a.x0 - b.x1);
        return gap <= ROW_JOIN_EM * size;
    }
    // Stacked words are one label ("Individual / and estate"); stacked values
    // are separate data labels.
    if tick_value(&a.text).is_some() || tick_value(&b.text).is_some() {
        return false;
    }
    let overlaps = a.x0 < b.x1 && b.x0 < a.x1;
    dy <= STACK_PITCH_EM * size && (overlaps || (a.x0 - b.x0).abs() <= STACK_ALIGN_EM * size)
}

/// The chart's text, one line per title row and per clump.
pub(crate) fn chart_text(c: &Chart, toks: &[Tok]) -> Vec<String> {
    let mut lines = rows_text(toks, c.title.clone(), true);
    let mut on_axis: Vec<usize> = c.axes.iter().flatten().copied().collect();
    let axis_rows: Vec<Vec<usize>> = c.rows.iter().map(|r| axis_row(c, toks, r, &mut on_axis)).collect();
    let free: Vec<usize> = c.body.iter().copied().filter(|t| !on_axis.contains(t)).collect();
    let mut parent: Vec<usize> = (0..free.len()).collect();
    for i in 0..free.len() {
        for j in i + 1..free.len() {
            if joined(&toks[free[i]], &toks[free[j]]) {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    let mut clumps: Vec<Vec<usize>> = Vec::new();
    let mut root_of: Vec<Option<usize>> = vec![None; free.len()];
    for i in 0..free.len() {
        let r = find(&mut parent, i);
        match root_of[r] {
            Some(k) => clumps[k].push(free[i]),
            None => {
                root_of[r] = Some(clumps.len());
                clumps.push(vec![free[i]]);
            }
        }
    }
    // Axes keep their own order (top or left tick first) and their own line.
    let mut units: Vec<Unit> = c
        .axes
        .iter()
        .filter(|ax| !ax.is_empty())
        .chain(&axis_rows)
        .map(|ax| Unit::of(toks, ax, ax.iter().map(|&t| toks[t].text.as_str()).collect::<Vec<_>>().join(" "), Role::Axis))
        .collect();
    for clump in clumps {
        let role = if clump.len() == 1 && tick_value(&toks[clump[0]].text).is_some() { Role::Value } else { Role::Label };
        let text = rows_text(toks, clump.clone(), false).join(" ");
        units.push(Unit::of(toks, &clump, text, role));
    }
    units.sort_by(|a, b| b.top.total_cmp(&a.top));
    // Units on one visual row read left to right on one line (a bar's
    // category and its value); an axis keeps a line of its own.
    let mut rows: Vec<Vec<Unit>> = Vec::new();
    for u in units {
        match rows.last_mut() {
            Some(r) if u.role != Role::Axis
                && r[0].role != Role::Axis
                && r[0].top - u.top <= ROW_TOL_EM * r[0].size.max(u.size) =>
            {
                r.push(u)
            }
            _ => rows.push(vec![u]),
        }
    }
    // Consecutive rows of lone data labels (`12%`, `$2.5T`) share one line.
    let mut prev_values = false;
    for mut row in rows {
        row.sort_by(|a, b| a.left.total_cmp(&b.left));
        let values = row.iter().all(|u| u.role == Role::Value);
        let text = row.iter().map(|u| u.text.as_str()).collect::<Vec<_>>().join(" ");
        match lines.last_mut() {
            Some(last) if values && prev_values => {
                last.push(' ');
                last.push_str(&text);
            }
            _ => lines.push(text),
        }
        prev_values = values;
    }
    lines
}

/// A horizontal axis row plus the stray value labels of its own row within
/// [`ROW_EXTEND_PITCHES`] of its ends (a first or last tick set off the even
/// pitch), left to right; the taken labels are added to `taken`.
fn axis_row(c: &Chart, toks: &[Tok], row: &[usize], taken: &mut Vec<usize>) -> Vec<usize> {
    let (first, last) = (&toks[row[0]], &toks[row[row.len() - 1]]);
    let reach = ROW_EXTEND_PITCHES * (last.cx() - first.cx()) / (row.len() - 1).max(1) as f64;
    let mut idx: Vec<usize> = row.to_vec();
    for &t in &c.body {
        let tok = &toks[t];
        let on_row = (tok.y - first.y).abs() <= ROW_TOL_EM * tok.size.max(first.size);
        let near = tok.cx() >= first.cx() - reach && tok.cx() <= last.cx() + reach;
        if !idx.contains(&t) && !taken.contains(&t) && on_row && near && tick_value(&tok.text).is_some() {
            idx.push(t);
        }
    }
    idx.sort_by(|&a, &b| toks[a].x0.total_cmp(&toks[b].x0));
    taken.extend(&idx);
    idx
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Axis,
    Value,
    Label,
}

/// One line-forming piece of chart text: an axis or a label clump.
struct Unit {
    top: f64,
    left: f64,
    size: f64,
    text: String,
    role: Role,
}

impl Unit {
    fn of(toks: &[Tok], idx: &[usize], text: String, role: Role) -> Unit {
        Unit {
            top: idx.iter().map(|&t| toks[t].y).fold(f64::NEG_INFINITY, f64::max),
            left: idx.iter().map(|&t| toks[t].x0).fold(f64::INFINITY, f64::min),
            size: idx.iter().map(|&t| toks[t].size).fold(0.0, f64::max),
            text,
            role,
        }
    }
}
