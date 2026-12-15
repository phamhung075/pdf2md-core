// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Visible-box geometry: which runs, rules and boxes a page shows. Synthetic.

use super::*;

const BOX: BoxRect = (0.0, 0.0, 300.0, 300.0);

fn run(text: &str, x: f64, y: f64, advance: f64, vertical: bool) -> Span {
    Span {
        text: text.to_string(),
        x,
        y,
        size: 10.0,
        advance,
        word_advance: advance,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: vertical,
    }
}

fn empty_walk(spans: Vec<Span>) -> GlyphWalk {
    GlyphWalk {
        spans,
        occluders: Vec::new(),
        underline_segs: Vec::new(),
        vertical_segs: Vec::new(),
        cell_rects: Vec::new(),
        ink: Vec::new(),
        framed: Vec::new(),
        fills: Vec::new(),
        vertical_up_chars: 0,
        vertical_down_chars: 0,
    }
}

fn page_doc(media: [f64; 4], crop: Option<[f64; 4]>) -> (Document, ObjectId) {
    let mut doc = Document::with_version("1.7");
    let rect = |r: [f64; 4]| Object::Array(r.iter().map(|v| Object::Real(*v as f32)).collect());
    let mut page = Dictionary::new();
    page.set(b"Type", Object::Name(b"Page".to_vec()));
    page.set(b"MediaBox", rect(media));
    if let Some(c) = crop {
        page.set(b"CropBox", rect(c));
    }
    let id = doc.add_object(Object::Dictionary(page));
    (doc, id)
}

#[test]
fn crop_box_is_clipped_to_the_media_box() {
    let (doc, id) = page_doc([0.0, 0.0, 300.0, 300.0], Some([-20.0, -20.0, 320.0, 320.0]));
    assert_eq!(visible_box(&doc, id, &Mtx::ID), Some(BOX));
}

#[test]
fn visible_box_follows_the_initial_transform() {
    let (doc, id) = page_doc([0.0, 0.0, 600.0, 300.0], Some([300.0, 0.0, 600.0, 300.0]));
    // `/Rotate 90` maps the crop box onto (0, 0)–(300, 300).
    let quarter = Mtx::from_parts(0.0, -1.0, 1.0, 0.0, 0.0, 600.0);
    assert_eq!(visible_box(&doc, id, &quarter), Some(BOX));
    assert_eq!(visible_box(&doc, id, &Mtx::ID), Some((300.0, 0.0, 600.0, 300.0)));
}

#[test]
fn a_facing_page_line_ending_at_the_gutter_is_off_the_page() {
    // Its last glyph's box ends just past the edge; its centre does not.
    assert!(!span_on_page(&run("words", -50.0, 100.0, 50.5, false), BOX));
    assert!(span_on_page(&run("words", -50.0, 100.0, 56.0, false), BOX));
}

#[test]
fn glyphs_rising_into_the_box_from_a_baseline_below_it_are_on_the_page() {
    assert!(span_on_page(&run("Footer", 40.0, -2.5, 30.0, false), BOX));
    assert!(!span_on_page(&run("Slug", 40.0, -9.0, 30.0, false), BOX));
}

#[test]
fn a_vertical_run_reading_down_into_the_box_is_on_the_page() {
    // Origin above the top edge, glyphs running down into the page.
    assert!(span_on_page(&run("Sideways", 150.0, 340.0, 80.0, true), BOX));
    // A spine label beside the right edge, wholly off the page.
    assert!(!span_on_page(&run("Spine", 310.0, 150.0, 40.0, true), BOX));
}

#[test]
fn clip_drops_rules_boxes_and_fills_wholly_off_the_page() {
    let mut walk = empty_walk(Vec::new());
    walk.underline_segs = vec![(100.0, 20.0, 280.0), (100.0, 320.0, 580.0), (100.0, 20.0, 580.0)];
    walk.vertical_segs = vec![(150.0, 20.0, 280.0), (450.0, 20.0, 280.0)];
    walk.cell_rects = vec![(20.0, 20.0, 80.0, 40.0), (320.0, 20.0, 380.0, 40.0)];
    walk.ink = vec![InkBox { x0: 20.0, y0: 20.0, x1: 80.0, y1: 40.0 }, InkBox { x0: 320.0, y0: 20.0, x1: 380.0, y1: 40.0 }];
    let mut fills = fills::FillTracker::default();
    let ops = Content::decode(b"0.5 g 20 20 60 20 re f 320 20 60 20 re f").expect("synthetic stream").operations;
    for op in &ops {
        fills.observe(op, &Mtx::ID);
    }
    walk.fills = fills.rects;
    assert_eq!(walk.fills.len(), 2);
    clip_walk_to_box(&mut walk, BOX);
    // A rule across the whole spread is partly on the page: it stays.
    assert_eq!(walk.underline_segs, vec![(100.0, 20.0, 280.0), (100.0, 20.0, 580.0)]);
    assert_eq!(walk.vertical_segs, vec![(150.0, 20.0, 280.0)]);
    assert_eq!(walk.cell_rects, vec![(20.0, 20.0, 80.0, 40.0)]);
    assert_eq!(walk.ink.len(), 1);
    assert_eq!(walk.fills.len(), 1);
    assert_eq!(walk.fills[0].x0, 20.0);
}

