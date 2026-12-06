// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Reading order recovery, multi-column stream separation, and structured DocBlock generation.

use super::*;
use super::structural_tests_common::*;

    #[test]
    fn ordered_list_item_gets_numbered_prefix() {
        let out = format_structured_line(
            &LineRole::List { depth: 0, ordered: true, ordinal: 3 },
            "Third item",
        );
        assert_eq!(out, "3. Third item");
    }

    #[test]
    fn nested_list_item_is_indented() {
        let out = format_structured_line(
            &LineRole::List { depth: 2, ordered: false, ordinal: 1 },
            "Deep item",
        );
        assert_eq!(out, "    - Deep item");
    }

    #[test]
    fn body_role_passes_text_through_unchanged() {
        let out = format_structured_line(&LineRole::Body, "Just a paragraph.");
        assert_eq!(out, "Just a paragraph.");
    }

    // -- end-to-end: render_cluster now emits structural Markdown --------------

    #[test]
    fn render_cluster_emits_heading_and_list_markdown() {
        let lines = vec![
            one_span_line("Document Title", 20.0, false), // body ~10 -> 2.0x -> H1
            one_span_line("First paragraph of body text.", 10.0, false),
            bulleted_line("-"),
            bulleted_line("-"),
        ];
        let md = render_cluster(&lines, None);
        assert!(md.contains("# Document Title"), "got:\n{md}");
        assert!(md.contains("- Item text"), "got:\n{md}");
        assert!(
            !md.contains("**Document Title**"),
            "heading text must not be redundantly bold-wrapped, got:\n{md}"
        );
    }

    /// Lay `lines` out top-down at a fixed pitch and return the rendered
    /// heading lines.
    fn rendered_headings(lines: Vec<Vec<Span>>) -> Vec<String> {
        let ys: Vec<f64> = (0..lines.len()).map(|i| 700.0 - 30.0 * i as f64).collect();
        rendered_headings_at(lines, &ys)
    }

    /// [`rendered_headings`] with an explicit baseline per line.
    fn rendered_headings_at(mut lines: Vec<Vec<Span>>, ys: &[f64]) -> Vec<String> {
        for (line, &y) in lines.iter_mut().zip(ys) {
            for s in line.iter_mut() {
                s.y = y;
            }
        }
        let md = render_cluster(&lines, None);
        md.lines().filter(|l| l.starts_with('#')).map(str::to_string).collect()
    }

    /// An 18pt title, 14pt bold sections and a 12pt bold subsection over a 10pt
    /// body render as H1 / H2 / H3. The 14pt bold section used to pass the
    /// bold H1 rule and render at the title's level.
    #[test]
    fn render_cluster_keeps_relative_heading_levels() {
        let mut lines = vec![one_span_line("Annual Report", 18.0, true)];
        for (heading, body) in [("Scope", "Scope body text here."), ("Method", "Method body text.")] {
            lines.push(one_span_line(heading, 14.0, true));
            lines.push(one_span_line(body, BODY, false));
            lines.push(one_span_line("More plain body text.", BODY, false));
        }
        lines.push(one_span_line("Detail", 12.0, true));
        lines.push(one_span_line("Detail body text.", BODY, false));
        assert_eq!(
            rendered_headings(lines),
            vec!["# Annual Report", "## Scope", "## Method", "### Detail"]
        );
    }

    /// Levels do not depend on what else is on the page: a later page that
    /// carries only 14pt bold sections (no title) still renders them as H2, the
    /// same level they have on the title page, so a multi-page outline stays
    /// consistent.
    #[test]
    fn section_level_is_the_same_on_a_page_without_the_title() {
        let lines = vec![
            one_span_line("Results", 14.0, true),
            one_span_line("Results body text here.", BODY, false),
            one_span_line("More plain body text.", BODY, false),
            one_span_line("Discussion", 14.0, true),
            one_span_line("Discussion body text.", BODY, false),
        ];
        assert_eq!(rendered_headings(lines), vec!["## Results", "## Discussion"]);
    }

    /// A bilingual title's translation line is rendered as body text and must
    /// not shift the following section heading's level.
    #[test]
    fn bilingual_title_translation_does_not_shift_section_level() {
        let lines = vec![
            one_span_line("Annual Report", 18.0, true),
            one_span_line("Bao Cao Thuong Nien", 16.0, false),
            one_span_line("Opening body text here.", BODY, false),
            one_span_line("More plain body text.", BODY, false),
            one_span_line("Scope", 14.0, true),
            one_span_line("Scope body text here.", BODY, false),
        ];
        // The translation sits one line of leading under the title.
        let ys = [700.0, 680.0, 650.0, 620.0, 590.0, 560.0];
        assert_eq!(rendered_headings_at(lines, &ys), vec!["# Annual Report", "## Scope"]);
    }

    /// A page whose only headings are H3-sized keeps them at H3: levels are
    /// never promoted to fill an empty H1/H2.
    #[test]
    fn render_cluster_never_promotes_a_lone_deep_heading() {
        let lines = vec![
            one_span_line("Detail", 12.0, true),
            one_span_line("Body text one.", BODY, false),
            one_span_line("Body text two.", BODY, false),
        ];
        assert_eq!(rendered_headings(lines), vec!["### Detail"]);
    }
