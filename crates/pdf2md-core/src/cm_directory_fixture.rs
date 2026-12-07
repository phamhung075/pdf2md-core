// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! More CTM-fragmented page shapes for `regression_tests_cm_fragments`, built
//! on the `cm_fragment_fixture` producer model (`0.1` page scale, one `q … cm
//! BT … ET Q` per fragment, lines split at kerning pairs). All names, titles
//! and labels are synthetic.

use crate::cm_fragment_fixture::{fragmented_line, prose_content};

/// The page-wide user-space unit scale (`0.1 0 0 0.1 0 0 cm`).
const PAGE_UNIT_SCALE: f64 = 0.1;
/// Kerning offset left between two fragments of one word (scaled units).
const KERN: f64 = 3.0;

/// Left edges of the directory's three columns (scaled units; 90, 250, 410 pt).
const DIRECTORY_COLS: [f64; 3] = [900.0, 2500.0, 4100.0];
/// Baseline of the directory's first name (scaled units; 660 pt).
const DIRECTORY_TOP: f64 = 6600.0;
/// Distance from an entry's name baseline down to its title (11 pt).
const TITLE_DROP: f64 = 110.0;
/// Pitch between two entries of one column (30 pt).
const ENTRY_PITCH: f64 = 300.0;

/// One directory entry: a name and the title printed under it, each given as
/// the kerning fragments the producer writes.
pub(crate) struct DirectoryEntry {
    pub name: &'static [&'static str],
    pub title: &'static [&'static str],
}

impl DirectoryEntry {
    pub(crate) fn name_text(&self) -> String {
        self.name.concat()
    }
    pub(crate) fn title_text(&self) -> String {
        self.title.concat()
    }
}

const fn e(name: &'static [&'static str], title: &'static [&'static str]) -> DirectoryEntry {
    DirectoryEntry { name, title }
}

/// A staff directory set in three columns, every column a stack of
/// name-over-title entries, written column by column. Rows of the three
/// columns share baselines, so a row-wise reading pairs names with the wrong
/// titles.
pub(crate) const DIRECTORY: [[DirectoryEntry; 6]; 3] = [
    [
        e(&["Alma Q. Rive", "ra"], &["Director"]),
        e(&["Bruno T. Ha", "yes"], &["Deput", "y Director"]),
        e(&["Celia V. Orte", "ga"], &["Deput", "y Director"]),
        e(&["Dario K. Wa", "lsh"], &["Senior Adviser"]),
        e(&["Elena P. F", "urst"], &["Senior Associate Director"]),
        e(&["Felix R. Ga", "rner"], &["Senior Associate Director"]),
    ],
    [
        e(&["Greta L. Mo", "ss"], &["Associate Director"]),
        e(&["Hugo S. Ve", "ga"], &["Associate Director"]),
        e(&["Iris N. Ya", "tes"], &["Deput", "y Associate Director"]),
        e(&["Jonas W. P", "rice"], &["Deput", "y Associate Director"]),
        e(&["Kira M. Lo", "we"], &["Assistant Director"]),
        e(&["Liam D. Ke", "nt"], &["Adviser"]),
    ],
    [
        e(&["Mara E. Qu", "inn"], &["Assistant Director"]),
        e(&["Nils A. Fa", "rr"], &["Assistant Director"]),
        e(&["Olga C. Ba", "ird"], &["Section Chief"]),
        e(&["Pavel J. To", "rres"], &["Section Chief"]),
        e(&["Rosa H. Wa", "rd"], &["Senior Economist"]),
        e(&["Saul B. Ne", "wton"], &["Principal Economist"]),
    ],
];

fn kerned(parts: &[&'static str]) -> Vec<(&'static str, f64)> {
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| (*p, if i == 0 { 0.0 } else { KERN }))
        .collect()
}

/// The directory page: a heading line, then every column top to bottom.
pub(crate) fn directory_content() -> String {
    let mut c = format!("{PAGE_UNIT_SCALE} 0 0 {PAGE_UNIT_SCALE} 0 0 cm\n");
    c.push_str(&fragmented_line(
        DIRECTORY_COLS[0],
        DIRECTORY_TOP + 2.0 * ENTRY_PITCH / 3.0 + TITLE_DROP,
        &[("Division of Synthetic ", 0.0), ("Studies", KERN)],
    ));
    for (col, entries) in DIRECTORY.iter().enumerate() {
        for (row, entry) in entries.iter().enumerate() {
            let y = DIRECTORY_TOP - ENTRY_PITCH * row as f64;
            c.push_str(&fragmented_line(DIRECTORY_COLS[col], y, &kerned(entry.name)));
            c.push_str(&fragmented_line(DIRECTORY_COLS[col], y - TITLE_DROP, &kerned(entry.title)));
        }
    }
    c
}

/// A chart label wrapped one word per line (14 pt apart) into a narrow slot,
/// each word split at a kerning pair.
pub(crate) const STACKED_LABEL: [&[&str]; 4] = [&["Sta", "te"], &["mem", "ber"], &["ban", "ks"], &["ass", "ets"]];
/// Left edge and first baseline of the stacked label (scaled units).
const LABEL_X: f64 = 3000.0;
const LABEL_TOP: f64 = 5000.0;
/// Pitch of the stacked label's lines (14 pt).
const LABEL_PITCH: f64 = 140.0;

/// The fragmented prose with [`STACKED_LABEL`] drawn below it.
pub(crate) fn stacked_label_content() -> String {
    let mut c = format!("{PAGE_UNIT_SCALE} 0 0 {PAGE_UNIT_SCALE} 0 0 cm\n");
    c.push_str(&prose_content());
    for (i, word) in STACKED_LABEL.iter().enumerate() {
        c.push_str(&fragmented_line(LABEL_X, LABEL_TOP - LABEL_PITCH * i as f64, &kerned(word)));
    }
    c
}
