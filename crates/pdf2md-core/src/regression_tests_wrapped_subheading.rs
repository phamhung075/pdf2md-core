//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

//! A bold figure title one size class above the body (an H3) wraps onto a
//! second line that opens in lowercase. The second line is the title's own
//! continuation, not a separate bold paragraph: the title stays one heading.
//! All content is synthetic.

use super::regression_tests_charts::{convert, heading_lines, Page};

const TITLE: f64 = 9.0;
const TEXT: f64 = 7.0;
const PITCH: f64 = 10.0;

const NOTE: &str = "Champ : personnes ayant un emploi et vivant en logement ordinaire au cours de l'annee.";

fn wrapped_title_page(second: &str) -> Page {
    let mut p = Page::default();
    p.text(true, TITLE, 42.0, 700.0, "Cotisants, retraites et rapport demographique");
    p.text(true, TITLE, 42.0, 700.0 - PITCH, second);
    let mut y = 670.0;
    for _ in 0..14 {
        p.text(false, TEXT, 42.0, y, NOTE);
        y -= 9.0;
    }
    p
}

#[test]
fn a_wrapped_lowercase_continuation_stays_in_its_subheading() {
    let md = convert(&wrapped_title_page("tous regimes de 2004 a 2017"));
    assert_eq!(
        heading_lines(&md),
        vec!["### Cotisants, retraites et rapport demographique tous regimes de 2004 a 2017"],
        "the wrapped title must stay one heading:\n{md}"
    );
}

#[test]
fn a_lowercase_body_line_under_a_subheading_is_not_pulled_in() {
    // The same title followed directly by a lowercase line in the *body* size
    // and weight: that line is text, not the title's continuation.
    let mut p = Page::default();
    p.text(true, TITLE, 42.0, 700.0, "Cotisants, retraites et rapport demographique");
    let mut y = 700.0 - PITCH;
    for _ in 0..14 {
        p.text(false, TEXT, 42.0, y, "en millions, champ : ensemble des regimes de retraite obligatoires");
        y -= 9.0;
    }
    let md = convert(&p);
    assert_eq!(heading_lines(&md), vec!["### Cotisants, retraites et rapport demographique"], "{md}");
}

#[test]
fn a_bold_lowercase_line_of_another_size_or_far_below_is_not_pulled_in() {
    // A bold 7pt unit line directly under the title, and (on another page
    // shape) a bold title-size lowercase line a whole block below it: neither
    // is the title wrapped.
    let mut p = Page::default();
    p.text(true, TITLE, 42.0, 700.0, "Cotisants, retraites et rapport demographique");
    p.text(true, TEXT, 42.0, 700.0 - PITCH, "en millions de personnes");
    let mut y = 670.0;
    for _ in 0..14 {
        p.text(false, TEXT, 42.0, y, NOTE);
        y -= 9.0;
    }
    let md = convert(&p);
    assert_eq!(heading_lines(&md), vec!["### Cotisants, retraites et rapport demographique"], "{md}");

    let mut p = Page::default();
    p.text(true, TITLE, 42.0, 700.0, "Cotisants, retraites et rapport demographique");
    p.text(true, TITLE, 42.0, 640.0, "tous regimes de 2004 a 2017");
    let mut y = 620.0;
    for _ in 0..14 {
        p.text(false, TEXT, 42.0, y, NOTE);
        y -= 9.0;
    }
    let md = convert(&p);
    assert!(heading_lines(&md).iter().all(|h| !h.contains("tous regimes")), "{md}");
}

#[test]
fn a_regular_weight_lead_paragraph_does_not_pull_in_its_next_line() {
    // A 13pt regular-weight lead paragraph over 10pt text grades as an H2 on
    // size alone; its lowercase second line is the sentence running on, not a
    // wrapped title, and stays out of the heading.
    let mut p = Page::default();
    p.text(false, 13.0, 36.0, 700.0, "Manufacturing output rose in October, while mining output decreased and the index for");
    p.text(false, 13.0, 36.0, 685.0, "utilities fell sharply. Manufacturing output excluding motor vehicles edged down.");
    let mut y = 660.0;
    for _ in 0..14 {
        p.text(false, 10.0, 36.0, y, "Capacity utilization for the industrial sector moved down in the month to its level");
        y -= 12.0;
    }
    let md = convert(&p);
    assert!(heading_lines(&md).iter().all(|h| !h.contains("utilities")), "{md}");
}

/// A bold title-size block whose first line opens uppercase (a heading on its
/// own) and whose later lines open lowercase, over a page of notes.
fn bold_block_page(lines: &[&str]) -> Page {
    let mut p = Page::default();
    let mut y = 700.0;
    for l in lines {
        p.text(true, TITLE, 42.0, y, l);
        y -= PITCH;
    }
    y -= 2.0 * PITCH;
    for _ in 0..14 {
        p.text(false, TEXT, 42.0, y, NOTE);
        y -= 9.0;
    }
    p
}

#[test]
fn a_title_wrapped_over_three_lines_stays_one_heading() {
    // The third line sits directly under the second, not under the first: the
    // wrap must follow the title down line by line.
    let md = convert(&bold_block_page(&[
        "Cotisants, retraites et rapport demographique",
        "tous regimes de base et complementaires",
        "de 2004 a 2017",
    ]));
    assert_eq!(
        heading_lines(&md),
        vec!["### Cotisants, retraites et rapport demographique tous regimes de base et complementaires de 2004 a 2017"],
        "{md}"
    );
}

#[test]
fn a_bold_lead_paragraph_is_not_absorbed_into_one_heading() {
    // A bold key-message paragraph in the title size: its first line grades a
    // heading, but a title wraps over a few lines at most, so its lowercase
    // lines further down are not all pulled into that heading.
    let md = convert(&bold_block_page(&[
        "Les regimes de retraite ont verse des pensions",
        "a plus de seize millions de retraites dont une",
        "majorite de femmes et une part croissante de",
        "pensionnes residant a l'etranger depuis la reforme",
        "engagee au cours de la decennie precedente",
    ]));
    let heads = heading_lines(&md);
    assert!(heads.iter().all(|h| !h.contains("pensionnes residant")), "{md}");
    assert!(heads.iter().all(|h| !h.contains("engagee au cours")), "{md}");
}

#[test]
fn a_sentence_break_inside_a_lowercase_line_ends_the_heading() {
    // A wrapped title never holds a sentence break: a lowercase line that ends
    // one sentence and starts the next is the paragraph running on.
    let md = convert(&bold_block_page(&[
        "Les regimes de retraite ont verse des pensions",
        "en hausse. Les cotisations ont progresse sur",
        "la periode comme les annees precedentes",
    ]));
    assert!(heading_lines(&md).iter().all(|h| !h.contains("en hausse")), "{md}");
}

#[test]
fn a_title_wrapped_after_its_colon_onto_a_year_range_stays_one_heading() {
    // A table title wraps after its colon onto a line that opens with a year:
    // the line still opens lowercase where it has letters, and is the same
    // title, not a second heading.
    let md = convert(&bold_block_page(&[
        "Income Distribution Measures Using Equivalence-Adjusted Income:",
        "2022 and 2023",
    ]));
    assert_eq!(
        heading_lines(&md),
        vec!["### Income Distribution Measures Using Equivalence-Adjusted Income: 2022 and 2023"],
        "{md}"
    );
}
