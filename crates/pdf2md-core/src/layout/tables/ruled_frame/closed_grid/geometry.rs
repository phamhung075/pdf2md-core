// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The geometry of a drawn grid: which rules belong together, where the grid
//! lines lie, and which cells the rules bound. See [`super`].

use super::super::t;
use crate::layout::glyph_stream::InkBox;

/// A rule piece `(position, from, to)`: y and an x-extent for a horizontal
/// rule, x and a y-extent for a vertical one.
pub(super) type Rule = (f64, f64, f64);

/// Pieces at positions this close are drawn on one grid line (the two strokes
/// of a double rule, a stroke recorded by its edge and by its centre).
const LINE_TOL_PT: f64 = 3.0;
/// Collinear pieces no further apart than this are one rule (the joint where a
/// crossing stroke interrupts it, the white seam between painted cells); two
/// rules meet when they come this close.
const JOINT_TOL_PT: f64 = 4.0;
/// Shorter pieces are marks (a tick, a hyphen, a check box), not rules.
const MIN_RULE_PT: f64 = 5.0;
/// A cell side is drawn when rules cover at least this fraction of it.
const MIN_SIDE_COVERAGE: f64 = 0.8;
/// A page with more pieces than this is a drawing.
const MAX_PIECES: usize = 4000;
/// More grid lines than this in one direction is a drawing, not a table.
const MAX_GRID_LINES: usize = 120;
/// An outer side drawn without a rule is stated by at least this many rules
/// ending on it: the row rules for a left or right side ...
const MIN_ROW_RULES_ON_SIDE: usize = 3;
/// ... and the column rules for a top or bottom side.
const MIN_COL_RULES_ON_SIDE: usize = 2;
/// This many row rules running on past the outermost column rule, each by more
/// than [`MIN_OPEN_COLUMN_PT`], leave a column of the table open.
const MIN_RULES_PAST_SIDE: usize = 2;
const MIN_OPEN_COLUMN_PT: f64 = 12.0;

/// A connected set of rules read as rows and columns. Row 0 is the top row.
#[derive(Clone, Debug)]
pub(super) struct Grid {
    /// Column lines, left to right.
    pub xs: Vec<f64>,
    /// Row lines, top to bottom (descending y).
    pub ys: Vec<f64>,
    /// The cell holding each unit square (`row * ncols + col`), `None` where
    /// the rules leave the square open to the outside.
    cell_of: Vec<Option<usize>>,
    pub cells: Vec<Cell>,
    /// The drawn column each column lies in: itself, unless
    /// [`Grid::with_columns`] parted it.
    pub drawn_col: Vec<usize>,
}

/// A cell the rules bound: one unit square, or several with no rule drawn
/// between them (a spanning cell).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cell {
    pub row0: usize,
    pub row1: usize,
    pub col0: usize,
    pub col1: usize,
    /// The unit squares fill the cell's bounding box.
    pub rectangular: bool,
}

impl Grid {
    pub fn nrows(&self) -> usize {
        self.ys.len() - 1
    }

    pub fn ncols(&self) -> usize {
        self.xs.len() - 1
    }

    /// The unit square holding the point, if it lies inside the grid.
    pub fn square_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let col = self.xs.windows(2).position(|w| x >= w[0] && x < w[1])?;
        let row = self.ys.windows(2).position(|w| y <= w[0] && y > w[1])?;
        Some((row, col))
    }

    /// The grid with its drawn columns parted at the given `(column, x)`.
    pub fn with_columns(&self, at: &[(usize, f64)]) -> Grid {
        let mut xs = self.xs.clone();
        xs.extend(at.iter().map(|(_, x)| *x));
        xs.sort_by(f64::total_cmp);
        let drawn_col: Vec<usize> = (0..self.ncols()).flat_map(|c| std::iter::repeat_n(c, 1 + at.iter().filter(|(k, _)| *k == c).count())).collect();
        let first = |c: usize| drawn_col.iter().position(|&d| d == c).unwrap_or(c);
        let last = |c: usize| drawn_col.iter().rposition(|&d| d == c).unwrap_or(c);
        Grid {
            xs,
            ys: self.ys.clone(),
            cell_of: (0..self.nrows()).flat_map(|r| drawn_col.iter().map(move |&c| self.cell_at(r, c))).collect(),
            cells: self.cells.iter().map(|k| Cell { col0: first(k.col0), col1: last(k.col1), ..*k }).collect(),
            drawn_col,
        }
    }

    pub fn cell_at(&self, row: usize, col: usize) -> Option<usize> {
        self.cell_of[row * self.ncols() + col]
    }
}

