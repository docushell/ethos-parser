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

//! Classification: counts and named reasons, never a verdict (`docs/history/03-V0-SCOPE.md` §1).
//!
//! # What this does not produce
//!
//! No confidence. No `Type: TEXT-BASED`. No quality field. The measured case for that rule was
//! produced by the exact feature under consideration — pdf-inspector on
//! `fixtures/synthetic/simple-text`:
//!
//! ```text
//! Type: TEXT-BASED (extractable text)
//! Confidence: 50%
//! Pages with text: 0            <- its own evidence contradicts its verdict
//! ```
//!
//! Two routing rules a reasonable engineer would write against that output, both wrong on that
//! corpus. So this emits the counts and the reasons, and the caller owns the policy.
//!
//! # Bounded
//!
//! At most `profile.classify_sample_pages` pages are content-scanned, and
//! [`Classification::pages_content_scanned`] records how many actually were. pdf-inspector
//! advertises `Sample(8)` and then re-scans every page in a later phase, so asking for one page
//! costs the same as asking for all of them — measured on one file at `Pages(1)` 439 ms,
//! `Sample(8)` 412 ms, `Full` 434 ms, and recorded by
//! `classification.rs::the_sampler_is_bounded_on_a_492_page_document`. The counter makes
//! that class of regression a test failure rather than a benchmark surprise.

use serde::{Deserialize, Serialize};

use ethos_parser_core::{
    ArtifactIdentity, Assurance, EngineError, PageState, PageStateEntry, Profile, Sha256Hex,
};

use crate::document::Document;
use crate::limitations as lim;
use crate::reasons::{LayoutComplexityReason, OcrNeedReason};
use crate::thresholds as th;

/// Artifact type for a classification. **DRAFT** — see `docs/draft-schemas/`.
pub const CLASSIFICATION_ARTIFACT_TYPE: &str = "ethos.parser.classification.v0";

/// Shape version of the classification artifact. **DRAFT**.
///
/// `0.2.0` is decision #191's: a page row states the runs it loses and keeps, and the OCR axis names
/// `broken-font-encoding`. A `0.1.0` row holds neither, so this reader refuses it rather than read
/// its silence as none lost.
pub const CLASSIFICATION_SCHEMA_VERSION: &str = "0.2.0";

/// What the source was, bound by digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRef {
    /// Always `application/pdf` at v0.
    pub media_type: String,
    /// Digest of the exact source bytes.
    pub sha256: Sha256Hex,
}

/// Per-page observations. Page numbers are **1-based**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageClassification {
    /// 1-based page number, as the document numbers it.
    pub index: u32,
    /// Bytes appearing inside text-showing operators.
    ///
    /// An **estimate of extent, not of characters**: these are raw string-operand bytes before
    /// any encoding or CMap decoding, which is M3's work. A CID font may use two bytes per glyph,
    /// so this over-counts for CJK. It is used only for the presence and sparseness signals,
    /// never presented as a character count.
    pub text_bytes: u32,
    /// Text-showing operators seen, a form's each time the page draws it
    /// (`docs/30-FORM-XOBJECTS-SCOPE.md` §6).
    pub text_operators: u32,
    /// Image XObjects referenced by this page's resources, and by those of each form it draws.
    pub image_count: u32,
    /// Path construction and painting operators.
    pub path_operators: u32,
    /// Axis-aligned rectangles — the ruling-line primitive.
    pub rectangles: u32,
    /// Annotations on the page.
    pub annotations: u32,
    /// Text runs holding a code this profile maps to no character, which `extract` omits
    /// (decision #191): runs as `extract` counts them, not operators. `None` where this profile
    /// cannot interpret the page's text, because a count nobody made is not zero.
    pub text_runs_lost: Option<u32>,
    /// Text runs `extract` keeps, read from the page's own text. `None` as above.
    pub text_runs_kept: Option<u32>,
    /// OCR-need reasons observed on this page, sorted.
    pub ocr_reasons: Vec<OcrNeedReason>,
    /// Layout-hard reasons observed on this page, sorted.
    pub layout_reasons: Vec<LayoutComplexityReason>,
}

