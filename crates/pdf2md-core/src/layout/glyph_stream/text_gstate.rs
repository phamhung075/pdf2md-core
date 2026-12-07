// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! The text-state parameters that live in the graphics state.
//!
//! PDF 32000-1 §8.4.1 / §9.3: the text font and size, character and word
//! spacing, horizontal scaling and leading are graphics-state parameters, so
//! `q` saves them and `Q` restores them together with the CTM. A walker that
//! restores only the CTM leaks a font set inside one `q … Q` block into the
//! next block that relies on the enclosing state's font (layout producers set
//! a font once, then wrap every later block in `q … Q` without a `Tf`), and
//! decodes that block's codes through the wrong codec — two-byte CID glyph ids
//! read as one-byte WinAnsi codes come out as `&KLHI…` for `Chief`.

/// Snapshot of the text state saved by `q` and restored by `Q`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextGState {
    /// Index of the current font in the walker's font table.
    pub(crate) font: Option<usize>,
    /// Font size `Tfs`.
    pub(crate) size: f64,
    /// Character spacing `Tc`.
    pub(crate) char_spacing: f64,
    /// Word spacing `Tw`.
    pub(crate) word_spacing: f64,
    /// Horizontal scaling `Tz`, in the walker's own unit (percent or ratio).
    pub(crate) horiz_scale: f64,
    /// Leading `TL`.
    pub(crate) leading: f64,
}
