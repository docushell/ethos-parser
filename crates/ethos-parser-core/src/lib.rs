// Copyright 2026 The ethos-parser maintainers
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! `ethos-parser-core` — the contract, in types.
//!
//! `docs/01-CONTRACT.md` expressed as Rust. After M1 the artifact shape stops being negotiable
//! and starts being a compile error.
//!
//! # What lives here
//!
//! | Module | Owns |
//! | --- | --- |
//! | [`c14n`] | The one canonical JSON serialization. Integers only, keys sorted at write time |
//! | [`geom`] | Integer quanta, [`quantize`], and [`QRect`] as `[x0, y0, x1, y1]` |
//! | [`identity`] | [`ArtifactIdentity`], [`Sha256Hex`], [`CoordinateSystem`] |
//! | [`profile`] | [`Profile`] and its hash — the identity everything else hangs off |
//! | [`derivation`] | [`DerivationClass`] and typed geometric absence |
//! | [`assurance`] | The L1 gate: [`Limitation`], [`PageState`], [`CoverageSummary`], terminal state |
//! | [`ids`] | Stable-id allocation and the ordering discipline |
//! | [`error`] | The six-variant error taxonomy |
//! | [`diagnostics`] | Volatile observations, quarantined off the artifact and off by default |
//! | [`verifier`] | Spawning a verifier and relaying its bytes — **never** reading them |
//! | [`tables`] | Table occupancy: `CellSlot`, spans, and the structural half of the cross-check |
//! | [`representation`] | [`DocumentRepresentation`] itself: nodes, locators, the page-parent invariant and `check_structure` |
//! | [`markdown`] | The Markdown projection and its Anchor Map (v1.1-S1) |
//! | [`html`] | The HTML projection, on the same anchor discipline (v1.1-S4) |
//!
//! **Three rows were missing until v2-S13.3**, and one of them was
//! [`representation`] — the module that owns the type this whole crate exists to define. A table
//! headed *"what lives here"* that omits the centre of the crate misleads exactly the reader it is
//! written for. The count is fourteen modules and fourteen rows now; the check is `ls
//! crates/ethos-parser-core/src`, which is what caught it.
//!
//! # Boundary
//!
//! **No PDF concept appears in this crate.** No `lopdf`, no content-stream operator, no page
//! tree. If a PDF type appears here, the second format becomes a rewrite instead of a variant
//! (`docs/04-ARCHITECTURE.md` §1).
//!
//! **No verification concept appears either.** No claim, no verdict, no `grounded`, no
//! `evidence_tier` (`docs/07-VERIFY-BOUNDARY.md`).
//!
//! # Four rules this crate enforces in the type system
//!
//! 1. **Floats do not exist in canonical output.** [`c14n::c14n_bytes`] rejects any non-integer
//!    number, at any depth. Geometry arrives pre-quantized as `i64`.
//! 2. **No public confidence field**, score, grade, or quality summary — anywhere, at any
//!    version (`docs/01-CONTRACT.md` §9). A test scans this crate's own sources to enforce it,
//!    because the rule is easiest to break with good intentions.
//! 3. **Absence is typed.** [`derivation::GeometryPresence`] distinguishes "could not measure"
//!    from "nothing to measure" from "not asked to measure". `Option<QRect>` would collapse all
//!    three, and only the first is a declarable capability limitation.
//! 4. **A gap cannot be presented as a success.** [`assurance::Assurance`] derives its coverage
//!    and terminal state from the page states it is given, so no artifact can claim `Complete`
//!    while carrying a page nobody read (`docs/01-CONTRACT.md` §7).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod assist;
pub mod assurance;
pub mod c14n;
pub mod derivation;
pub mod diagnostics;
pub mod elements;
pub mod error;
pub mod figures;
pub mod geom;
pub mod html;
pub mod identity;
pub mod ids;
pub mod locate;
pub mod markdown;
pub mod outlines;
pub mod profile;
pub mod proposed;
pub mod representation;
pub mod tables;
pub mod verifier;

