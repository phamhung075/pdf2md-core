// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Header levels of a rule-framed band that draws group rules inside it.
//!
//! A statistical-agency band often draws a short rule under each spanner
//! (`Official+` over `Number | Margin of error | Percent | ...`), several
//! spanners' rules joined into one stroke. The rules state the band's levels:
//! labels above a group rule are spanners over the columns under it, labels
//! below the lowest rule are the leaf labels of their own columns, stacked
//! over two or three lines (`Margin` / `of error` / `(±)`). Read one row per
//! visual line, such a band shreds into as many header rows as it has lines,
//! and a raised mark the line builder put on another line than its label
//! (`Official` / `+`) becomes a label of its own.
//!
//! This reads such a band in the engine's header-grid form (see
//! [`super::super::header_grid`]): one row per spanner level, each spanner in
//! the first column of its group and the covered columns empty, then one row
//! of leaf labels, each column's stacked lines joined top to bottom with a
//! space; a raised mark is set on the label it follows.

use super::super::footnote_marks::{is_raised_mark, is_raised_on, with_mark, PlacedWord};
use super::{band_line_cells, column_of, is_value, line_words, spanned, Cell, Rule, FRAME_SLACK_PT, RUN_GAP_EM, SAME_RULE_Y_PT};
use crate::layout::charts::holds_placeholder;
use crate::layout::glyph_stream::Span;

/// A group rule runs under at least this many columns' centres; a shorter
/// one underlines a single label.
const MIN_GROUP_RULE_COLS: usize = 2;
/// A span sits on a line when its baseline lies within this many em of the
/// line's (staggered labels and a vertically centred stub label included).
const SAME_ROW_EM: f64 = 0.3;
/// A label without a rule under it is a spanner when it overlaps at least
/// this many value columns (the stub column, whose long labels reach into
/// the header's first value column, does not count).
const GROUP_SPAN_COLS: usize = 2;
/// A spanner fits its group when its left end lies at most this far left of
/// the group's first slot.
const FIT_TOL_PT: f64 = 1.0;
/// A raised script (a mark, a note list's tail `, 2`, an ordinal's suffix)
/// holds at most this many characters besides spaces: a longer raised run is
/// no script glued on.
const MAX_SCRIPT_CHARS: usize = 3;
/// A spanner's next line sits at most this many em below its previous one.
const STACK_GAP_EM: f64 = 1.6;
/// A line that is no spanner by itself (over one column, no rule under it)
/// continues the spanner above it only when centred under it: its centre lies
/// within this fraction of the spanner's width from the spanner's centre. A
/// leaf label right under a spanner sits off-centre, over its own column.
const CENTRED_UNDER_FRAC: f64 = 0.25;

/// The group rules inside the band framed by `bottom` and `top`: rules
/// strictly between the two, within the frame, under at least
/// [`MIN_GROUP_RULE_COLS`] column centres.
pub(super) fn group_rules(rules: &[Rule], bottom: Rule, top: Rule, cols: &[(f64, f64)]) -> Vec<Rule> {
    let inside = |r: &&Rule| r.0 > bottom.0 + SAME_RULE_Y_PT && r.0 < top.0 - SAME_RULE_Y_PT;
    let in_frame = |r: &&Rule| r.1 >= bottom.1 - FRAME_SLACK_PT && r.2 <= bottom.2 + FRAME_SLACK_PT;
    let under = |r: &&Rule| cols.iter().filter(|c| covers(r, 0.5 * (c.0 + c.1))).count() >= MIN_GROUP_RULE_COLS;
    rules.iter().filter(inside).filter(in_frame).filter(under).copied().collect()
}

fn covers(r: &Rule, x: f64) -> bool {
    r.1 <= x && x <= r.2
}

fn placed(s: &Span) -> PlacedWord<'_> {
    PlacedWord { text: &s.text, x0: s.x, x1: s.x + s.advance, y: s.y, size: s.size }
}