/// The classification artifact.
///
/// Carries the standard identity envelope plus counts, per-page rows, and the two reason axes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Classification {
    /// `artifact_type`, `schema_version`, `parser_version`, `profile_sha256`.
    #[serde(deserialize_with = "pinned_identity")]
    pub identity: ArtifactIdentity,
    /// The bytes this classification describes.
    pub source: SourceRef,
    /// Total pages in the document. **Does not** drive cost.
    pub page_count: u32,
    /// Pages selected for sampling: `min(page_count, classify_sample_pages, page_budget)`.
    ///
    /// The budget is in the minimum deliberately, so this field keeps meaning "the pages this
    /// run intended to read" and stays equal to [`Self::pages_content_scanned`]. A version that
    /// ignored the budget here would claim intent the run never acted on, and the equality that
    /// makes the bound observable would break for a reason unrelated to a rescan bug.
    pub pages_sampled: u32,
    /// Pages whose content stream was actually walked.
    ///
    /// The bound, made observable. Must equal [`Self::pages_sampled`] and must never approach
    /// [`Self::page_count`] on a large document. A test asserts it; a later phase that rescanned
    /// the document would move this number and fail.
    pub pages_content_scanned: u32,
    /// Sampled pages carrying at least one text-showing operator.
    pub pages_with_text: u32,
    /// Union of per-page OCR-need reasons, sorted and deduplicated.
    pub ocr_reasons: Vec<OcrNeedReason>,
    /// Union of per-page layout reasons, sorted and deduplicated.
    pub layout_reasons: Vec<LayoutComplexityReason>,
    /// **Derived**, never independently decided: true when either list is non-empty.
    ///
    /// The lists are the truth. Removing this field loses no information, which a property test
    /// asserts.
    pub needs_attention: bool,
    /// Per-page rows for the **scanned** pages, in page order.
    ///
    /// Not every page: bounded sampling means a large document has rows for the first `N` only.
    /// Which pages those were, and what happened to the rest, is
    /// [`Assurance::page_states`] — a row's absence here is never evidence about a page.
    pub pages: Vec<PageClassification>,
    /// Declared capabilities, limitations, per-page state, coverage, and terminal state.
    ///
    /// **The L1 gate** (`docs/01-CONTRACT.md` §7). Absorbs what M2 emitted as `not_detected`:
    /// the reason codes this profile never produces are now profile-scope limitations in
    /// `assurance.limitations`, in the same shape as every other declared gap.
    pub assurance: Assurance,
}

impl Classification {
    /// Recompute [`Self::needs_attention`] from the reason lists.
    ///
    /// Exists so the derivation can be checked rather than trusted, and so a caller that strips
    /// the boolean can reconstruct it exactly.
    pub fn derive_needs_attention(&self) -> bool {
        !self.ocr_reasons.is_empty() || !self.layout_reasons.is_empty()
    }

    /// Whether every authorized page was classified.
    ///
    /// **Usually false, and correctly so.** Bounded sampling is the design: a 492-page document
    /// classified at `N = 8` is a partial reading, and saying otherwise would make the bound
    /// invisible in exactly the artifacts that depend on it.
    pub fn is_complete(&self) -> bool {
        self.assurance.is_complete()
    }

    /// Canonical bytes, via `ethos-parser-core`'s c14n.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the artifact cannot be canonicalized — unreachable through
    /// the public API, since every field is an integer, string, bool, or enum.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, EngineError> {
        ethos_parser_core::c14n::canonical_bytes_of(self).map_err(|e| EngineError::Malformed {
            what: "classification".into(),
            detail: e.to_string(),
        })
    }
}

/// [`Classification::identity`], read only as this module's type at this module's version.
fn pinned_identity<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ArtifactIdentity, D::Error> {
    ArtifactIdentity::deserialize_pinned(
        d,
        CLASSIFICATION_ARTIFACT_TYPE,
        &[CLASSIFICATION_SCHEMA_VERSION],
    )
}

/// Raw per-page tallies, before any threshold is applied.
///
/// Separated from reason derivation so the counting and the judging can be tested apart: a wrong
/// count and a wrong threshold are different bugs and should not be able to hide each other.
#[derive(Debug, Default, Clone, Copy)]
struct PageTally {
    text_bytes: u32,
    text_operators: u32,
    image_count: u32,
    path_operators: u32,
    rectangles: u32,
    annotations: u32,
    /// Runs lost and kept: [`count_runs`].
    runs: Option<(u32, u32)>,
}

