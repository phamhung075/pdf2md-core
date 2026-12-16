// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! `bfrange` targets of more than one UTF-16 unit.

use super::cmap::parse_cmap;
use super::decode::decode_cmap;

/// Decode `bytes` with a one-byte CMap holding `body`.
fn decode(body: &str, bytes: &[u8]) -> String {
    let cmap = format!("1 begincodespacerange <00> <ff> endcodespacerange\n{body}");
    let cm = parse_cmap(cmap.as_bytes()).expect("parse");
    let mut out = String::new();
    decode_cmap(&cm, bytes, None, &mut out, None);
    out
}

#[test]
fn a_range_target_of_two_letters_keeps_both() {
    let body = "2 beginbfrange <20> <7e> <0020> <bf> <bf> <00660069> endbfrange";
    assert_eq!(decode(body, b"con\xbfdence"), "confidence");
}

#[test]
fn a_range_target_of_three_letters_is_not_dropped() {
    let body = "2 beginbfrange <20> <7e> <0020> <bf> <bf> <006600660069> endbfrange";
    assert_eq!(decode(body, b"o\xbfce"), "office");
}

#[test]
fn only_the_last_unit_of_a_range_target_counts_up() {
    let body = "1 beginbfrange <01> <03> <00660068> endbfrange";
    assert_eq!(decode(body, b"\x01 \x02\x03".split(|&b| b == b' ').next().unwrap()), "fh");
    assert_eq!(decode(body, b"\x02\x03"), "fifj");
}

#[test]
fn a_surrogate_pair_target_is_one_character() {
    let body = "1 beginbfrange <01> <02> <D83DDE00> endbfrange";
    assert_eq!(decode(body, b"\x01\x02"), "\u{1F600}\u{1F601}");
}

#[test]
fn a_target_padded_with_null_units_stays_one_letter() {
    let body = "1 beginbfrange <41> <43> <00000041> endbfrange";
    assert_eq!(decode(body, b"ABC"), "ABC");
}

#[test]
fn a_single_character_mapping_wins_over_the_range_around_it() {
    let before = "1 beginbfchar <02> <0078> endbfchar 1 beginbfrange <01> <03> <00660068> endbfrange";
    let after = "1 beginbfrange <01> <03> <00660068> endbfrange 1 beginbfchar <02> <0078> endbfchar";
    assert_eq!(decode(before, b"\x01\x02"), "fhx");
    assert_eq!(decode(after, b"\x01\x02"), "fhx");
}

#[test]
fn the_first_of_two_overlapping_ranges_decides() {
    let body = "2 beginbfrange <01> <05> <0041> <03> <03> <00660069> endbfrange";
    assert_eq!(decode(body, b"\x03"), "C");
}

#[test]
fn a_range_stops_where_its_last_unit_would_overflow() {
    let body = "1 beginbfrange <01> <03> <0066FFFF> endbfrange";
    assert_eq!(decode(body, b"\x02\x03"), "");
}

#[test]
fn a_huge_range_with_a_long_target_stays_small() {
    let body = "1 beginbfrange <00000000> <ffffffff> <00660069> endbfrange";
    let cm = parse_cmap(body.as_bytes()).expect("parse");
    assert!(cm.exact.len() <= 256, "{} entries", cm.exact.len());
}

/// Thousands of ranges with long targets: a small hostile file must not keep
/// the parser busy, and its ordinary ranges still decode.
#[test]
fn many_long_ranges_parse_in_bounded_time() {
    let mut body = String::from("2 beginbfrange <61> <63> <0061> endbfrange\n");
    for i in 0..6000u32 {
        let lo = 0x0100_0000 + i * 0x200;
        body += &format!("1 beginbfrange <{lo:08x}> <{:08x}> <0041> endbfrange\n", lo + 1);
        body += &format!("1 beginbfrange <{:08x}> <{:08x}> <00660001> endbfrange\n", lo + 2, lo + 0x101);
    }
    let start = std::time::Instant::now();
    assert_eq!(decode(&body, b"abc"), "abc");
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

/// One range per glyph, as some producers write large fonts: the work of a
/// one-code range is one step, so the last ligature still has its letters.
#[test]
fn many_one_code_ranges_do_not_use_up_the_budget() {
    let mut body = String::new();
    for i in 0..8000u32 {
        body += &format!("1 beginbfrange <{0:04x}> <{0:04x}> <0041> endbfrange\n", 0x1000 + i);
    }
    for i in 0..1200u32 {
        body += &format!("1 beginbfrange <{0:04x}> <{0:04x}> <00660069> endbfrange\n", 0x8000 + i);
    }
    body += "1 beginbfrange <bf> <bf> <00660069> endbfrange";
    assert_eq!(decode(&body, b"\xbf"), "fi");
}

/// Past the budget nothing is recorded, not even a cheap range: the caller
/// falls back to the plain range.
#[test]
fn a_used_up_budget_records_nothing_more() {
    let mut codec = super::CMapCodec::default();
    let mut budget = 3;
    assert!(codec.push_long_range(1, 0x10, 0x10, &[0x66, 0x69], &mut budget));
    assert!(!codec.push_long_range(1, 0x20, 0x2f, &[0x66, 0x69], &mut budget));
    assert_eq!(budget, 0);
    assert!(!codec.push_long_range(1, 0x30, 0x30, &[0x66, 0x69], &mut budget));
    assert_eq!(codec.exact.len(), 1);
}