/// The band's spans, each raised script set on the span it follows (the one
/// ending nearest it, so `Aug` `.` `r` reads `Aug.` + `r`) wherever the line
/// builder put the two: a footnote mark (see [`is_raised_mark`]) rendered as
/// one, any other short script (an ordinal's `er` on `1`) glued on as the
/// cell builders glue it.
fn marked_spans(lines: &[Vec<Span>], math: bool) -> Vec<(usize, Span)> {
    let mut spans: Vec<(usize, Span)> =
        lines.iter().enumerate().flat_map(|(i, l)| l.iter().filter(|s| !s.text.trim().is_empty()).map(move |s| (i, s.clone()))).collect();
    let mut m = 0;
    while m < spans.len() {
        let short = spans[m].1.text.chars().filter(|c| !c.is_whitespace()).count() <= MAX_SCRIPT_CHARS;
        let gap = |b: usize| (spans[m].1.x - (spans[b].1.x + spans[b].1.advance)).abs();
        let base = (0..spans.len())
            .filter(|&b| short && b != m && is_raised_on(&placed(&spans[m].1), &placed(&spans[b].1)))
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)));
        match base {
            Some(b) => {
                let (_, mark) = spans.remove(m);
                let b = if b > m { b - 1 } else { b };
                let mark_text = is_raised_mark(&placed(&mark), &placed(&spans[b].1));
                let base = &mut spans[b].1;
                base.text = if mark_text { with_mark(base.text.trim_end(), &mark.text, math) } else { format!("{}{}", base.text.trim_end(), mark.text.trim()) };
                base.advance = mark.x + mark.advance - base.x;
                base.word_advance = base.advance;
                m = 0;
            }
            None => m += 1,
        }
    }
    spans
}

/// The band's lines again (`spans` tagged with their line), top to bottom,
/// each left to right, a span the line builder put on a line it does not sit
/// on moved to the line it does: a span whose baseline lies more than
/// [`SAME_ROW_EM`] from its line's (that of its longest span) and within it
/// of another line's; lines on one baseline are one. A
/// smaller run raised over its line (a note list `, 2` beside a raised `*`)
/// is that line's script and stays on it, whatever line sits at its height.
fn rows_of(spans: Vec<(usize, Span)>, n: usize) -> Vec<Vec<Span>> {
    let mut rows: Vec<Vec<Span>> = vec![Vec::new(); n];
    for (i, s) in spans {
        rows[i].push(s);
    }
    let longest = |row: &Vec<Span>| row.iter().max_by_key(|s| s.text.trim().chars().count()).map(|s| (s.y, s.size));
    let line_y = |row: &Vec<Span>| longest(row).map(|(y, _)| y);
    let ys: Vec<Option<f64>> = rows.iter().map(line_y).collect();
    let mut moves: Vec<(usize, usize, usize)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        for (k, s) in row.iter().enumerate() {
            let near = |y: Option<f64>| y.is_some_and(|y| (s.y - y).abs() <= SAME_ROW_EM * s.size);
            // A smaller run raised over its line is the line's script.
            let script = longest(row).is_some_and(|(y, size)| s.y > y && s.size < size);
            if near(ys[i]) || script {
                continue;
            }
            let to = (0..n).filter(|&j| near(ys[j])).min_by(|&a, &b| (s.y - ys[a].unwrap_or(0.0)).abs().total_cmp(&(s.y - ys[b].unwrap_or(0.0)).abs()));
            if let Some(j) = to {
                moves.push((i, k, j));
            }
        }
    }
    for &(i, k, j) in moves.iter().rev() {
        let s = rows[i].remove(k);
        rows[j].push(s);
    }
    let mut rows: Vec<(f64, Vec<Span>)> = rows.into_iter().filter_map(|r| Some((line_y(&r)?, r))).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Two lines on one baseline (a raised run took part of a line onto a
    // line of its own) are one line.
    let mut merged: Vec<(f64, Vec<Span>)> = Vec::new();
    for (y, r) in rows {
        let size = r.iter().map(|s| s.size).fold(0.0, f64::max);
        match merged.last_mut() {
            Some((py, prev)) if *py - y <= SAME_ROW_EM * size => prev.extend(r),
            _ => merged.push((y, r)),
        }
    }
    merged
        .into_iter()
        .map(|(_, mut r)| {
            r.sort_by(|a, b| a.x.total_cmp(&b.x));
            r
        })
        .collect()
}

/// A label of the band: its cell, the baseline of its lowest line and its
/// font size.
struct Label {
    cell: Cell,
    y: f64,
    size: f64,
}