pub use assist::{
    assist_trigger, attach, AssistBlock, AssistFlag, AssistGuard, AssistMark, AssistModel,
    AssistOutcome, AssistPage, AssistRecord, ASSIST_ANSWERS_MAX_BYTES,
    ASSIST_ANSWERS_MODEL_IS_PATH, ASSIST_ANSWERS_MODEL_IS_PROCESSOR, ASSIST_ANSWERS_OTHER_MODEL,
    ASSIST_ANSWERS_OTHER_PAGE, ASSIST_ANSWERS_OTHER_RENDERER, ASSIST_ANSWERS_OTHER_REQUEST,
    ASSIST_ANSWERS_OTHER_SOURCE, ASSIST_ANSWERS_OVER_BUDGET, ASSIST_ANSWERS_UNREADABLE,
    ASSIST_ANSWERS_VERSION, ASSIST_BASE, ASSIST_GUARD_V1, ASSIST_MAX_BLOCKS_PER_PAGE,
    ASSIST_RENDERER, ASSIST_REQUEST_V1, ASSIST_RULE_V1,
};
pub use assurance::{
    codes, page_binding_status, Assurance, CoverageSummary, Limitation, LimitationScope,
    PageBindingResult, PageState, PageStateEntry, ProcessingGaps, ProcessingTerminalState,
    RefusalCode, SourceLoss,
};
pub use c14n::{c14n_bytes, sha256_hex, sha256_hex_bytes, C14nError};
pub use derivation::{DerivationClass, GeometryAbsence, GeometryPresence};
pub use diagnostics::{Diagnostics, DiagnosticsRun, HostInfo, Stage, DIAGNOSTICS_VERSION};
pub use elements::{
    to_elements, Element, ElementCell, ElementFormField, ElementLabel, ElementPage, ElementTable,
    Elements, OmissionReason, Omitted, ELEMENTS_ARTIFACT_TYPE, ELEMENTS_RULE_V3,
    ELEMENTS_SCHEMA_VERSION,
};
pub use error::EngineError;
pub use figures::FigureRecord;
pub use geom::{quantize, QRect, QRectError, QuantizeError, MAX_SAFE_INT, QUANTUM_PER_POINT};
pub use html::{
    to_html, to_html_with, HtmlArtifact, HTML_ARTIFACT_TYPE, HTML_RULE_BLOCKS_V17,
    HTML_RULE_BLOCKS_V18, HTML_RULE_BLOCKS_V19, HTML_RULE_BLOCKS_V20, HTML_SCHEMA_VERSION,
};
pub use identity::{
    ArtifactBinding, ArtifactIdentity, CoordinateOrigin, CoordinateSystem, CoordinateUnit,
    Sha256Hex,
};
pub use ids::{sort_ids, IdAllocator, IdKind, NodeId};
pub use locate::{
    locate, Locations, Occurrence, OccurrencePart, OccurrencesWithheld, Searched,
    LOCATE_MAX_OCCURRENCES, LOCATE_MAX_QUOTE_BYTES, LOCATE_RULE_V1, LOCATIONS_ARTIFACT_TYPE,
    LOCATIONS_SCHEMA_VERSION,
};
pub use markdown::{
    to_markdown, to_markdown_with, AnchorMap, Coverage, DroppedBucket, MarkdownArtifact,
    ProjectionOptions, Segment, SegmentKind, StructuralErasure, BASELINE_RUN_JOINS_ABUTTED,
    BASELINE_RUN_JOINS_SPACED, BLOCK_ELEMENT_RUN_JOINS, GFM_CELL_NOT_PLACED,
    GFM_CELL_RUN_CLAIMED_TWICE, GFM_LIST_ITEM_RUN_JOINS, GFM_ROW_ZERO_SEPARATOR,
    GFM_SPAN_SLOTS_UNREPRESENTABLE, GFM_TABLE_NOT_PROJECTED, HEADING_LEVEL_UNREPRESENTABLE,
    HEADING_LEVEL_UNRESOLVED, HEADING_NUMBER_JOINS, LAYOUT_UNIT_GAP_JOINS, LAYOUT_UNIT_LINE_JOINS,
    MARKDOWN_ARTIFACT_TYPE, MARKDOWN_RULE_BLOCKS_V17, MARKDOWN_RULE_BLOCKS_V18,
    MARKDOWN_RULE_BLOCKS_V19, MARKDOWN_RULE_BLOCKS_V20, MARKDOWN_SCHEMA_VERSION, MCID_RUN_JOINS,
};
pub use outlines::OutlineRecord;
pub use profile::{
    profile_sha256, AssistPin, BackendIdentity, Capabilities, PageBudget, Profile, RasterDpi,
    RecognizerIdentity, RecognizerPin, RenderedPin, TableDetection, VerifierPin, XrefRepair,
    CMAP_DATA_VERSION, DOCX_READING_ORDER_RULE_V3, DOCX_TEXT_CODE_RULE_V4,
    DRAWN_BOX_CANDIDATES_MAX, DRAWN_BOX_RULE_V1, EPUB_READING_ORDER_RULE_V1,
    EPUB_TEXT_CODE_RULE_V2, FIGURE_RULE_V1, FORM_ANNOTATION_RULE_V2, FORM_ANNOTATION_RULE_V3,
    FURNITURE_RULE_V1, HEADING_INFERENCE_RULE_V4, HEADING_INFERENCE_RULE_V5,
    HEADING_INFERENCE_RULE_V6, HEADING_INFERENCE_RULE_V7, HEADING_INFERENCE_RULE_V8,
    HEADING_INFERENCE_RULE_V9, LAYOUT_UNIT_RULE_V1, LAYOUT_UNIT_RULE_V2, LAYOUT_UNIT_RULE_V3,
    LAYOUT_UNIT_RULE_V4, LAYOUT_UNIT_RULE_V5, LAYOUT_UNIT_RULE_V6, LAYOUT_UNIT_RULE_V7, NOT_RUN,
    OBSERVATION_RULE_V3, OBSERVATION_RULE_V4, OBSERVATION_RULE_V5, ODP_READING_ORDER_RULE_V1,
    ODP_TEXT_CODE_RULE_V2, ODS_READING_ORDER_RULE_V1, ODS_TEXT_CODE_RULE_V2,
    ODT_READING_ORDER_RULE_V1, ODT_TEXT_CODE_RULE_V2, OFFICE_TABLE_MAX_SLOTS,
    PPTX_READING_ORDER_RULE_V1, PPTX_TEXT_CODE_RULE_V3, READING_ORDER_RULE_V0,
    READING_ORDER_RULE_V1, READING_ORDER_RULE_V2, READING_ORDER_RULE_V3, READING_ORDER_RULE_V4,
    READING_ORDER_RULE_V5, RENDERED_PAGES_RULE_V1, RENDERED_PAGE_RENDERER, RIGHT_TO_LEFT_RULE_V1,
    RTF_READING_ORDER_RULE_V1, RTF_TEXT_CODE_RULE_V2, STRUCT_TREE_RULE_V1, STRUCT_TREE_RULE_V2,
    STRUCT_TREE_RULE_V3, TABLE_DETECTION_CHARTS_V1, TABLE_DETECTION_CHARTS_V2,
    TABLE_DETECTION_CHARTS_V3, TABLE_DETECTION_DOCX_V1, TABLE_DETECTION_LINES_V1,
    TABLE_DETECTION_PIES_V1, TABLE_DETECTION_PPTX_TBL_V1, TABLE_DETECTION_STROKE_V1,
    TABLE_DETECTION_STROKE_V2, TABLE_DETECTION_TAGGED_V1, TABLE_DETECTION_TAGGED_V2,
    TABLE_DETECTION_TRACKS_V10, TABLE_DETECTION_TRACKS_V11, TABLE_DETECTION_TRACKS_V12,
    TABLE_DETECTION_TRACKS_V13, TABLE_DETECTION_TRACKS_V14, TABLE_DETECTION_TRACKS_V15,
    TABLE_DETECTION_TRACKS_V16, TABLE_DETECTION_TRACKS_V3, TABLE_DETECTION_TRACKS_V4,
    TABLE_DETECTION_TRACKS_V5, TABLE_DETECTION_TRACKS_V6, TABLE_DETECTION_TRACKS_V7,
    TABLE_DETECTION_TRACKS_V8, TABLE_DETECTION_TRACKS_V9, TABLE_DETECTION_UNRULED_V1,
    TABLE_DETECTION_V1, TABLE_DETECTION_V10, TABLE_DETECTION_V11, TABLE_DETECTION_V12,
    TABLE_DETECTION_V13, TABLE_DETECTION_V14, TABLE_DETECTION_V2, TABLE_DETECTION_V3,
    TABLE_DETECTION_V4, TABLE_DETECTION_V5, TABLE_DETECTION_V6, TABLE_DETECTION_V7,
    TABLE_DETECTION_V8, TABLE_DETECTION_V9, TABLE_DETECTION_XLSX_SHEETS_V1, TEXT_CODE_RULE_V2,
    TEXT_CODE_RULE_V3, TEXT_CODE_RULE_V4, TEXT_CODE_RULE_V5, XLSX_READING_ORDER_RULE_V1,
    XLSX_TEXT_CODE_RULE_V3, XLSX_TEXT_CODE_RULE_V4,
};
pub use proposed::{
    ProposedCensus, ProposedPage, PROPOSED_BLOCK_NOT_PROJECTED, PROPOSED_BLOCK_TRUNCATED,
    PROPOSED_LINE_UNSUPPORTED, PROPOSED_TABLE_DUPLICATE, PROPOSED_TABLE_UNPARSED,
    PROPOSED_VALUE_CONTRADICTED, REPLACED_BY_PROPOSED_PAGE,
};
pub use tables::{
    CellSlot, CheckStatus, GeometricFault, LocatorCheck, SlotCover, SlotFault, TableCellPosition,
    TableCellRecord, TableRecord, TaggedGridCheck, TaggedGridFault, TaggedGridStatus,
    LOCATOR_CHECK_V1, TAGGED_GRID_CHECK_V1,
};

