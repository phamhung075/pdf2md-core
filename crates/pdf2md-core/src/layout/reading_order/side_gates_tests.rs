// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The gates that judge a side of a cut in place give the verdict the side
//! gets once it is copied out.

use super::*;

/// `text@x` pieces, a run per piece; a piece is as wide as its characters.
fn row(y: f64, pieces: &[(&str, f64)]) -> Vec<Span> {
    let span = |&(text, x): &(&str, f64)| Span {
        text: text.to_string(),
        x,
        y,
        size: 10.0,
        advance: 5.0 * text.chars().count() as f64,
        word_advance: 5.0 * text.chars().count() as f64,
        is_bold: false,
        is_italic: false,
        is_underline: false,
        is_vertical: false,
    };
    pieces.iter().map(span).collect()
}

/// Every pair of pieces left of a cut at 100 over every pair below it, with an
/// empty side and a blank run among them.
fn pages() -> Vec<Vec<Vec<Span>>> {
    let lines: [&[(&str, f64)]; 8] = [
        &[("runs on", 10.0)],
        &[("and ends.", 10.0), (" ", 55.0)],
        &[("wrap-", 10.0), ("12", 120.0)],
        &[("Title", 10.0), ("far", 70.0)],
        &[("", 10.0), (" ", 20.0), ("low", 130.0), ("er", 145.0)],
        &[("3,50 €", 110.0), ("9 -", 150.0)],
        &[("Next", 10.0), ("a", 31.0), ("word", 120.0)],
        &[],
    ];
    let mut pages = Vec::new();
    for a in lines {
        for b in lines {
            for c in lines {
                pages.push(vec![row(700.0, a), row(688.0, b), row(676.0, c)]);
            }
        }
    }
    pages
}

/// [`wrapped_prose`] on the rows' joined text.
fn text_wraps(rows: &[Vec<Span>]) -> bool {
    let plain: Vec<String> = rows.iter().map(|r| r.iter().map(|s| s.text.as_str()).collect()).collect();
    plain.windows(2).any(|w| {
        let (a, b) = (w[0].trim_end(), w[1].trim_start());
        let sentence_end = a.ends_with(['.', '!', '?', ':', ';', ')', ']', '€', '%']);
        crate::reflow::ends_with_wrap_hyphen(a) || (!sentence_end && b.starts_with(char::is_lowercase))
    })
}

#[test]
fn a_side_is_judged_in_place_as_when_copied_out() {
    let (mut wrapped, mut unclean) = (0, 0);
    for page in pages() {
        for left in [true, false] {
            let on_side = |s: &Span| (s.x < 100.0) == left;
            let copied: Vec<Vec<Span>> =
                page.iter().map(|r| r.iter().filter(|s| on_side(s)).cloned().collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect();
            assert_eq!(side_wraps(&page, on_side), text_wraps(&copied), "{copied:?}");
            assert_eq!(sides_are_clean(&page, on_side), rows_are_clean(&copied), "{copied:?}");
            assert_eq!(side_start_spread(&page, on_side), column_start_spread(&copied), "{copied:?}");
            wrapped += usize::from(text_wraps(&copied));
            unclean += usize::from(!rows_are_clean(&copied));
        }
    }
    assert!(wrapped > 100 && unclean > 100, "{wrapped} {unclean}");
}

/// Columns the gates take must not be turned away before they are copied out.
#[test]
fn a_run_that_may_hold_columns_is_what_the_column_gates_can_take() {
    let page: Vec<Vec<Span>> = (0..8)
        .map(|i| row(700.0 - 12.0 * i as f64, &[("text that", 10.0), ("runs on", 58.0), ("12", 110.0), ("34", 150.0)]))
        .collect();
    assert!(may_hold_columns(&page, &page, |s| s.x < 100.0));
    assert!(!may_hold_columns(&page, &page, |s| s.x < 5.0), "no left side");
    assert!(!may_hold_columns(&page[..2], &page[..2], |s| s.x < 100.0), "too few rows");
    let grid: Vec<Vec<Span>> = (0..8)
        .map(|i| row(700.0 - 12.0 * i as f64, &[("ab", 10.0), ("cd", 50.0), ("12", 110.0), ("34", 150.0)]))
        .collect();
    assert!(!may_hold_columns(&grid, &grid, |s| s.x < 100.0), "a grid on both sides");
    let figures: Vec<Vec<Span>> = (0..8).map(|i| row(700.0 - 12.0 * i as f64, &[("11", 10.0), ("12", 110.0)])).collect();
    assert!(!may_hold_columns(&figures, &figures, |s| s.x < 100.0), "nothing wraps");
}