/// Classify a document under a profile.
///
/// # Errors
///
/// [`EngineError`] if a sampled page's content cannot be read. Note what is **not** an error: a
/// page with no text, no content, or unreadable-but-present resources is an *observation*, and
/// observations are what this function returns.
pub fn classify(doc: &Document, profile: &Profile) -> Result<Classification, EngineError> {
    let page_count = doc.page_count();
    let sample_n = profile.classify_sample_pages;
    let budget = profile.page_budget;

    // Two bounds, and they are not the same thing. The sample count is the classifier's own
    // design bound; the page budget is a resource ceiling that applies to every stage. Whichever
    // is tighter decides how many pages are read, and — the part that matters for honesty —
    // which single reason every unread page carries.
    let pages_sampled = page_count.min(sample_n);
    let budget_binds = budget
        .max_pages_to_process()
        .is_some_and(|b| b < pages_sampled);
    let pages_to_scan = match budget.max_pages_to_process() {
        Some(b) => pages_sampled.min(b),
        None => pages_sampled,
    };

    // The reason goes to the **binding** constraint, uniformly, rather than being decided per
    // page. Consider a 80-page document at `N = 8` under a budget of 20: pages 21–80 are outside
    // the budget, so a per-page test would report them `quarantined` — sending a caller to raise
    // a budget that is not what stopped them. At `N = 8` page 30 would not have been read if the
    // budget were lifted entirely, so the sample bound is the operative reason and the one worth
    // acting on.
    let skipped_state = if budget_binds {
        PageState::Quarantined(ethos_parser_core::codes::RESOURCE_LIMIT_PAGES.to_string())
    } else {
        PageState::NotAttempted(lim::CLASSIFY_SAMPLE_BOUND.to_string())
    };

    let mut rows: Vec<PageClassification> = Vec::with_capacity(pages_to_scan as usize);
    let mut scanned = 0u32;
    let mut page_states: Vec<PageStateEntry> = Vec::with_capacity(page_count as usize);

    // The bound. `take` is the whole mechanism: there is no later phase, and adding one would
    // move `pages_content_scanned` and fail `the_sampler_is_bounded_on_a_492_page_document`.
    let content = crate::budget::ContentBudget::default();
    for &(page_number, page_id) in doc.pages().iter().take(pages_to_scan as usize) {
        let tally = tally_page(doc, page_number, page_id, &content)?;
        scanned += 1;
        rows.push(page_row(page_number, tally));
        page_states.push(PageStateEntry {
            index: page_number,
            state: PageState::Processed,
        });
    }

    // Every page the run was authorized to consider gets a disposition, including the ones it
    // deliberately never looked at. Leaving them out would let a caller read "no row for page
    // 300" as "page 300 is empty", which is the failure this whole milestone exists to close.
    for &(page_number, _) in doc.pages().iter().skip(pages_to_scan as usize) {
        page_states.push(PageStateEntry {
            index: page_number,
            state: skipped_state.clone(),
        });
    }

    let mut limitations = lim::classify_limitations(sample_n);
    // A repaired open is never silent: every artifact derived from one says so.
    if let Some(padded) = doc.xref_entries_padded() {
        limitations.push(lim::xref_entry_padded(padded));
    }
    if let Some(trimmed) = doc.bytes_trimmed_after_eof() {
        limitations.push(lim::trailing_bytes_trimmed(trimmed));
    }
    // Neither is an open the empty user password made possible (decision #31).
    if doc.opened_encrypted() {
        limitations.push(lim::encrypted_empty_user_password());
    }
    if budget_binds {
        // Declared exactly when the page states point at it, so the cross-check that every gap
        // names a declared limitation cannot pass for the wrong reason.
        let b = budget
            .max_pages_to_process()
            .expect("a budget that binds is a budget that exists");
        limitations.push(lim::resource_limit_pages(b, page_count));
    }

    let mut ocr_reasons: Vec<OcrNeedReason> = rows
        .iter()
        .flat_map(|r| r.ocr_reasons.iter().copied())
        .collect();
    ocr_reasons.sort_unstable();
    ocr_reasons.dedup();

    let mut layout_reasons: Vec<LayoutComplexityReason> = rows
        .iter()
        .flat_map(|r| r.layout_reasons.iter().copied())
        .collect();
    layout_reasons.sort_unstable();
    layout_reasons.dedup();

    let pages_with_text = rows.iter().filter(|r| r.text_operators > 0).count() as u32;
    let needs_attention = !ocr_reasons.is_empty() || !layout_reasons.is_empty();

    Ok(Classification {
        identity: ArtifactIdentity {
            artifact_type: CLASSIFICATION_ARTIFACT_TYPE.to_string(),
            schema_version: CLASSIFICATION_SCHEMA_VERSION.to_string(),
            parser_version: profile.parser_version.clone(),
            profile_sha256: profile
                .profile_sha256()
                .map_err(|e| EngineError::Malformed {
                    what: "profile".into(),
                    detail: e.to_string(),
                })?,
        },
        source: SourceRef {
            media_type: "application/pdf".to_string(),
            sha256: doc.source_sha256().clone(),
        },
        page_count,
        pages_sampled: pages_to_scan,
        pages_content_scanned: scanned,
        pages_with_text,
        ocr_reasons,
        layout_reasons,
        needs_attention,
        pages: rows,
        assurance: Assurance::new(profile.capabilities, page_count, page_states, limitations)?,
    })
}

