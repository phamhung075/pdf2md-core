// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Cross-page table continuation.
//!
//! When a table ends page N and the same-header table starts page N+1, the two
//! are one logical table split by the page break. This pass emits them as one
//! Markdown table: the continuation rows are appended under the first table and
//! the repeated header/separator pair is dropped from the next page's chunk,
//! which then keeps only its non-table content (address/letterhead furniture and
//! footers). A chain continues across any number of pages whose first table
//! repeats the same header.
//!
//! The pass runs on the assembled per-page Markdown chunks, after the
//! document-level furniture pass and before the per-page reflow. Per-page
//! extraction results (the geometry blocks and their page numbers) are not
//! touched; only the emitted document text is rejoined.

mod caption;
mod continuation;
mod heading_code;
mod headerless;
mod numeric_header;
mod page_ink;
mod title_block;

use caption::{captions_differ, captions_same, last_caption, last_figure};
use heading_code::last_heading_code;
pub(crate) use caption::{caption_id, table_caption_id};
pub(crate) use headerless::merge_headerless_continuations;
pub(crate) use page_ink::PageInk;
use title_block::{parallel_title, title_block};

/// One GFM table inside a page chunk.
struct TableSpan {
    /// Index of the header line.
    start: usize,
    /// Index of the last body line. Always `> start` (the separator sits between).
    end: usize,
}

/// Header + alignment separator: the two lines every rendered GFM table opens
/// with, before any body row.
const TABLE_PREFIX_LINES: usize = 2;

/// A table whose header row is a group row (colspan form: some cells empty)
/// carries at most this many more header rows as its first body rows.
const MAX_EXTRA_HEADER_ROWS: usize = 2;

/// A table a later page's first table may continue.
struct OpenTable {
    /// Page whose chunk currently holds the open table.
    page: usize,
    /// Normalised header cells of the open table.
    header: Vec<String>,
    /// Index, in `pages[page]`, of the open table's last body line.
    last_row: usize,
    /// Normalised cells of the rows right under a group header row, one more
    /// than [`MAX_EXTRA_HEADER_ROWS`]: the rest of a multi-row header, which a
    /// continuation repeats.
    extra_header: Vec<Vec<String>>,
    /// Identifier of the caption ("3a") printed above the open table on its
    /// page, if any.
    caption: Option<String>,
    /// Code heading ("f.101") printed above the open table on its page, if
    /// any (see [`heading_code`]).
    code: Option<String>,
    /// Identifier of the figure caption ("5") printed above the open table on
    /// its page, if any: a chart read as a table.
    figure: Option<String>,
    /// Title block printed right above the open table on its page (see
    /// [`title_block`]); empty when none.
    title: Vec<String>,
}

/// Join same-header tables across page boundaries into one table.
///
/// Every line is preserved except the repeated header and separator lines of a
/// continuation table; no other line is dropped or reordered.
pub(crate) fn merge_continuation_tables(page_md: &mut [(u32, String)]) {
    if page_md.len() < 2 {
        return;
    }
    let mut pages: Vec<Vec<String>> = page_md
        .iter()
        .map(|(_, chunk)| chunk.split('\n').map(str::to_string).collect())
        .collect();

    let mut open: Option<OpenTable> = None;
    for p in 0..pages.len() {
        let tables = find_tables(&pages[p]);
        let Some(first) = tables.first() else {
            // A page with no table ends the chain: the open table is no longer
            // "the previous page's table" for the page after this one.
            open = None;
            continue;
        };

        // Merge only when the continuation carries at least one body row and
        // the two headers normalise equal (which implies equal column count).
        // A caption above the next page's first table that names a different
        // table than the open one's caption starts a new table, whatever its
        // header (see [`caption`]).
        let next_caption = last_caption(&pages[p][..first.start]);
        // So does a code heading naming another table (see [`heading_code`]).
        let next_code = last_heading_code(&pages[p][..first.start]);
        // And a figure caption naming another figure (two charts read as
        // tables share their series header).
        let next_figure = last_figure(&pages[p][..first.start]);
        // A title block of its own above the next page's first table, parallel
        // to the open table's (see [`title_block`]), likewise starts a new table.
        let next_title = title_block(&pages[p][..first.start]);
        // A continuation that repeats more header rows than the stitch drops
        // (a census appendix table's six stacked column-head lines) stays its
        // own table: appended, the rest of its header would read as body rows
        // in the middle of the stitched table.
        let merge_target = match open.as_ref() {
            Some(op)
                if first.end >= first.start + TABLE_PREFIX_LINES
                    && headers_equal(&op.header, &pages[p][first.start])
                    && !captions_differ(op.caption.as_ref(), next_caption.as_ref())
                    && !captions_differ(op.code.as_ref(), next_code.as_ref())
                    && !captions_differ(op.figure.as_ref(), next_figure.as_ref())
                    && !(parallel_title(&op.title, &next_title) && !captions_same(op.caption.as_ref(), next_caption.as_ref()))
                    && repeated_header_rows(&op.extra_header, &pages[p][first.start + TABLE_PREFIX_LINES..=first.end])
                        <= MAX_EXTRA_HEADER_ROWS =>
            {
                Some((op.page, op.last_row + 1))
            }
            _ => None,
        };

        let mut merged = false;
        if let Some((carrier, at)) = merge_target {
            let mut from = first.start + TABLE_PREFIX_LINES;
            if let Some(op) = open.as_ref() {
                from += repeated_header_rows(&op.extra_header, &pages[p][from..=first.end]);
            }
            let body: Vec<String> = pages[p][from..=first.end].to_vec();
            let moved = body.len();
            pages[p].drain(first.start..=first.end);
            pages[carrier].splice(at..at, body);
            if let Some(op) = open.as_mut() {
                op.last_row += moved;
            }
            merged = true;
        }

        // Re-detect after any removal. A continuation page that still carries
        // its own trailing table becomes the new open table; a fully consumed
        // page leaves the merged table open so the chain can continue.
        let remaining = find_tables(&pages[p]);
        if merged {
            if let Some(next) = last_open_table(p, &pages[p], &remaining) {
                open = Some(next);
            }
        } else {
            open = last_open_table(p, &pages[p], &tables);
        }
    }

    for ((_, chunk), lines) in page_md.iter_mut().zip(pages) {
        *chunk = lines.join("\n");
    }
}