impl Label {
    fn center(&self) -> f64 {
        0.5 * (self.cell.0 + self.cell.1)
    }
}

/// The highest group rule below `y` under `x`.
fn rule_below(rules: &[Rule], x: f64, y: f64) -> Option<usize> {
    (0..rules.len()).filter(|&k| rules[k].0 < y && covers(&rules[k], x)).max_by(|&a, &b| rules[a].0.total_cmp(&rules[b].0))
}

/// The spanner `cell` (baseline `y`) continues: one whose last line sits
/// right above it (within [`STACK_GAP_EM`], no group rule between) and
/// whose extent overlaps it.
fn stacked_on(groups: &[Label], cell: &Cell, y: f64, rules: &[Rule]) -> Option<usize> {
    let cx = 0.5 * (cell.0 + cell.1);
    groups.iter().rposition(|g| {
        let gap = g.y - y;
        let ruled = rules.iter().any(|r| r.0 < g.y && r.0 > y && covers(r, cx));
        gap > 0.0 && gap <= STACK_GAP_EM * g.size && !ruled && cell.0 < g.cell.1 && cell.1 > g.cell.0
    })
}

/// Number of distinct group-rule heights below `y`: the label's level, the
/// leaf labels' being zero.
fn level(rules: &[Rule], y: f64) -> usize {
    let mut ys: Vec<f64> = rules.iter().map(|r| r.0).filter(|&r| r < y).collect();
    ys.sort_by(|a, b| a.total_cmp(b));
    ys.dedup_by(|a, b| (*a - *b).abs() <= SAME_RULE_Y_PT);
    ys.len()
}

/// [`tile_by`] with each group's centre taken on its slots.
#[cfg(test)]
pub(super) fn tile(labels: &[(f64, f64)], bounds: &[f64], slack: &[f64]) -> Option<Vec<usize>> {
    let slots: Vec<(f64, f64)> = bounds.windows(2).map(|w| (w[0], w[1])).collect();
    tile_by(labels, bounds, slack, &slots)
}

/// First column of each group when the labels (`(x0, x1)`, left to right)
/// tile the column slots `bounds` (`m + 1` edges for `m` columns):
/// contiguous groups, in order, from the first slot on, each label within its
/// group (from its left edge, within [`FIT_TOL_PT`], to its right edge plus
/// that edge's `slack`, the gutter a label may run into past its last
/// column's values) and as near its group's centre as the tiling allows
/// (least total offset), a group's centre being that of its slots or that
/// of its columns' `values` (`(x0, x1)` per slot), whichever lies nearer: a
/// spanner is centred on its cells, which end where their values end (set
/// flush right) or around their values (centred). The groups cover every
/// slot unless leaving the last ones uncovered (a rule running on under
/// columns no spanner labels) is nearer. `None` when no tiling fits.
pub(super) fn tile_by(labels: &[(f64, f64)], bounds: &[f64], slack: &[f64], values: &[(f64, f64)]) -> Option<Vec<usize>> {
    let (n, m) = (labels.len(), bounds.len().checked_sub(1)?);
    if n == 0 || n > m || slack.len() != bounds.len() || values.len() != m {
        return None;
    }
    let center = |g: usize| 0.5 * (labels[g].0 + labels[g].1);
    let fits = |g: usize, s: usize, e: usize| labels[g].0 >= bounds[s] - FIT_TOL_PT && labels[g].1 <= bounds[e] + slack[e] + FIT_TOL_PT;
    let off = |g: usize, x0: f64, x1: f64| (center(g) - 0.5 * (x0 + x1)).abs();
    let cost = |g: usize, s: usize, e: usize| off(g, bounds[s], bounds[e]).min(off(g, values[s].0, values[e - 1].1));
    // best[g][e]: least offset of labels 0..g over slots 0..e, with the start
    // of the last group.
    let mut best = vec![vec![None::<(f64, usize)>; m + 1]; n + 1];
    best[0][0] = Some((0.0, 0));
    for g in 0..n {
        for s in 0..m {
            let Some((c0, _)) = best[g][s] else { continue };
            for e in (s + 1..=m).filter(|&e| fits(g, s, e)) {
                let c = c0 + cost(g, s, e);
                if best[g + 1][e].is_none_or(|(b, _)| c < b) {
                    best[g + 1][e] = Some((c, s));
                }
            }
        }
    }
    let mut firsts = vec![0; n];
    // The least offset over any covered prefix.
    let mut e = (0..=m).filter_map(|e| Some((best[n][e]?.0, e))).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
    for g in (0..n).rev() {
        let (_, s) = best[g + 1][e]?;
        firsts[g] = s;
        e = s;
    }
    Some(firsts)
}