/// Walk one page's content stream and resources, counting.
///
/// Counting only: nothing here is emitted as text, and the page's text is interpreted to count the
/// runs it loses and for nothing else ([`count_runs`]).
///
/// # Errors
///
/// The refusal [`crate::extract::page_operations`] gives the page, which is `extract`'s own. A
/// page whose content does not decode used to yield zero tallies here, so a page `extract` refuses
/// for an undecodable filter was classified `no-text`, exit 1: an observation this reader never
/// made (review 2026-09-26). `docs/01-CONTRACT.md` §8 makes such a page a refusal, and
/// `docs/history/03-V0-SCOPE.md` §3.1 gives classify exit 2 for it.
fn tally_page(
    doc: &Document,
    page_number: u32,
    page_id: lopdf::ObjectId,
    content: &crate::budget::ContentBudget,
) -> Result<PageTally, EngineError> {
    let mut t = PageTally::default();

    let (operations, cost) =
        crate::extract::page_operations_whole(doc.inner(), page_number, page_id, content)?;
    let allowance = crate::budget::MAX_PAGE_OPERATIONS.saturating_sub(cost);
    tally_operations(&mut t, &operations)?;

    if let Ok(dict) = doc.inner().get_dictionary(page_id) {
        t.annotations = dict
            .get(b"Annots")
            .ok()
            .and_then(|o| o.as_array().ok())
            .map(|a| a.len() as u32)
            .unwrap_or(0);

        t.image_count = crate::extract::page_resources(doc.inner(), dict)
            .map_or(0, |resources| count_image_xobjects(doc, &resources));

        // `docs/30-FORM-XOBJECTS-SCOPE.md` §6. What a page draws through a form is the page's, as
        // `extract` reads it: a page whose whole content is one form is not `no-text`, and a scan
        // drawn inside one is imagery.
        let mut forms = FormTally {
            doc,
            page_dict: dict,
            page_number,
            content,
            left: allowance,
            drawing: Vec::new(),
            seen: std::collections::BTreeSet::new(),
        };
        let names = crate::images::page_xobjects(doc.inner(), dict);
        forms.walk(&operations, &names, &mut t)?;
        t.runs = if t.text_operators == 0 {
            Some((0, 0))
        } else {
            count_runs(doc, dict, page_number, &operations, allowance, names)
        };
    }

    Ok(t)
}

/// The text runs a page loses to its fonts and keeps, as `extract` counts them: its own interpreter
/// over the same operations, fonts and forms (decision #191).
///
/// `None` where that refuses. `extract` refuses the document there; a count is no reason to, so
/// classification answers as it did before it counted. The content budget is the page's own: the
/// document's has been charged for these forms already, by the walk that counted them.
fn count_runs(
    doc: &Document,
    dict: &lopdf::Dictionary,
    page_number: u32,
    operations: &[lopdf::content::Operation],
    allowance: usize,
    xobjects: std::collections::BTreeMap<String, lopdf::ObjectId>,
) -> Option<(u32, u32)> {
    let content = crate::budget::ContentBudget::default();
    let fonts = crate::fonts::load_page_fonts(doc, dict).ok()?;
    let forms =
        crate::form_xobjects::PageForms::new(doc, dict, page_number, &content, allowance, false);
    let resolve = |id| forms.resolve(id);
    let mut interp = crate::content::Interpreter::new(&fonts)
        .with_xobjects(xobjects)
        .with_forms(&resolve, allowance);
    interp.run(operations).ok()?;
    let kept = interp.shown.iter().filter(|run| !run.text.is_empty());
    Some((interp.dropped_runs, kept.count() as u32))
}

