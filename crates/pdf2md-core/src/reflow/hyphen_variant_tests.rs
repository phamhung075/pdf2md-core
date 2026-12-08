// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Typographic hyphens at a line wrap. Justified French text (e.g. an
//! official statistics yearbook) sets its line-end hyphens as U+2011
//! NON-BREAKING HYPHEN, and some typesetters emit U+2010 HYPHEN. Both must go
//! through exactly the same wrap decision as ASCII `-`: a wrapped fragment is
//! fused without the hyphen (`prin‑` + `cipe` → `principe`), a real compound
//! keeps it with no space. All text is synthetic.

use super::reflow_markdown as join;

/// U+2010 HYPHEN and U+2011 NON-BREAKING HYPHEN.
const VARIANTS: [char; 2] = ['\u{2010}', '\u{2011}'];

/// Inputs covering every branch of the ASCII rule (fragment, attested word,
/// attested content half, compound prefix, clitic tail, multi-part compound,
/// both halves attested, mid-line compound, capitalised prefix, digit).
const CASES: &[&str] = &[
    "Ceci est le prin-\ncipe de base",
    "information complete\n\nThis is infor-\nmation you need",
    "Put it in there\n\nThey grow in-\ncrementally",
    "The report is mentally noted\n\nWe work incre-\nmentally",
    "Une porte et une monnaie\n\nLe porte-\nmonnaie est ici",
    "See our xyz-section here\n\nOur xyz-\nsection is fine",
    "Le sous-\ntotal est affiche",
    "un arc-en-\nciel bleu",
    "C'est peut-\nêtre vrai",
    "Dai-\nhung est ici",
    "Le code 12-\nabc",
];

#[test]
fn wrapped_fragment_with_a_non_breaking_hyphen_is_fused() {
    for h in VARIANTS {
        let out = join(&format!("Ceci est le prin{h}\ncipe de base"));
        assert_eq!(out, "Ceci est le principe de base", "variant U+{:04X}", h as u32);
    }
}

#[test]
fn typographic_hyphens_follow_the_ascii_wrap_decision() {
    for h in VARIANTS {
        for case in CASES {
            let ascii = join(case);
            let variant = join(&case.replace('-', &h.to_string()));
            assert_eq!(
                variant,
                ascii.replace('-', &h.to_string()),
                "U+{:04X} must decide like '-' for {case:?}",
                h as u32
            );
        }
    }
}

#[test]
fn mid_line_non_breaking_compound_protects_its_wrap() {
    // `pollueur‑payeur` is written mid-line, so the wrapped occurrence is the
    // same compound and keeps its hyphen, exactly as with ASCII `-`.
    let out = join("le principe pollueur\u{2011}payeur ici\n\nLe pollueur\u{2011}\npayeur paie");
    assert!(out.ends_with("Le pollueur\u{2011}payeur paie"), "{out:?}");
}

/// ASCII `-` and both typographic hyphens.
const ALL_HYPHENS: [char; 3] = ['-', '\u{2010}', '\u{2011}'];

#[test]
fn a_tail_opening_on_an_elided_clitic_is_never_fused() {
    // A word is never split before an elision (`l’`, `d’`, `qu’`): such a
    // "tail" is the next word of an interleaved column, so fusing it builds
    // a non-word (`consoml’éolien`). Both pieces must survive as written.
    for h in ALL_HYPHENS {
        for (prev, next) in [("La consom", "l’éolien progresse"), ("Une opé", "d'occupation ici"), ("Le liqué", "qu’il faut")] {
            let out = join(&format!("{prev}{h}\n{next}"));
            let fused = format!("{}{}", prev.rsplit(' ').next().unwrap(), next.split(' ').next().unwrap());
            assert!(!out.contains(&fused), "U+{:04X} fused {fused:?}: {out:?}", h as u32);
        }
    }
}

#[test]
fn an_attested_word_across_an_elision_still_joins() {
    // `aujourd’hui` written whole elsewhere in the chunk attests the join.
    let out = join("Il pleut aujourd’hui encore\n\nEt aujour-\nd’hui aussi");
    assert!(out.ends_with("Et aujourd’hui aussi"), "{out:?}");
}

#[test]
fn a_compound_written_on_another_page_protects_its_wrap() {
    // The reflow runs per page; the compound is written mid-line only on
    // another page of the same document, so the wrap is still that compound.
    let other_page = "Le secteur hébergement\u{2011}restauration recrute";
    let page = "Le secteur hébergement\u{2011}\nrestauration embauche";
    let doc = super::DocEvidence::from_text([other_page, page]);
    let out = super::reflow_with_document(page, &doc);
    assert_eq!(out, "Le secteur hébergement\u{2011}restauration embauche");
    // Without the document evidence the page alone cannot tell.
    assert_eq!(join(page), "Le secteur hébergementrestauration embauche");
}

#[test]
fn a_list_item_absorbs_a_fragment_after_a_wrap_hyphen() {
    // A lowercase line never continues a list item, except the second half
    // of a word the item's last line broke at a hyphen.
    for h in ALL_HYPHENS {
        let out = join(&format!("- 0,3 % en 2017. La dyna{h}\nmique globale du risque\n- item two"));
        assert_eq!(out, "- 0,3 % en 2017. La dynamique globale du risque\n- item two", "U+{:04X}", h as u32);
    }
}

#[test]
fn a_word_written_whole_on_another_page_attests_its_wrap() {
    // On this page `ment` happens to stand alone, which reads as a content
    // half and keeps `notam‑ment`; the document writes `notamment` whole on
    // another page, so the wrap is that word.
    let other_page = "Il faut notamment agir";
    for h in ALL_HYPHENS {
        let page = format!("le ment est ici\n\nIl est notam{h}\nment clair");
        let doc = super::DocEvidence::from_text([other_page, page.as_str()]);
        let out = super::reflow_with_document(&page, &doc);
        assert!(out.ends_with("Il est notamment clair"), "U+{:04X}: {out:?}", h as u32);
        assert!(join(&page).ends_with(&format!("notam{h}ment clair")), "page-local evidence keeps it");
    }
}