/// The first column of every spanner: spanners over one group rule tile the
/// column slots under it ([`tile_by`]); any other spanner sits in the first
/// column it overlaps, else the nearest. The rule's ends close the outer
/// slots; an inner slot ends where its column's values end. Values are set
/// flush right in their cells, so a column of short values (`-`) starts far
/// right of its cell's left edge, and a gutter's middle would cut its
/// neighbour's cell short. Values centred under their labels leave a slot's
/// centre right of its column's: a group may also be centred on its columns'
/// values. The slots are read on the columns' value `extents` (see
/// [`value_extents`]): a revision mark set after a column's values does not
/// push the next slot's start under the next column's head.
fn first_columns(groups: &[Label], cols: &[(f64, f64)], extents: &[(f64, f64)], rules: &[Rule]) -> Vec<Option<usize>> {
    let mut firsts: Vec<Option<usize>> = groups.iter().map(|g| spanned(&g.cell, cols).first().copied().or_else(|| column_of(&g.cell, cols, false))).collect();
    for (k, rule) in rules.iter().enumerate() {
        let mut on: Vec<usize> = (0..groups.len()).filter(|&g| rule_below(rules, groups[g].center(), groups[g].y) == Some(k)).collect();
        on.sort_by(|&a, &b| groups[a].center().total_cmp(&groups[b].center()));
        let under: Vec<usize> = (0..cols.len()).filter(|&c| covers(rule, 0.5 * (cols[c].0 + cols[c].1))).collect();
        let (Some(&a), false) = (under.first(), on.is_empty()) else { continue };
        let mut bounds = vec![rule.1];
        bounds.extend(under[..under.len() - 1].iter().map(|&c| extents[c].1));
        bounds.push(rule.2);
        let mut slack = vec![0.0];
        slack.extend(under.windows(2).map(|p| (extents[p[1]].0 - extents[p[0]].1).max(0.0)));
        slack.push(0.0);
        let labels: Vec<(f64, f64)> = on.iter().map(|&g| (groups[g].cell.0, groups[g].cell.1)).collect();
        let values: Vec<(f64, f64)> = under.iter().map(|&c| extents[c]).collect();
        if let Some(tiled) = tile_by(&labels, &bounds, &slack, &values) {
            // The stub column is a label's slot only when the label is over
            // it: a rule drawn across the stub too (the upper line of a
            // double rule closing the band) leaves the stub its own slot.
            for (g, first) in on.into_iter().zip(tiled).filter(|&(g, first)| a + first != 0 || spanned(&groups[g].cell, cols).contains(&0)) {
                firsts[g] = Some(a + first);
            }
        }
    }
    firsts
}

/// `cells` (one visual `row`) with neighbours a word space apart over one
/// group rule joined: a spanner whose word space falls in a gutter
/// (`Monthly` | `rate`) is one label, not two spanners on its rule.
fn joined_over_rules(cells: Vec<Cell>, row: &[Span], rules: &[Rule]) -> Vec<Cell> {
    let size = row.iter().map(|s| s.size).fold(0.0, f64::max);
    let y = row.iter().map(|s| s.y).fold(f64::INFINITY, f64::min);
    let rule_of = |c: &Cell| rule_below(rules, 0.5 * (c.0 + c.1), y);
    let mut out: Vec<Cell> = Vec::new();
    for cell in cells {
        match out.last_mut() {
            Some(prev) if cell.0 - prev.1 <= RUN_GAP_EM * size && rule_of(prev).is_some() && rule_of(prev) == rule_of(&cell) => {
                prev.1 = cell.1;
                push(&mut prev.2, &cell.2);
            }
            _ => out.push(cell),
        }
    }
    out
}

