// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Filled rectangles and their colours, as a bar chart and its legend paint
//! them. All content streams are synthetic.

use super::fills::{FillRect, FillTracker};
use super::*;

fn walk(content: &str) -> Vec<FillRect> {
    let ops = Content::decode(content.as_bytes()).expect("synthetic stream decodes").operations;
    let mut t = FillTracker::default();
    for op in &ops {
        t.observe(op, &Mtx::ID);
    }
    t.rects
}

#[test]
fn a_filled_rectangle_keeps_its_colour() {
    let r = walk("0 0.33 0.55 rg 10 20 30 8 re f");
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!((r[0].x0, r[0].y0, r[0].x1, r[0].y1), (10.0, 20.0, 40.0, 28.0));
    let same = walk("0 0.33 0.55 rg 100 20 6 6 re f");
    let other = walk("0.7 0.75 0.85 rg 100 20 6 6 re f");
    assert_eq!(r[0].colour, same[0].colour, "one colour twice is one series");
    assert_ne!(r[0].colour, other[0].colour, "two colours are two series");
}

#[test]
fn a_rectangle_drawn_as_a_closed_line_path_is_a_rectangle() {
    let r = walk("0.2 g 10 20 m 40 20 l 40 28 l 10 28 l h f");
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!((r[0].x0, r[0].y0, r[0].x1, r[0].y1), (10.0, 20.0, 40.0, 28.0));
}

#[test]
fn shapes_that_are_not_filled_rectangles_are_not_kept() {
    assert!(walk("0.2 g 10 20 m 40 20 l 25 40 l h f").is_empty(), "a triangle");
    assert!(walk("0.2 g 10 20 m 40 20 l 50 28 l 20 28 l h f").is_empty(), "a parallelogram");
    assert!(walk("0.2 g 10 20 m 40 20 40 28 10 28 c h f").is_empty(), "a curve");
    assert!(walk("0.2 G 10 20 30 8 re S").is_empty(), "a stroked frame");
    assert!(walk("0.2 g 10 20 30 8 re n").is_empty(), "a discarded path");
    assert!(walk("1 g 10 20 30 8 re f").is_empty(), "paper white");
    assert!(walk("0 0 0 0 k 10 20 30 8 re f").is_empty(), "no ink");
}

#[test]
fn saving_and_restoring_state_restores_the_fill_colour() {
    let r = walk("0.2 g q 0.8 g 0 0 5 5 re f Q 0 10 5 5 re f");
    assert_eq!(r.len(), 2);
    assert_ne!(r[0].colour, r[1].colour, "Q restores the outer colour");
    assert_eq!(r[1].colour, walk("0.2 g 0 0 5 5 re f")[0].colour);
}

#[test]
fn a_pattern_fill_has_no_colour_to_match() {
    assert!(walk("/Pattern cs /P0 scn 10 20 30 8 re f").is_empty());
    assert!(walk("/Pattern cs 0.2 0.4 0.6 /P0 scn 10 20 30 8 re f").is_empty(), "an uncoloured pattern");
    assert_eq!(walk("/CS0 cs 0.1 0.2 0.3 scn 10 20 30 8 re f").len(), 1, "a named space with plain components");
}