/// Count one stream's operations into `t`.
///
/// Counting interprets nothing, and still refuses what extract refuses (review 2026-09-26):
/// an operator Table A.1 does not list is contract §8's hard error, and the v0 scope names it as
/// classify's exit-2 example.
fn tally_operations(
    t: &mut PageTally,
    operations: &[lopdf::content::Operation],
) -> Result<(), EngineError> {
    for op in operations {
        let name = op.operator.as_str();
        crate::ops::Operator::of(name)?;
        if th::TEXT_SHOWING_OPERATORS.contains(&name) {
            t.text_operators += 1;
            t.text_bytes = t
                .text_bytes
                .saturating_add(operand_text_bytes(&op.operands));
        }
        if th::PATH_OPERATORS.contains(&name) {
            t.path_operators += 1;
        }
        if name == th::RECTANGLE_OPERATOR {
            t.rectangles += 1;
        }
    }
    Ok(())
}

/// The forms one page draws, counted each time a `Do` draws one, within the page's operation
/// ceiling and to the depth `extract` enters (`docs/30-FORM-XOBJECTS-SCOPE.md` §7).
struct FormTally<'d> {
    doc: &'d Document,
    page_dict: &'d lopdf::Dictionary,
    page_number: u32,
    content: &'d crate::budget::ContentBudget,
    /// What is left of the page's operation ceiling.
    left: usize,
    /// The forms being counted, innermost last: a form drawing itself is not counted again.
    drawing: Vec<lopdf::ObjectId>,
    /// The forms whose resources' images are counted, once each as a page's are.
    seen: std::collections::BTreeSet<lopdf::ObjectId>,
}

impl FormTally<'_> {
    fn walk(
        &mut self,
        operations: &[lopdf::content::Operation],
        names: &std::collections::BTreeMap<String, lopdf::ObjectId>,
        t: &mut PageTally,
    ) -> Result<(), EngineError> {
        let doc = self.doc.inner();
        for op in operations.iter().filter(|op| op.operator == "Do") {
            let Some(id) = op
                .operands
                .first()
                .and_then(|o| o.as_name().ok())
                .and_then(|n| names.get(String::from_utf8_lossy(n).as_ref()))
                .copied()
            else {
                continue;
            };
            if self.drawing.len() >= crate::form_xobjects::MAX_FORM_DEPTH
                || self.drawing.contains(&id)
            {
                continue;
            }
            let Some((stream, _)) = crate::form_xobjects::form_stream(doc, id) else {
                continue;
            };
            let label = format!("page {}, form {} {} R", self.page_number, id.0, id.1);
            let (form_operations, bytes, cost) = crate::extract::content_operations(
                doc,
                &label,
                vec![id],
                self.left,
                self.content,
                false,
            )?
            .ok_or_else(|| crate::budget::page_operations_past_ceiling(self.page_number))?;
            self.left -= cost;
            self.content.charge(bytes, cost)?;
            tally_operations(t, &form_operations)?;
            let resources = crate::form_xobjects::form_resources(doc, &stream.dict, self.page_dict);
            let first = self.seen.insert(id);
            let inner = resources.map_or_else(Default::default, |r| {
                if first {
                    t.image_count = t
                        .image_count
                        .saturating_add(count_image_xobjects(self.doc, &r));
                }
                crate::images::resource_xobjects(doc, &r)
            });
            self.drawing.push(id);
            self.walk(&form_operations, &inner, t)?;
            self.drawing.pop();
        }
        Ok(())
    }
}

/// Total bytes of string operands, including strings nested in a `TJ` array.
fn operand_text_bytes(operands: &[lopdf::Object]) -> u32 {
    let mut total = 0u32;
    for o in operands {
        match o {
            lopdf::Object::String(bytes, _) => {
                total = total.saturating_add(bytes.len() as u32);
            }
            lopdf::Object::Array(items) => {
                // `TJ` interleaves strings with kerning numbers; only the strings are text.
                total = total.saturating_add(operand_text_bytes(items));
            }
            _ => {}
        }
    }
    total
}

