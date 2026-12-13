// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Coded table headings above a page's tables.
//!
//! A statistical release may title every table with a code heading instead
//! of a "Table n" caption (the Fed's Z.1: `F.101 Households and Nonprofit
//! Organizations`, `L.6 ...`, `B.101.h ...`), one table per page under the
//! same period header. Where two neighbouring titles sit over different unit
//! lines (levels, then flows), no parallel title block tells the tables
//! apart, and the next table's rows were appended to the open one. A heading
//! naming another code than the open table's starts a new table; the same
//! code repeated (a continued table) does not.

/// Markdown heading marker a code heading opens with.
const HEADING_MARK: char = '#';

/// `token` is a table code: capital letters, a dot and a number, then any
/// more dotted alphanumeric parts (`F.101`, `B.101.h`, `S.2.a`), nothing
/// after its last part.
fn is_code(token: &str) -> bool {
    let mut parts = token.split('.');
    let letters = parts.next().unwrap_or_default();
    let number = parts.next().unwrap_or_default();
    !letters.is_empty()
        && letters.chars().all(|c| c.is_ascii_uppercase())
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
        && parts.all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The table code a heading line opens with, lower-cased: a Markdown heading
/// whose first word is a table code ([`is_code`]) followed by a title.
pub(super) fn heading_code(line: &str) -> Option<String> {
    let text = line.trim().strip_prefix(HEADING_MARK)?.trim_start_matches(HEADING_MARK);
    let mut words = text.split_whitespace();
    let code = words.next().filter(|w| is_code(w))?;
    words.next()?;
    Some(code.to_lowercase())
}

/// The last code heading among `lines`.
pub(super) fn last_heading_code(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| heading_code(l))
}
