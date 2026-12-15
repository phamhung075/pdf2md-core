//! pdf2md-core — High-performance native Rust core engine for sub-millisecond
//! PDF-to-Markdown extraction and 2D spatial canvas table reconstruction.
//!
//! Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
//! SPDX-License-Identifier: BSL-1.1
//! Licensed under the Business Source License 1.1 (BSL-1.1).

mod pdf_load;
pub use pdf_load::*;
mod text_layer;
pub use text_layer::*;
mod canvas;
pub use canvas::*;
mod furniture;
use furniture::*;
mod running_lines;
use running_lines::*;
mod folio_evidence;
use folio_evidence::*;
mod running_numbers;
use running_numbers::*;
mod urls;
use urls::*;
mod page_select;
use page_select::*;
mod xpage;
mod glyph_counts;
mod convert_annotations;
mod convert_media;
mod convert;
pub use convert::*;

pub mod cpdf_textpage;
pub mod ffi;
pub mod glyph_data;
pub mod layout;
pub mod media;
pub mod models;
#[cfg(feature = "vision")]
pub mod phash;
pub mod reflow;
mod spacing;
mod text_case;
mod time;
pub mod text_extract;

pub use cpdf_textpage::{
    CharInfo, ClusterConfig, Matrix3x3, PdfTextState, Rect, SpatialClusterer, TextBlock, TextLine,
    TextWord,
};
pub use ffi::{
    pdf2md_convert, pdf2md_convert_ex, pdf2md_convert_ex2, pdf2md_convert_ex3,
    pdf2md_free_string, pdf2md_is_digital, pdf2md_version,
};
pub use layout::{
    analyze_char_stream, analyze_layout, analyze_pages_parallel, correct_skew, deskew_lines,
    deskew_spans, estimate_skew_angle_deg, estimate_skew_angle_deg_from_spans, extract_tables,
    math_inline_for_line, page_glyph_spans, render_math, render_math_line, spans_from_textline,
    synthesize_block_text, synthesize_line_expr, synthesize_spans_math, AstNode, DocumentStatistics,
    LatexExpr, LayoutAST, LineSegment, MIN_SKEW_TO_CORRECT_DEG, ModernLayoutEngine, PageSpans,
    TableCell, XyCutOptions,
};
pub use media::{extract_page_media, extract_page_vector_figures, MediaItem, MediaKind};
pub use models::{
    BoundingBox, CanvasTable, ColumnAlignment, ConversionOptions, ConversionResult, MediaMode,
    RescueReason, TextSpan,
};

use crate::time::MonoClock;

/// Largest decompressed size any single stream may reach during load or object
/// stream recovery. A tiny Flate stream can inflate without bound (a
/// "decompression bomb"); object/xref streams in real documents are tiny
/// dictionaries, so 16 MiB is orders of magnitude above any legitimate value.
pub(crate) const MAX_DECOMPRESSED_STREAM: usize = 16 << 20;
/// Total decompression budget for all object streams recovered in one document.
const MAX_OBJSTM_TOTAL: usize = 64 << 20;
/// Upper bound on how many object streams are examined in one document.
const MAX_OBJSTM_STREAMS: usize = 256;
/// Upper bound on the pages one conversion parses, matching the Go worker's
/// `maxSanePageCount` (5000). A crafted document can hold many thousands of
/// tiny page objects in one small upload; past this the conversion fails
/// explicitly instead of grinding through them for minutes.
const MAX_PAGES: usize = 5000;

/// Loads a PDF with lopdf, transparently repairing a classic cross-reference
/// table whose `startxref` pointer and/or per-object byte offsets are stale.
///
/// Some real-world producers emit a file whose `startxref` points a byte or two
/// past the `xref` keyword and whose trailing object offsets drift, while every
/// object body is intact. lopdf trusts the declared offsets verbatim and fails
/// the whole load with `invalid file trailer`, even though MuPDF, browsers and
/// every other reader open the file. This is a fallback only: a well-formed
/// document is loaded on the first, unmodified attempt.
///
/// All loads decode object/xref streams with [`lopdf::LoadOptions::max_decompressed_size`]
/// so a crafted object stream cannot allocate unbounded memory before our code
/// runs; a stream over the cap is skipped by lopdf instead of failing the load.
/// A PDF the empty user password cannot open: `lopdf` loads it but leaves an
/// `/Encrypt` entry in the trailer and no usable pages/objects. This is not a
/// scanned document — vision rescue cannot read it either — so it must be
/// reported as an encryption failure rather than routed to OCR.
pub const ENCRYPTED_PDF_ERROR: &str = "encrypted PDF: password required";