/// Count the image XObjects one resource dictionary names: a page's, or a drawn form's own.
fn count_image_xobjects(doc: &Document, resources: &lopdf::Dictionary) -> u32 {
    let Ok(xobjects) = resources.get(b"XObject") else {
        return 0;
    };
    let Ok(xobjects) = resolve_dict(doc, xobjects) else {
        return 0;
    };

    let mut count = 0;
    for (_, value) in xobjects.iter() {
        let stream_dict = match value {
            lopdf::Object::Reference(id) => doc
                .inner()
                .get_object(*id)
                .ok()
                .and_then(|o| o.as_stream().ok())
                .map(|s| &s.dict),
            lopdf::Object::Stream(s) => Some(&s.dict),
            _ => None,
        };
        if let Some(d) = stream_dict {
            if d.get(b"Subtype")
                .and_then(|o| o.as_name())
                .is_ok_and(|n| n == b"Image")
            {
                count += 1;
            }
        }
    }
    count
}

/// Follow a reference to a dictionary, or read one inline.
fn resolve_dict<'a>(
    doc: &'a Document,
    object: &'a lopdf::Object,
) -> Result<&'a lopdf::Dictionary, ()> {
    match object {
        lopdf::Object::Dictionary(d) => Ok(d),
        lopdf::Object::Reference(id) => doc
            .inner()
            .get_object(*id)
            .ok()
            .and_then(|o| o.as_dict().ok())
            .ok_or(()),
        _ => Err(()),
    }
}

