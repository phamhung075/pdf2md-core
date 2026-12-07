// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Applies marked-content `/ActualText` replacements to the positioned runs
//! the glyph walker pushes (see [`crate::text_extract::ActualTextTracker`]).

use super::*;

/// Largest baseline offset, as a fraction of the receiving run's font size,
/// at which a dropped run still counts as continuing the receiver's line; a
/// span that wraps glyphs on the next line must not stretch the receiver.
const SAME_BASELINE_TOLERANCE_EM: f64 = 0.2;

/// Replace the text of the run just pushed (if any) by the open `/ActualText`
/// span's replacement. The run that receives the replacement is remembered in
/// `receiver`; a later run of the same span is dropped and the receiver is
/// stretched to end where the dropped glyphs end, so the replacement covers
/// the width of everything it stands for (`[(A) 12.5 (U)] TJ` under
/// `/ActualText (AU)` must not leave a word-sized gap before the next glyph).
pub(super) fn apply_actual_text(
    tracker: &mut ActualTextTracker,
    spans: &mut Vec<Span>,
    before: usize,
    receiver: &mut Option<usize>,
) {
    if spans.len() <= before {
        return;
    }
    let last = spans.len() - 1;
    if !tracker.rewrite(&mut spans[last].text) {
        return;
    }
    if !spans[last].text.is_empty() {
        *receiver = Some(last);
        return;
    }
    let Some(dropped) = spans.pop() else { return };
    if let Some(r) = receiver.and_then(|i| spans.get_mut(i)) {
        let same_line = (dropped.y - r.y).abs() <= SAME_BASELINE_TOLERANCE_EM * r.size.abs();
        if !r.is_vertical && !dropped.is_vertical && same_line {
            r.advance = r.advance.max(dropped.x + dropped.advance - r.x);
            r.word_advance = r.word_advance.max(dropped.x + dropped.word_advance - r.x);
        }
    }
}