/// The last of `tables` on page `p` as the open table. Its caption is looked
/// up only between the table before it and itself, so an earlier table's
/// caption is never taken for an uncaptioned table's. `None` when pipe rows
/// follow it on the page (a separator-less table fragment): the table does
/// not end the page's tabular content, and a continuation appended under it
/// would land above those rows.
fn last_open_table(p: usize, lines: &[String], tables: &[TableSpan]) -> Option<OpenTable> {
    let last = tables.last()?;
    if lines[last.end + 1..].iter().any(|l| is_table_row(l)) {
        return None;
    }
    let from = tables.len().checked_sub(2).map_or(0, |k| tables[k].end + 1);
    let header = header_cells(&lines[last.start]);
    let extra_header = if header.iter().any(String::is_empty) {
        // One row past the cap, to tell a longer repeated header (see the
        // merge) from one the stitch drops whole.
        lines[last.start + TABLE_PREFIX_LINES..=last.end].iter().take(MAX_EXTRA_HEADER_ROWS + 1).map(|l| header_cells(l)).collect()
    } else {
        Vec::new()
    };
    Some(OpenTable {
        page: p,
        header,
        last_row: last.end,
        extra_header,
        caption: last_caption(&lines[from..last.start]),
        code: last_heading_code(&lines[from..last.start]),
        figure: last_figure(&lines[from..last.start]),
        title: title_block(&lines[from..last.start]),
    })
}

/// How many of a continuation's first body rows repeat the open table's
/// extra header rows, in order.
fn repeated_header_rows(extra_header: &[Vec<String>], body: &[String]) -> usize {
    extra_header.iter().zip(body).take_while(|(h, line)| h.as_slice() == header_cells(line).as_slice()).count()
}

/// Every GFM table in a page's lines, in order.
fn find_tables(lines: &[String]) -> Vec<TableSpan> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if !is_table_row(&lines[i]) {
            i += 1;
            continue;
        }
        let start = i;
        let mut has_separator = false;
        while i < lines.len() && is_table_row(&lines[i]) {
            has_separator |= is_separator_row(&lines[i]);
            i += 1;
        }
        if has_separator && i > start + 1 {
            out.push(TableSpan { start, end: i - 1 });
        }
    }
    out
}

/// A rendered GFM table row: starts and ends with an unescaped pipe.
fn is_table_row(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.ends_with('|')
}

/// A GFM alignment separator row (`| --- | :---: |`).
fn is_separator_row(line: &str) -> bool {
    let cells = split_row(line);
    !cells.is_empty()
        && cells.iter().all(|c| {
            let c = c.trim();
            !c.is_empty() && c.contains('-') && c.chars().all(|ch| ch == '-' || ch == ':')
        })
}

/// Split a table row into its cell strings, ignoring escaped pipes (`\|`).
fn split_row(line: &str) -> Vec<String> {
    let mut cells: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in line.trim().chars() {
        if escaped {
            cur.push('\\');
            cur.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            cells.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur);
    if cells.len() >= 2 {
        cells.remove(0);
        cells.pop();
    }
    cells
}

/// Normalised header cells of a table's first line.
fn header_cells(line: &str) -> Vec<String> {
    split_row(line)
        .iter()
        .map(|c| strip_br(c).trim().to_lowercase())
        .collect()
}

/// Two headers match when they have the same column count and the same cells
/// after trimming, case-folding and dropping in-cell `<br>` breaks. An
/// all-empty header (a headerless label/value grid) never matches: it would
/// make every same-column grid on consecutive pages look like one table.
fn headers_equal(open: &[String], line: &str) -> bool {
    if !open.iter().any(|c| !c.is_empty()) {
        return false;
    }
    open == header_cells(line).as_slice()
}

/// Drop HTML `<br>` tags (any casing, slash optional) from a header cell.
fn strip_br(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < s.len() {
        if bytes[i] == b'<' && starts_html_br(&bytes[i..]) {
            if let Some(end) = s[i..].find('>') {
                i += end + 1;
                continue;
            }
        }
        let ch = s[i..].chars().next().expect("i is a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// True when `rest` opens with `<br` followed by a tag-ending or whitespace byte
/// (`<br>`, `<br/>`, `<br />`), so a cell word like `<brown>` is not eaten.
fn starts_html_br(rest: &[u8]) -> bool {
    rest.len() >= 4
        && rest[0].eq_ignore_ascii_case(&b'<')
        && rest[1].eq_ignore_ascii_case(&b'b')
        && rest[2].eq_ignore_ascii_case(&b'r')
        && matches!(rest[3], b'>' | b'/' | b' ' | b'\t')
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod title_block_tests;

#[cfg(test)]
mod heading_code_tests;

#[cfg(test)]
mod exhibit_caption_tests;