/// Apply the thresholds. Each produces a reason to *report*; none produces a decision.
fn page_row(index: u32, t: PageTally) -> PageClassification {
    let mut ocr: Vec<OcrNeedReason> = Vec::new();
    let mut layout: Vec<LayoutComplexityReason> = Vec::new();

    let has_text = t.text_operators > 0;
    let has_images = t.image_count > 0;

    if !has_text {
        ocr.push(OcrNeedReason::NoText);
        if has_images {
            // No text plus imagery is the shape of a page-scan.
            ocr.push(OcrNeedReason::Scanned);
        }
        if t.path_operators >= th::VECTOR_TEXT_MIN_PATH_OPS {
            ocr.push(OcrNeedReason::VectorText);
        }
    } else if t.text_bytes < th::SPARSE_TEXT_MAX_BYTES && has_images {
        // Short text ALONGSIDE imagery. Short text on its own is a short page, not a sparse one —
        // see `thresholds::SPARSE_TEXT_MAX_BYTES` for the trap this avoids.
        ocr.push(OcrNeedReason::SparseText);
    }

    if has_images {
        ocr.push(OcrNeedReason::EmbeddedImages);
    }
    // Any lost run, with no threshold: the counts are on the row and the caller's policy is its own.
    if t.runs.is_some_and(|(lost, _)| lost > 0) {
        ocr.push(OcrNeedReason::BrokenFontEncoding);
    }
    if t.annotations > 0 {
        ocr.push(OcrNeedReason::AnnotationText);
    }

    if t.rectangles >= th::TABLE_LIKELY_MIN_RECTANGLES {
        layout.push(LayoutComplexityReason::TableLikely);
    }
    if t.path_operators >= th::DENSE_GRAPHICS_MIN_PATH_OPS {
        layout.push(LayoutComplexityReason::DenseGraphics);
    }

    ocr.sort_unstable();
    ocr.dedup();
    layout.sort_unstable();
    layout.dedup();

    PageClassification {
        index,
        text_bytes: t.text_bytes,
        text_operators: t.text_operators,
        image_count: t.image_count,
        path_operators: t.path_operators,
        rectangles: t.rectangles,
        annotations: t.annotations,
        text_runs_lost: t.runs.map(|(lost, _)| lost),
        text_runs_kept: t.runs.map(|(_, kept)| kept),
        ocr_reasons: ocr,
        layout_reasons: layout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(t: PageTally) -> PageClassification {
        page_row(1, t)
    }

    #[test]
    fn short_text_without_imagery_is_not_sparse() {
        // The trap both surveyed classifiers fall into on `synthetic/simple-text`. A twenty-byte
        // page with nothing else on it is a short page.
        let r = row(PageTally {
            text_bytes: 5,
            text_operators: 1,
            ..Default::default()
        });
        assert!(
            r.ocr_reasons.is_empty(),
            "short text alone must fire nothing; got {:?}",
            r.ocr_reasons
        );
    }

    #[test]
    fn short_text_with_imagery_is_sparse() {
        let r = row(PageTally {
            text_bytes: 5,
            text_operators: 1,
            image_count: 1,
            ..Default::default()
        });
        assert!(r.ocr_reasons.contains(&OcrNeedReason::SparseText));
        assert!(r.ocr_reasons.contains(&OcrNeedReason::EmbeddedImages));
    }

    #[test]
    fn no_text_with_imagery_reads_as_scanned() {
        let r = row(PageTally {
            image_count: 1,
            ..Default::default()
        });
        assert!(r.ocr_reasons.contains(&OcrNeedReason::NoText));
        assert!(r.ocr_reasons.contains(&OcrNeedReason::Scanned));
    }

    #[test]
    fn no_text_without_imagery_is_only_no_text() {
        let r = row(PageTally::default());
        assert_eq!(r.ocr_reasons, vec![OcrNeedReason::NoText]);
    }

    #[test]
    fn table_likely_never_lands_on_the_ocr_axis() {
        let r = row(PageTally {
            text_bytes: 500,
            text_operators: 50,
            rectangles: th::TABLE_LIKELY_MIN_RECTANGLES,
            path_operators: th::TABLE_LIKELY_MIN_RECTANGLES,
            ..Default::default()
        });
        assert_eq!(r.layout_reasons, vec![LayoutComplexityReason::TableLikely]);
        assert!(
            r.ocr_reasons.is_empty(),
            "a table is not a reason to run OCR; got {:?}",
            r.ocr_reasons
        );
    }

    #[test]
    fn thresholds_are_inclusive_at_the_boundary() {
        let below = row(PageTally {
            text_operators: 1,
            text_bytes: 100,
            rectangles: th::TABLE_LIKELY_MIN_RECTANGLES - 1,
            ..Default::default()
        });
        assert!(below.layout_reasons.is_empty());

        let at = row(PageTally {
            text_operators: 1,
            text_bytes: 100,
            rectangles: th::TABLE_LIKELY_MIN_RECTANGLES,
            ..Default::default()
        });
        assert_eq!(at.layout_reasons, vec![LayoutComplexityReason::TableLikely]);
    }

    #[test]
    fn vector_text_needs_the_absence_of_text() {
        let with_text = row(PageTally {
            text_operators: 10,
            text_bytes: 200,
            path_operators: th::VECTOR_TEXT_MIN_PATH_OPS,
            ..Default::default()
        });
        assert!(!with_text.ocr_reasons.contains(&OcrNeedReason::VectorText));

        let without = row(PageTally {
            path_operators: th::VECTOR_TEXT_MIN_PATH_OPS,
            ..Default::default()
        });
        assert!(without.ocr_reasons.contains(&OcrNeedReason::VectorText));
    }

    #[test]
    fn reason_lists_are_sorted_and_deduplicated() {
        let r = row(PageTally {
            image_count: 3,
            annotations: 2,
            path_operators: th::DENSE_GRAPHICS_MIN_PATH_OPS,
            rectangles: th::TABLE_LIKELY_MIN_RECTANGLES,
            ..Default::default()
        });
        let mut sorted = r.ocr_reasons.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(r.ocr_reasons, sorted, "emitted order must be canonical");

        let mut ls = r.layout_reasons.clone();
        ls.sort_unstable();
        ls.dedup();
        assert_eq!(r.layout_reasons, ls);
    }

    #[test]
    fn tj_array_strings_are_counted_and_kerning_numbers_are_not() {
        let operands = vec![lopdf::Object::Array(vec![
            lopdf::Object::String(b"Hello".to_vec(), lopdf::StringFormat::Literal),
            lopdf::Object::Integer(-250),
            lopdf::Object::String(b"World".to_vec(), lopdf::StringFormat::Literal),
        ])];
        assert_eq!(operand_text_bytes(&operands), 10);
    }
}
