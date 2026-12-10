// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Dot-leader cells: the dotted runs of a table of contents or an index.

/// The no-data mark of statistical tables: two full stops set in place of a
/// value. A column of them is a value column with gaps, not a dot leader.
const NO_DATA_MARK: &str = "..";

/// Is cell `c` a leader run ("......", "· · ·")? A cell opening with a dot
/// and at least half filler.
pub(super) fn is_leader(c: &str) -> bool {
    let t = c.trim();
    if t.is_empty() || t == NO_DATA_MARK {
        return false;
    }
    let n = t.chars().count();
    let filler = t.chars().filter(|ch| matches!(ch, '.' | '·' | '•' | '_' | ' ')).count();
    (t.starts_with('.') || t.starts_with('·') || t.starts_with('•')) && filler * 2 >= n
}