pub use verifier::{
    relay, RelayRequest, Relayed, VerifierBinary, GROUNDING_ADAPTER, RELAY_OK, RELAY_REFUSED,
    RELAY_UNAVAILABLE,
};

pub use representation::{
    AnnotationAttributes, AnnotationRect, BoxSide, CellTextSource, CellValueType, CheckState,
    CheckStateAbsence, DocumentRepresentation, DocxLocator, DrawnBox, EpubBlockAttributes,
    EpubLocator, FieldValue, FormFieldAttributes, Furniture, ImageAttributes, ImageMediaType,
    NativeLocator, Node, NodeAttributes, NodeGeometry, NodeKind, OdfBlockKind, OdfCellTextSource,
    OdfValueType, OdpLocator, OdsLocator, OdtLocator, OfficeCellAttributes,
    OfficeOdfCellAttributes, OfficeOdfShapeAttributes, OfficeParagraphAttributes,
    OfficeRunAttributes, OfficeSlideRunAttributes, PageRecord, PaintedRect, PdfArtifactLocator,
    PdfImageLocator, PdfLocator, PdfObjectLocator, PdfObjectNumber, PdfTaggedLocator, PptxLocator,
    ProcessingRun, ProcessorIdentity, Reading, RecognizedLocator, RepresentationPayload,
    RtfLocator, RtfParagraphAttributes, RtfParagraphBreak, Script, SourceIdentity,
    StructuralLocator, SynthesizedAt, TextFinding, TextRunAttributes, XlsxLocator,
    REPRESENTATION_ARTIFACT_TYPE, REPRESENTATION_SCHEMA_VERSION,
};

/// The crate name, asserted by the M0 harness to prove the workspace links.
pub const CRATE_NAME: &str = "ethos-parser-core";