#[test]
fn a_cover_still_hides_only_the_runs_drawn_before_it_after_clipping() {
    // Drawn: an off-page run, run A, a white cover over A and B, then run B.
    let spans = vec![
        run("Hidden", 400.0, 100.0, 30.0, false),
        run("Placeholder", 40.0, 100.0, 50.0, false),
        run("Caption", 40.0, 100.5, 50.0, false),
    ];
    let mut walk = empty_walk(spans);
    walk.occluders = vec![Occluder { rect: (30.0, 90.0, 120.0, 120.0), before: 2 }];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 1);
    let mut spans = walk.spans;
    drop_occluded(&mut spans, &walk.occluders);
    let texts: Vec<&str> = spans.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, vec!["Caption"]);
}

#[test]
fn a_ruled_row_across_the_edge_keeps_its_off_page_cell() {
    // A table set past the right edge: its row rule runs from the page into
    // the margin beyond, under the cell drawn there.
    // The table stays mostly on the page.
    let mut walk = empty_walk(vec![run("Label", 200.0, 100.0, 30.0, false), run("9,909", 320.0, 100.0, 25.0, false)]);
    walk.underline_segs = vec![(95.0, 150.0, 360.0)];
    clip_walk_to_box(&mut walk, BOX);
    assert_eq!(walk.spans.len(), 2, "{:?}", walk.spans);
    // A drawn cell across the edge holds its run the same way.
    let mut walk = empty_walk(vec![run("Ledger", 310.0, 100.0, 30.0, false)]);
    walk.cell_rects = vec![(200.0, 90.0, 340.0, 115.0)];
    clip_walk_to_box(&mut walk, BOX);
    assert_eq!(walk.spans.len(), 1);
}

#[test]
fn a_ruled_row_across_the_gutter_of_a_spread_keeps_its_facing_cells_off_the_page() {
    // A table set across both pages of a spread: its row rule runs as far
    // into the facing page as on this one, so the facing half is that page's.
    let mut walk = empty_walk(vec![run("Label", 40.0, 100.0, 30.0, false), run("9,909", 420.0, 100.0, 25.0, false)]);
    walk.underline_segs = vec![(95.0, 30.0, 570.0)];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 1, "{:?}", walk.spans);
    // A drawn cell reaching far past the edge does not hold its run either.
    let mut walk = empty_walk(vec![run("Ledger", 310.0, 100.0, 30.0, false)]);
    walk.cell_rects = vec![(290.0, 90.0, 360.0, 115.0)];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 1, "{:?}", walk.spans);
}

#[test]
fn a_ruled_table_on_the_facing_page_is_off_the_page() {
    // The facing page's own rules do not cross the edge, nor does a rule
    // across the edge that is far from the run's baseline.
    let mut walk = empty_walk(vec![run("9,909", 360.0, 100.0, 25.0, false), run("8,808", 360.0, 60.0, 25.0, false)]);
    walk.underline_segs = vec![(95.0, 330.0, 560.0), (20.0, 100.0, 390.0)];
    walk.cell_rects = vec![(340.0, 50.0, 400.0, 75.0)];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 2);
}

#[test]
fn a_spine_label_beside_a_rule_across_the_edge_is_off_the_page() {
    // A cover rule running round the spine does not make the spine's
    // sideways title part of the front cover.
    let mut walk = empty_walk(vec![run("Spine", 310.0, 100.0, 40.0, true)]);
    walk.underline_segs = vec![(100.0, 180.0, 350.0)];
    walk.cell_rects = vec![(180.0, 50.0, 350.0, 160.0)];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 1);
}

#[test]
fn a_cell_across_the_edge_holds_only_the_runs_of_its_own_row() {
    // The row below the crossing cell sets its value on the facing page.
    let mut walk = empty_walk(vec![run("8,808", 310.0, 60.0, 25.0, false)]);
    walk.cell_rects = vec![(200.0, 90.0, 340.0, 115.0)];
    assert_eq!(clip_walk_to_box(&mut walk, BOX), 1, "{:?}", walk.spans);
}