/// A closed grid holding a table, known before the page's lines are taken
/// apart.
#[derive(Clone, Debug)]
pub(crate) struct TableArea {
    pub(super) grid: Grid,
}

impl TableArea {
    /// The grid's x-extent when the baseline `y` runs through it.
    pub(crate) fn across(&self, y: f64) -> Option<(f64, f64)> {
        let Grid { xs, ys, .. } = &self.grid;
        (y <= ys[0] && y >= ys[ys.len() - 1]).then(|| (xs[0], xs[xs.len() - 1]))
    }

    /// Is the painted box one of the grid's rules or cells (every side on a
    /// grid line)?
    pub(crate) fn draws(&self, b: &InkBox) -> bool {
        let on = |at: &[f64], p: f64| at.iter().any(|a| (a - p).abs() <= LINE_TOL_PT);
        let Grid { xs, ys, .. } = &self.grid;
        on(xs, b.x0) && on(xs, b.x1) && on(ys, b.y0) && on(ys, b.y1)
    }
}

/// Join collinear pieces that overlap or meet into whole rules.
fn merge(pieces: impl Iterator<Item = Rule>) -> Vec<Rule> {
    let mut sorted: Vec<Rule> = pieces
        .filter(|r| r.0.is_finite() && r.1.is_finite() && r.2.is_finite())
        .map(|(p, a, b)| (p, a.min(b), a.max(b)))
        .collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut out: Vec<Rule> = Vec::new();
    for (p, a, b) in sorted {
        match out.iter_mut().find(|r| (r.0 - p).abs() <= 1.0 && a <= r.2 + JOINT_TOL_PT) {
            Some(r) => r.2 = r.2.max(b),
            None => out.push((p, a, b)),
        }
    }
    out.retain(|r| r.2 - r.1 >= MIN_RULE_PT);
    out
}

fn meet(h: &Rule, v: &Rule) -> bool {
    (h.1 - JOINT_TOL_PT..=h.2 + JOINT_TOL_PT).contains(&v.0) && (v.1 - JOINT_TOL_PT..=v.2 + JOINT_TOL_PT).contains(&h.0)
}

/// The sets of rules connected through their crossings, as `(horizontals,
/// verticals)`.
fn components(h: &[Rule], v: &[Rule]) -> Vec<(Vec<Rule>, Vec<Rule>)> {
    let n = h.len();
    let mut seen = vec![false; n + v.len()];
    let mut out = Vec::new();
    for seed in 0..n {
        if std::mem::replace(&mut seen[seed], true) {
            continue;
        }
        let (mut hs, mut vs, mut todo) = (Vec::new(), Vec::new(), vec![seed]);
        while let Some(i) = todo.pop() {
            let range = if i < n { n..n + v.len() } else { 0..n };
            for j in range {
                let touches = if i < n { meet(&h[i], &v[j - n]) } else { meet(&h[j], &v[i - n]) };
                if touches && !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                }
            }
            if i < n {
                hs.push(h[i]);
            } else {
                vs.push(v[i - n]);
            }
        }
        out.push((hs, vs));
    }
    out
}