#[cfg(test)]
mod regression_tests;
#[cfg(test)]
mod regression_tests_common;
#[cfg(test)]
mod regression_tests_common2;
#[cfg(test)]
mod regression_tests_part2;
#[cfg(test)]
mod regression_tests_part3;
#[cfg(test)]
mod regression_tests_part4;
#[cfg(test)]
mod regression_tests_part5;
#[cfg(test)]
mod regression_tests_grid;
#[cfg(test)]
mod regression_tests_part6;
#[cfg(test)]
mod regression_tests_leader_grid;
#[cfg(test)]
mod regression_tests_part7;
#[cfg(test)]
mod regression_tests_part8;
#[cfg(test)]
mod regression_tests_numbered_grid;
#[cfg(test)]
mod regression_tests_numbered_grid_tests;
#[cfg(test)]
mod regression_tests_layered_copy;
#[cfg(test)]
mod regression_tests_covered_text;
#[cfg(test)]
mod regression_tests_overprint;
#[cfg(test)]
mod regression_tests_repeated_caption;
#[cfg(test)]
mod regression_tests_headerless_continuation;
#[cfg(test)]
mod regression_tests_charts;
#[cfg(test)]
mod regression_tests_charts_guards;
#[cfg(test)]
mod regression_tests_chart_body_size;
#[cfg(test)]
mod regression_tests_figure_panels;
#[cfg(test)]
mod regression_tests_bar_tables;
#[cfg(test)]
mod regression_tests_bar_tables_shapes;
#[cfg(test)]
mod regression_tests_bar_tables_guards;
#[cfg(test)]
mod regression_tests_bar_ends;
#[cfg(test)]
mod regression_tests_bar_ends_guards;
#[cfg(test)]
mod regression_tests_bar_ends_shapes;
#[cfg(test)]
mod regression_tests_bar_groups;
#[cfg(test)]
mod regression_tests_bar_groups_guards;
#[cfg(test)]
mod regression_tests_wrapped_subheading;
#[cfg(test)]
mod regression_tests_annex_tables;
#[cfg(test)]
mod regression_tests_annex_flows;
#[cfg(test)]
mod regression_tests_annex_concluded;
#[cfg(test)]
mod regression_tests_ruled_report_tables;
#[cfg(test)]
mod regression_tests_exhibit_tables;
#[cfg(test)]
mod regression_tests_closed_grid;
#[cfg(test)]
mod regression_tests_closed_grid_guards;
#[cfg(test)]
mod regression_tests_closed_grid_records;
#[cfg(test)]
mod regression_tests_actual_text;
#[cfg(test)]
mod regression_tests_rule_bands;
#[cfg(test)]
mod regression_tests_rule_band_guards;
#[cfg(test)]
mod regression_tests_header_grid;
#[cfg(test)]
mod regression_tests_column_numbers;
#[cfg(test)]
mod regression_tests_numbered_annex;
#[cfg(test)]
mod regression_tests_toc_leaders;
#[cfg(test)]
mod regression_tests_header_band;
#[cfg(test)]
mod glyph_counts_tests;
#[cfg(test)]
mod robustness_repro_fixtures;
#[cfg(test)]
mod text_gstate_fixture;
#[cfg(test)]
mod regression_tests_text_gstate;
#[cfg(test)]
mod regression_tests_tracking;
#[cfg(test)]
mod regression_tests_cell_pitch_tracking;
#[cfg(test)]
mod regression_tests_side_by_side;
#[cfg(test)]
mod regression_tests_side_by_side_edges;
#[cfg(test)]
mod regression_tests_side_by_side_offset;
#[cfg(test)]
mod regression_tests_lone_box;
#[cfg(test)]
mod regression_tests_side_by_side_prose;
#[cfg(test)]
mod regression_tests_side_by_side_refine;
#[cfg(test)]
mod regression_tests_three_columns;
#[cfg(test)]
mod regression_tests_text_table_columns;
#[cfg(test)]
mod cm_fragment_fixture;
#[cfg(test)]
mod cm_directory_fixture;
#[cfg(test)]
mod regression_tests_cm_fragments;
#[cfg(test)]
mod regression_tests_covered_digits;
#[cfg(test)]
mod td_fragment_fixture;
#[cfg(test)]
mod regression_tests_td_fragments;
#[cfg(test)]
mod running_furniture_tests;
#[cfg(test)]
mod running_furniture_year_tests;
#[cfg(test)]
mod furniture_block_heading_tests;
#[cfg(test)]
mod page_counter_of_tests;
#[cfg(test)]
mod running_folio_evidence_tests;
#[cfg(test)]
mod running_tab_folio_tests;
#[cfg(test)]
mod sideways_fixture;
#[cfg(test)]
mod regression_tests_sideways_footer;
#[cfg(test)]
mod regression_tests_sideways_rules;
#[cfg(test)]
mod page_box_fixture;
#[cfg(test)]
mod regression_tests_page_box;
#[cfg(test)]
mod regression_tests_open_ruled;
#[cfg(test)]
mod regression_tests_footnoted_years;
#[cfg(test)]
mod regression_tests_footnoted_year_marks;
#[cfg(test)]
mod regression_tests_release_marks;
#[cfg(test)]
mod regression_tests_cell_padding;
#[cfg(test)]
mod regression_tests_no_data_marks;
#[cfg(test)]
mod regression_tests_wrapped_stubs;
#[cfg(test)]
mod regression_tests_wrapped_stub_guards;
#[cfg(test)]
mod regression_tests_wrapped_stub_rules;
