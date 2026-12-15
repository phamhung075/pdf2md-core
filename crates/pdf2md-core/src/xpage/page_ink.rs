// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! What a page draws above and below a table.
//!
//! A figure drawn with paths or an image leaves no trace in the page's
//! Markdown, so two tables with such a figure between them look adjacent.
//! [`PageInk`] holds the vertical extent of everything the page draws, in the
//! device space of the layout blocks, and answers whether a table opens or
//! ends its page. Rules, row shading and a thin running-head band are not
//! figures; a page background or a frame around the table reaches past the
//! table's edge and is not beside it.

use crate::layout::glyph_stream::{page_initial_transform, visible_box};
use crate::media::raster::{collect_page_ops, page_xobjects, scan_inline_images};
use crate::media::vector::collect_ink_boxes;
use crate::text_extract::{decode_page_content, MAX_PAGE_CONTENT_TOTAL};
use lopdf::{Document, ObjectId};

/// Largest distance of a continuation's first baseline from the page top, as a
/// share of the page height: the top margin and a running head.
const MAX_LEAD_SHARE: f64 = 0.2;
/// Least height, in points, of a drawing that counts as a figure. Drawn parts
/// closer to each other than this are one drawing.
const MIN_FIGURE_HEIGHT_PT: f64 = 36.0;
/// Least height, in points, of a part of a figure. Anything thinner is a rule:
/// the edge of the table or of a running head, which would join the two.
const MIN_PART_HEIGHT_PT: f64 = 3.0;

/// The vertical extents of a page and of what is drawn on it.
pub(crate) struct PageInk {
    /// Top and bottom edge of the visible page.
    top: f64,
    bottom: f64,
    /// Lower and upper edge of each painted path and placed image.
    drawn: Vec<(f64, f64)>,
}

impl PageInk {
    /// The ink of page `page_id`; `None` when the page states no box or its
    /// content cannot be read.
    pub(crate) fn of_page(doc: &Document, page_id: ObjectId) -> Option<Self> {
        let (ctm, _) = page_initial_transform(doc, page_id);
        let (_, bottom, _, top) = visible_box(doc, page_id, &ctm)?;
        let content = decode_page_content(doc, page_id).ok()?;
        let raw = doc.get_page_content_with_limit(page_id, MAX_PAGE_CONTENT_TOTAL).ok()?;
        let xobjects = page_xobjects(doc, page_id).unwrap_or_default();
        let (mut paths, mut images) = (Vec::new(), scan_inline_images(&raw, ctm));
        collect_ink_boxes(doc, &xobjects, &content, &mut paths, 0, &ctm);
        collect_page_ops(doc, &xobjects, &content, &mut images, 0, &ctm);
        let drawn = paths.iter().map(|b| (b.y0, b.y1)).chain(images.iter().map(|p| (p.y0, p.y1))).collect();
        Some(Self { top, bottom, drawn })
    }

    /// Whether a table whose first baseline is `y` opens the page: near the
    /// page top, with no figure above it.
    pub(super) fn opens_at(&self, y: f64) -> bool {
        self.top - y <= MAX_LEAD_SHARE * (self.top - self.bottom)
            && !holds_figure(self.drawn.iter().copied().filter(|d| d.0 >= y).collect())
    }

    /// Whether a table whose last baseline is `y` ends the page: no figure
    /// below it.
    pub(super) fn ends_at(&self, y: f64) -> bool {
        !holds_figure(self.drawn.iter().copied().filter(|d| d.1 <= y).collect())
    }
}

/// Whether the vertical extents `parts`, rules left out and joined where they
/// are close, hold a drawing as high as a figure.
fn holds_figure(mut parts: Vec<(f64, f64)>) -> bool {
    parts.retain(|(y0, y1)| y1 - y0 >= MIN_PART_HEIGHT_PT);
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut run: Option<(f64, f64)> = None;
    parts.into_iter().any(|(y0, y1)| {
        let joined = match run {
            Some((low, high)) if y0 - high < MIN_FIGURE_HEIGHT_PT => (low, high.max(y1)),
            _ => (y0, y1),
        };
        run = Some(joined);
        joined.1 - joined.0 >= MIN_FIGURE_HEIGHT_PT
    })
}