/// The grid lines the rules lie on, ascending.
fn grid_lines(rules: &[Rule]) -> Vec<f64> {
    let mut at: Vec<f64> = rules.iter().map(|r| r.0).collect();
    at.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64, usize)> = Vec::new();
    for p in at {
        match out.last_mut() {
            Some((first, sum, n)) if p - *first <= LINE_TOL_PT => {
                *sum += p;
                *n += 1;
            }
            _ => out.push((p, p, 1)),
        }
    }
    out.into_iter().map(|(_, sum, n)| sum / n as f64).collect()
}

/// Is the stretch `a..b` of the grid line at `p` drawn?
fn drawn(rules: &[Rule], p: f64, a: f64, b: f64) -> bool {
    let mut parts: Vec<(f64, f64)> = rules
        .iter()
        .filter(|r| (r.0 - p).abs() <= LINE_TOL_PT && r.2 > a && r.1 < b)
        .map(|r| (r.1.max(a), r.2.min(b)))
        .collect();
    parts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut covered, mut end) = (0.0, a);
    for (x0, x1) in parts {
        covered += (x1 - x0.max(end)).max(0.0);
        end = end.max(x1);
    }
    covered >= MIN_SIDE_COVERAGE * (b - a)
}

/// An outer side no rule draws, stated by the rules that run out to it: at
/// least `min` of the crossing `rules` (as `ends` gives them) end together
/// beyond the outermost grid line `edge`. Returns the rule closing that side.
fn stated_side(rules: &[Rule], edge: f64, outward: f64, min: usize) -> Option<Rule> {
    let end = |r: &Rule| if outward < 0.0 { r.1 } else { r.2 };
    let far = rules.iter().map(end).max_by(|a, b| (outward * a).total_cmp(&(outward * b)))?;
    if outward * (far - edge) <= LINE_TOL_PT {
        return None;
    }
    let on_side: Vec<f64> = rules.iter().filter(|r| (end(r) - far).abs() <= LINE_TOL_PT).map(|r| r.0).collect();
    if grid_lines(&on_side.iter().map(|&p| (p, 0.0, 0.0)).collect::<Vec<_>>()).len() < min {
        return None;
    }
    let lo = on_side.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = on_side.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Some((far, lo, hi))
}

/// Do row rules run on past the outermost column rules `left` and `right`?
/// The table then has an outer column no rule closes.
fn open_beside(hs: &[Rule], left: f64, right: f64) -> bool {
    let past = |open: &dyn Fn(&&Rule) -> bool| hs.iter().filter(open).count() >= MIN_RULES_PAST_SIDE;
    past(&|r| left - r.1 > MIN_OPEN_COLUMN_PT) || past(&|r| r.2 - right > MIN_OPEN_COLUMN_PT)
}