fn push(cell: &mut String, text: &str) {
    if !cell.is_empty() {
        cell.push(' ');
    }
    cell.push_str(text.trim());
}

/// Per column of `cols`, the extent of the `body` value words centred in it,
/// or the column itself when it holds none. A revision mark "(R)" set against
/// some values widens a column's text a few points under the next column's
/// head, not its values: the head is still its own column's leaf.
fn value_extents(body: &[Vec<Span>], cols: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut extents: Vec<Option<(f64, f64)>> = vec![None; cols.len()];
    for w in body.iter().flat_map(|l| line_words(l)).filter(|w| is_value(&w.text)) {
        let centre = 0.5 * (w.x0 + w.x1);
        if let Some(k) = cols.iter().position(|c| (c.0..=c.1).contains(&centre)) {
            let e = extents[k].get_or_insert((w.x0, w.x1));
            *e = (e.0.min(w.x0), e.1.max(w.x1));
        }
    }
    extents.into_iter().zip(cols).map(|(e, &c)| e.unwrap_or(c)).collect()
}

/// The band's header rows by level (see the module docs), or `None` when no
/// label in it is a spanner or a chart's placeholder sits among its lines. A
/// label spans the value columns its words overlap the `body` values of (see
/// [`value_extents`]).
pub(super) fn leveled_rows(lines: &[Vec<Span>], body: &[Vec<Span>], cols: &[(f64, f64)], rules: &[Rule], math: bool) -> Option<Vec<Vec<String>>> {
    // A chart's placeholder line the line builder put inside the band must
    // stay a row of its own: its text splices in where it stands.
    if lines.iter().flatten().any(|s| holds_placeholder(&s.text)) {
        return None;
    }
    let values = value_extents(body, cols);
    let mut groups: Vec<Label> = Vec::new();
    let mut leaves: Vec<Cell> = Vec::new();
    for row in rows_of(marked_spans(lines, math), lines.len()) {
        for cell in joined_over_rules(band_line_cells(&row, cols), &row, rules) {
            let on_cell: Vec<&Span> = row.iter().filter(|s| s.x < cell.1 && s.x + s.advance > cell.0).collect();
            let y = on_cell.iter().map(|s| s.y).fold(f64::INFINITY, f64::min);
            let size = on_cell.iter().map(|s| s.size).fold(0.0, f64::max);
            let cx = 0.5 * (cell.0 + cell.1);
            let value_cols = spanned(&cell, &values).into_iter().filter(|&c| c > 0).count();
            let spanner = rule_below(rules, cx, y).is_some() || value_cols >= GROUP_SPAN_COLS;
            let centred = |g: &Label| (cx - g.center()).abs() <= CENTRED_UNDER_FRAC * (g.cell.1 - g.cell.0);
            if let Some(g) = stacked_on(&groups, &cell, y, rules).filter(|&g| spanner || centred(&groups[g])) {
                let label = &mut groups[g];
                push(&mut label.cell.2, &cell.2);
                (label.cell.0, label.cell.1, label.y) = (label.cell.0.min(cell.0), label.cell.1.max(cell.1), y);
            } else if spanner {
                groups.push(Label { cell, y, size });
            } else {
                leaves.push(cell);
            }
        }
    }
    if groups.is_empty() {
        return None;
    }
    let firsts = first_columns(&groups, cols, &values, rules);
    let mut levels: Vec<usize> = groups.iter().map(|g| level(rules, g.y)).collect();
    levels.sort_unstable_by(|a, b| b.cmp(a));
    levels.dedup();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for lv in levels {
        let mut row = vec![String::new(); cols.len()];
        for (g, first) in groups.iter().zip(&firsts) {
            if let (true, Some(c)) = (level(rules, g.y) == lv, first) {
                push(&mut row[*c], &g.cell.2);
            }
        }
        rows.push(row);
    }
    let mut leaf_row = vec![String::new(); cols.len()];
    for cell in &leaves {
        if let Some(c) = column_of(cell, cols, false) {
            push(&mut leaf_row[c], &cell.2);
        }
    }
    if leaf_row.iter().any(|c| !c.is_empty()) {
        rows.push(leaf_row);
    }
    Some(rows)
}