#[cfg(test)]
impl PageInk {
    /// A synthetic page from `bottom` to `top` with the extents `drawn`.
    pub(super) fn synthetic(bottom: f64, top: f64, drawn: &[(f64, f64)]) -> Self {
        Self { top, bottom, drawn: drawn.to_vec() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: f64 = 842.0;
    const FIRST_Y: f64 = 725.0;
    const LAST_Y: f64 = 600.0;

    fn page(drawn: &[(f64, f64)]) -> PageInk {
        PageInk::synthetic(0.0, TOP, drawn)
    }

    #[test]
    fn a_table_opens_its_page_near_the_top_only() {
        assert!(page(&[]).opens_at(FIRST_Y));
        assert!(!page(&[]).opens_at(660.0), "more than a fifth of the page stands above");
        let shifted = PageInk::synthetic(100.0, 100.0 + TOP, &[]);
        assert!(shifted.opens_at(100.0 + FIRST_Y) && !shifted.opens_at(770.0), "measured from the page box");
    }

    #[test]
    fn a_figure_beside_the_table_is_seen() {
        assert!(!page(&[(740.0, 790.0)]).opens_at(FIRST_Y));
        assert!(!page(&[(300.0, 500.0)]).ends_at(LAST_Y));
        assert!(page(&[(300.0, 500.0)]).opens_at(FIRST_Y), "below the table's top");
        assert!(page(&[(740.0, 790.0)]).ends_at(LAST_Y), "above the table's end");
    }

    #[test]
    fn small_parts_of_one_drawing_make_a_figure() {
        let bars = [(770.0, 785.0), (740.0, 750.0), (752.0, 765.0)];
        assert!(!page(&bars).opens_at(FIRST_Y));
        assert!(page(&bars[..1]).opens_at(FIRST_Y));
        // The third part is near the first, not near the one inside it.
        assert!(!page(&[(740.0, 775.0), (745.0, 750.0), (787.0, 795.0)]).opens_at(FIRST_Y));
    }

    #[test]
    fn rules_bands_and_backgrounds_are_not_figures() {
        assert!(page(&[(800.0, 801.5), (730.0, 731.0)]).opens_at(FIRST_Y), "two rules far apart");
        assert!(page(&[(780.7, 802.2), (766.2, 766.9)]).opens_at(FIRST_Y), "a head band and the table's top rule");
        assert!(page(&[(780.7, 802.2), (730.0, 735.0)]).opens_at(FIRST_Y), "two bands far apart");
        assert!(page(&[(0.0, TOP), (590.0, 740.0)]).opens_at(FIRST_Y), "background and row shading");
        assert!(page(&[(590.0, 591.0), (40.0, 41.0)]).ends_at(LAST_Y), "closing and footer rule");
        assert!(page(&[(0.0, TOP), (590.0, 612.0)]).ends_at(LAST_Y), "background and row shading");
    }

    /// A one-page document whose visible box starts at (0, 100), drawing a
    /// path, an inline image and a placed image.
    fn drawn_document() -> (Document, ObjectId) {
        use lopdf::{dictionary, Object, Stream};
        let mut doc = Document::new();
        let image = Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
                "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
            },
            vec![0],
        );
        let image_id = doc.add_object(image);
        let content = String::from(
            "60 200 100 50 re f\nq 100 0 0 40 60 300 cm BI /W 1 /H 1 /BPC 8 /CS /G ID x\nEI Q\nq 100 0 0 60 60 400 cm /Im0 Do Q"
        );
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 100.into(), 595.into(), 900.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => Object::Reference(image_id) } },
            "Contents" => Object::Reference(content_id),
        });
        (doc, page_id)
    }

    #[test]
    fn paths_and_images_are_read_in_page_space() {
        let (doc, page_id) = drawn_document();
        let ink = PageInk::of_page(&doc, page_id).expect("page with a box");
        assert_eq!((ink.bottom, ink.top), (100.0, 900.0));
        let mut drawn = ink.drawn.clone();
        drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(drawn, [(200.0, 250.0), (300.0, 340.0), (400.0, 460.0)], "path, inline image, placed image");
    }
}