/// Close the sides of the rule set that its crossing rules state without a
/// stroke (a table drawn with no left border, or with the rule above its
/// header left out).
fn close_sides(hs: &mut Vec<Rule>, vs: &mut Vec<Rule>) {
    let span = |r: &[Rule]| {
        let at = r.iter().map(|r| r.0);
        (at.clone().fold(f64::INFINITY, f64::min), at.fold(f64::NEG_INFINITY, f64::max))
    };
    let (left, right) = span(vs);
    let sides = [
        stated_side(hs, left, -1.0, MIN_ROW_RULES_ON_SIDE),
        stated_side(hs, right, 1.0, MIN_ROW_RULES_ON_SIDE),
    ];
    // Column rules alone state no outer side: one of the two must be drawn.
    if sides.iter().flatten().count() == 1 {
        vs.extend(sides.into_iter().flatten());
    }
    let (left, right) = span(vs);
    let (bottom, top) = span(hs);
    for (edge, outward) in [(bottom, -1.0), (top, 1.0)] {
        if let Some((y, _, _)) = stated_side(vs, edge, outward, MIN_COL_RULES_ON_SIDE) {
            hs.push((y, left, right));
            // The outer sides run on to the closed end.
            for x in [left, right] {
                vs.push((x, edge.min(y), edge.max(y)));
            }
        }
    }
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Read one connected rule set as a grid, or `None` when it has no cells in
/// two directions.
fn grid_of(mut hs: Vec<Rule>, mut vs: Vec<Rule>) -> Option<Grid> {
    if hs.len() < 2 || vs.len() < 2 {
        return None;
    }
    close_sides(&mut hs, &mut vs);
    let xs = grid_lines(&vs);
    let mut ys = grid_lines(&hs);
    ys.reverse();
    if xs.len() < 2 || ys.len() < 2 || xs.len() > MAX_GRID_LINES || ys.len() > MAX_GRID_LINES {
        return None;
    }
    if open_beside(&hs, xs[0], xs[xs.len() - 1]) {
        return None;
    }
    let (nrows, ncols) = (ys.len() - 1, xs.len() - 1);
    // Unit squares with no rule drawn between them are one cell; square index
    // `outside` stands for the page around the grid.
    let outside = nrows * ncols;
    let mut parent: Vec<usize> = (0..=outside).collect();
    let mut join = |a: usize, b: usize| {
        let (a, b) = (find(&mut parent, a), find(&mut parent, b));
        parent[a] = b;
    };
    for r in 0..nrows {
        for c in 0..=ncols {
            if !drawn(&vs, xs[c], ys[r + 1], ys[r]) {
                let west = if c == 0 { outside } else { r * ncols + c - 1 };
                join(west, if c == ncols { outside } else { r * ncols + c });
            }
        }
    }
    for c in 0..ncols {
        for r in 0..=nrows {
            if !drawn(&hs, ys[r], xs[c], xs[c + 1]) {
                let north = if r == 0 { outside } else { (r - 1) * ncols + c };
                join(north, if r == nrows { outside } else { r * ncols + c });
            }
        }
    }
    let open = find(&mut parent, outside);
    let mut roots: Vec<usize> = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut sizes: Vec<usize> = Vec::new();
    let mut cell_of = vec![None; outside];
    for (i, slot) in cell_of.iter_mut().enumerate() {
        let root = find(&mut parent, i);
        if root == open {
            continue;
        }
        let (r, c) = (i / ncols, i % ncols);
        let k = roots.iter().position(|&x| x == root).unwrap_or_else(|| {
            roots.push(root);
            cells.push(Cell { row0: r, row1: r, col0: c, col1: c, rectangular: true });
            sizes.push(0);
            roots.len() - 1
        });
        let cell = &mut cells[k];
        (cell.row1, cell.col0, cell.col1) = (cell.row1.max(r), cell.col0.min(c), cell.col1.max(c));
        sizes[k] += 1;
        *slot = Some(k);
    }
    for (cell, size) in cells.iter_mut().zip(sizes) {
        cell.rectangular = (cell.row1 - cell.row0 + 1) * (cell.col1 - cell.col0 + 1) == size;
    }
    Some(Grid { xs, ys, cell_of, cells, drawn_col: (0..ncols).collect() })
}

/// Every grid drawn on the page by `horizontals` (`(y, x0, x1)`), `verticals`
/// (`(x, y0, y1)`) and closed boxes.
pub(super) fn drawn_grids(horizontals: &[Rule], verticals: &[Rule], boxes: &[(f64, f64, f64, f64)]) -> Vec<Grid> {
    if horizontals.len() + verticals.len() + 4 * boxes.len() > MAX_PIECES {
        return Vec::new();
    }
    let h = merge(horizontals.iter().copied().chain(boxes.iter().flat_map(|b| [(b.1, b.0, b.2), (b.3, b.0, b.2)])));
    let v = merge(verticals.iter().copied().chain(boxes.iter().flat_map(|b| [(b.0, b.1, b.3), (b.2, b.1, b.3)])));
    let grids: Vec<Grid> = components(&h, &v).into_iter().filter_map(|(hs, vs)| grid_of(hs, vs)).collect();
    t(|| {
        let shape = |g: &Grid| format!("{}x{} x={:.0?} y={:.0?}", g.nrows(), g.ncols(), g.xs, g.ys);
        format!("closed grids: {:?}", grids.iter().map(shape).collect::<Vec<_>>())
    });
    grids
}
