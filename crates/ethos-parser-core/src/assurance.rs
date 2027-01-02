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

//! The extraction-assurance state — the L1 gate (`docs/01-CONTRACT.md` §7).
//!
//! L1's achievement condition names capability declarations explicitly: *"a versioned
//! processor/profile produced a representation with declared capabilities and an
//! extraction-assurance state."* **An artifact without them has not reached "extracted,"
//! regardless of how good its text is.**
//!
//! # The four things an artifact must say
//!
//! | Block | Answers |
//! | --- | --- |
//! | [`Capabilities`] | What this *profile* can do at all |
//! | [`Limitation`] | What it could not do — on the profile, on this document, or on one page |
//! | [`PageState`] | What happened to each authorized page |
//! | [`CoverageSummary`] | The reconciliation: authorized == the sum of the dispositions |
//!
//! Plus [`ProcessingTerminalState`], which makes partial processing a **first-class outcome**
//! rather than "success with some pages missing". A verification over a partially processed
//! document must never render as a clean verification of the whole document, and the only way to
//! guarantee that is to make "complete" impossible to claim when a gap exists — which is why
//! [`Assurance::new`] computes the terminal state from the page states instead of accepting one.
//!
//! # Capability-limited beats negative
//!
//! Workbench rule 4: **absence of extractable content is never evidence of absence in the
//! source.** [`page_binding_status`] is the function that enforces it. A query bound to a page
//! that failed, was quarantined, or was never attempted returns
//! [`PageBindingResult::CapabilityLimited`] carrying the limitation code — never a boolean
//! "not present", which is the shape that turns "we could not read page 7" into "page 7 does not
//! say that".
//!
//! # No confidence
//!
//! Nothing here summarises quality. There is no score, no grade, and no implied `1.0`: a
//! processor with no uncertainty to report emits an **absent field**, and v0 has no uncertainty
//! to report at all because every node is read by a deterministic reader
//! (`docs/01-CONTRACT.md` §9.1).

use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::profile::Capabilities;

/// Stable limitation codes owned by the contract layer.
///
/// **Wire spelling is kebab-case and stable**: callers match on these strings, so renaming one is
/// a schema change, not a refactor. Codes here are format-independent — every one of them is
/// derivable from [`Capabilities`] or from a run-level budget. Format-specific codes (a PDF
/// backend's xref strictness, an undescended form XObject) belong to the crate that owns the
/// format; `ethos-parser-core` never learns what a PDF is (`docs/04-ARCHITECTURE.md` §1).
pub mod codes {
    /// [`crate::Capabilities::spans`] is false: no text spans are emitted.
    pub const SPANS_NOT_EMITTED: &str = "spans-not-emitted";
    /// [`crate::Capabilities::char_offsets`] is false: spans carry no character offsets.
    pub const CHAR_OFFSETS_NOT_EMITTED: &str = "char-offsets-not-emitted";
    /// [`crate::Capabilities::tables`] is false: no table is detected or emitted.
    pub const TABLES_NOT_EXTRACTED: &str = "tables-not-extracted";

    /// Parts of an office package that carry text and were not read (v2-S2).
    ///
    /// **Anydoc's A14, declared erasure, applied to a package rather than a page.** A `.docx`
    /// commonly carries headers, footers, footnotes, endnotes and comments as their own parts,
    /// and v2-S2 read `word/document.xml` alone; since decision #136 the headers, footers and
    /// footnotes it references are read, and the rest stay counted here. A reader that silently returned the body would
    /// let a caller conclude a phrase is absent from a document that contains it — so the parts
    /// are counted and named, and the count is the honest measure of what this artifact is not.
    pub const OFFICE_PARTS_NOT_READ: &str = "office-parts-not-read";
    /// Parts of an office package that carry an **embedded asset** and were not read (v2-S11).
    ///
    /// **A second bucket rather than a wider first one, and the reason is the sentence above.**
    /// [`OFFICE_PARTS_NOT_READ`]'s message says its parts *carry text* and names the kinds —
    /// headers, footers, footnotes, charts, speaker notes. A PNG carries none. Folding
    /// `word/media/image1.png` into that count would have left a shipped sentence false about
    /// every file it fired on, which is a counter's **meaning** changing in place under a name
    /// that did not move — the one thing v2-S9.1 was forbidden from doing when it repaired the
    /// arithmetic behind these numbers.
    ///
    /// The two counts answer two questions a caller asks for different reasons. *"Words are
    /// missing from this artifact and here is roughly where"* sends a reader to a header. *"This
    /// package carries things that are not words at all"* tells a reader that no amount of
    /// re-reading the text will surface them, because there is no text to surface — the honest
    /// answer to **A14**'s *how much*, per kind. Forty images and forty unread headers are
    /// different facts, and one number cannot say both.
    ///
    /// **Not a node, and no bytes.** Nothing here is read, decoded, hashed or emitted. A media
    /// part has no text, no address a citation could land on and no geometry, so a node for one
    /// would be a node nobody can cite. The count is the whole of what this engine claims.
    ///
    /// ODT, ODS, ODP and EPUB do not use this code and their numbers are unchanged: their buckets
    /// already count **every** entry the reader did not consume, media included, and their prose
    /// already says so. This code exists because the three OOXML readers ask the narrower question.
    pub const OFFICE_EMBEDDED_PARTS_NOT_READ: &str = "office-embedded-parts-not-read";
    /// Spreadsheet number cells whose number format this build does not render (decision #135).
    ///
    /// The cell's text is its stored value — `46339`, not the date it shows — and the count says
    /// how many cells read that way. [`crate::XLSX_TEXT_CODE_RULE_V4`] lists the codes rendered.
    pub const OFFICE_NUMBER_FORMATS_NOT_RENDERED: &str = "office-number-formats-not-rendered";
    /// Office tables a file states and this build does not emit as a table (decision #135): those
    /// that would take one document's tables past [`crate::OFFICE_TABLE_MAX_SLOTS`] slots between
    /// them. Their cells are still nodes, projected one block each, and the count says how many
    /// tables read that way.
    pub const OFFICE_TABLES_NOT_BUILT: &str = "office-tables-not-built";
    /// Office table cells holding text that a merge covers, so they take no slot (decision
    /// #135): a cell inside another's merged range, or one marked `hMerge`/`vMerge`. The
    /// application shows the merge; the text stays in nodes, projected after the table.
    pub const OFFICE_COVERED_CELLS_NOT_PLACED: &str = "office-covered-cells-not-placed";
    /// Spreadsheet dates under built-in number format 14 or 22, which Excel shows in the reader's
    /// own short-date order, written `yyyy-mm-dd` by this build: an order it chose, not one the
    /// file states (decision #135).
    pub const OFFICE_LOCALE_DATES_WRITTEN_ISO: &str = "office-locale-dates-written-iso";
    /// A table edge the document never drew is **not supplied**, so a grid can come back short.
    ///
    /// The leftover after v1-S8, and the third code to hold this position. Each replaced its
    /// predecessor outright rather than rewording it, because a limitation that survives the gap
    /// it describes is worse than none — a reader acts on it:
    ///
    /// | slice | code | what it said | why it went |
    /// | --- | --- | --- | --- |
    /// | v1-S1 | `unruled-tables-not-detected` | alignment is never inspected | `unruled-align-v1` shipped at S2 |
    /// | v1-S2 | `stroke-ruled-tables-not-detected` | a grid drawn as bare ruling lines is missed | `stroke-ruled-v1` shipped at S8 |
    /// | v1-S8 | this | an edge nobody drew is not invented to complete a grid | — |
    ///
    /// **What it says, and it is the consequence a consumer is most likely to meet.** All three
    /// rules report only what the page actually put down. `stroke-ruled-v1` takes rows to be the
    /// regions *between* ruling lines, so *n* baselines bound *n − 1* rows — and a form ruled
    /// underneath each cell never draws the top edge of its first row. Such a table is emitted
    /// **one row short**, with its remaining rows numbered from zero, rather than completed with a
    /// coordinate no operator in the file produced. Measured on `cfpb-home-loan-toolkit` page 13,
    /// whose tagged 8 × 4 loan worksheet is drawn as 32 horizontal rules and comes back as a 7 × 4.
    ///
    /// Two narrower misses sit under the same heading, for the same reason:
    ///
    /// - **Rows come from horizontal rules.** Vertical ink is read only to corroborate that a
    ///   column boundary was drawn, so a grid ruled down its columns and not across its rows
    ///   implies no rows here and is not emitted.
    /// - **Curves are never flattened into ruling lines**, so a grid drawn with Béziers is missed
    ///   rather than approximated.
    ///
    /// Profile-scoped, because it is true of every document this build reads.
    pub const UNDRAWN_TABLE_EDGES_NOT_SUPPLIED: &str = "undrawn-table-edges-not-supplied";

    /// [`crate::Capabilities::markdown`] is false: no Markdown projection is emitted.
    ///
    /// **The honest state for a profile that declines to project**, and `docs/01-CONTRACT.md` §12
    /// is explicit that declining is respectable: Workbench rule 8 *prefers no projection at all*
    /// to one that severs a citation from its evidence. A build that emits no Markdown has not
    /// failed at anything; it has taken the option checklist O8 keeps open.
    pub const MARKDOWN_NOT_PROJECTED: &str = "markdown-not-projected";

    /// [`crate::Capabilities::html`] is false: no HTML projection is emitted.
    ///
    /// The same honest state [`MARKDOWN_NOT_PROJECTED`] names, for the second projection. A build
    /// that emits no HTML has not failed at anything.
    ///
    /// **There is deliberately no partner for the `true` case.** `markdown` has one —
    /// [`MARKDOWN_TABLE_SPANS_FLATTENED`] — because GFM cannot hold a merge and the artifact owes
    /// the reader that sentence. HTML holds the merge in `<td rowspan>` and invents no header
    /// row, so the erasure is not committed and a matching code would disclose nothing. That is
    /// the whole reason the second projection earns a slice.
    pub const HTML_NOT_PROJECTED: &str = "html-not-projected";

    /// A Markdown projection is emitted, it **does** carry the table grid, and GFM cannot hold a
    /// merged cell (v1.1-S2).
    ///
    /// # What replaced what, and why the old code is gone rather than reworded
    ///
    /// v1.1-S1 declared `markdown-table-structure-not-projected` here: `markdown-linear-v1` emitted
    /// a cell's runs in reading order with no grid around them at all. **`markdown-blocks-v1`
    /// emits a GFM table**, so that sentence is now false, and a false limitation is worse than a
    /// missing one because a reader acts on it. Same move v1-S2 and v1-S8 made when they shipped
    /// the rules that retired their own disclosures: delete the code.
    ///
    /// What is left is narrower and it is true of every GFM table there will ever be. GFM has no
    /// `rowspan` and no `colspan`, and its delimiter row makes row 0 a header whatever the
    /// document said. Both are **structural** erasures rather than character ones — the text is
    /// all still there — so this profile-scoped sentence names them and the artifact's own
    /// `coverage.structural_erasures` counts them per document: the delimiter row only on a table
    /// whose row 0 the record does not declare a header (decision #169), as the sentence says.
    pub const MARKDOWN_TABLE_SPANS_FLATTENED: &str = "markdown-table-spans-flattened";

    /// The alignment rule built a candidate lattice on some page and **refused** it.
    ///
    /// Document-scoped and conditional — only present when it actually happened. This is the
    /// near-miss disclosure (`docs/history/09-V1-MILESTONES.md` S2, decision 7): columns that almost
    /// align, a gutter under the floor, or a lattice whose faces are mostly empty produce no
    /// table, and without this the artifact could not distinguish "no grid was implied here"
    /// from "a grid was implied and judged incoherent".
    ///
    /// **Not a confidence score.** It reports that a refusal occurred and which precondition
    /// failed. It never grades how close the candidate came.
    pub const UNRULED_TABLE_CANDIDATE_REFUSED: &str = "unruled-table-candidate-refused";
    /// The **ruled** rule built a candidate lattice from painted rectangles and refused it
    /// (v1-S7b).
    ///
    /// The companion to [`UNRULED_TABLE_CANDIDATE_REFUSED`], and it exists for the same reason:
    /// without it, a page where a grid was implied and judged incoherent is indistinguishable from
    /// a page that drew no rectangles at all. Both say `tables: []`.
    ///
    /// **It arrived late, and not because the path was cold.** Measured on the four real
    /// documents, the ruled rule refuses **556 of 602 pages** and did so in total silence before
    /// this code existed — 481 of `nist-sp-800-53r5`'s 492 among them. What went unnoticed was
    /// narrower: under `ruled-rects-v1` a page-background rectangle satisfied coverage for every
    /// face at once, so the specific case of scattered decoration on a panel produced a *table*
    /// instead of a refusal. `ruled-rects-v2` closed that, and finding it is what made the
    /// surrounding silence visible.
    ///
    /// **Not a confidence score**, exactly as for the unruled one: it names the precondition that
    /// failed and never grades how close the rectangles came.
    pub const RULED_TABLE_CANDIDATE_REFUSED: &str = "ruled-table-candidate-refused";
    /// The **stroke-ruled** rule built a candidate band from ruling lines and refused it (v1-S8).
    ///
    /// The third of the set, and the one with the busiest path: a band is built wherever two
    /// consecutive rows of rules end at the same x positions, which happens on any document that
    /// draws lines, and most of those are refused. Without this, a page whose ruling lines implied
    /// a grid the author never actually divided would be indistinguishable from a page that drew
    /// no lines at all.
    ///
    /// **The parked `stroke-ruled-v1` never had it**, and its own revival notes
    /// (`docs/attic/stroke-ruled-v1/README.md` at commit `76b3b34`) called that the slice's one
    /// real incompleteness: refusals returned an empty vector and said nothing, so the
    /// rule declined bands in silence. Wiring it was a precondition of shipping the rule at all —
    /// standing rule 3, no silent drop.
    ///
    /// **Not a confidence score**, exactly as for the other two: it names the precondition that
    /// failed and never grades how close the ruling lines came.
    pub const STROKE_RULED_TABLE_CANDIDATE_REFUSED: &str = "stroke-ruled-table-candidate-refused";
    /// The **tracks** rule grew a candidate from the whitespace across a page's lines and refused
    /// it (decision #182).
    ///
    /// The fourth of the set, and the one whose absence cost the most. The other three have
    /// declared their refusals since the slices that shipped them; `whitespace-tracks-v16` —
    /// which finds most of the tables this engine emits — declined in total silence, so a page
    /// where lines shared tracks and a clause of the rule rejected them was indistinguishable
    /// from a page whose text implied no grid at all. Measured over three corpora before this
    /// code existed: **189 documents hold a table in ground truth, emit none, and declare a
    /// refusal from `unruled-align-v1` or `ruled-rects-v14` instead** — a reason from a rule that
    /// was not the one that would have had to fire. On 187 of them this rule ran and said
    /// nothing. That is why the reason it carries is per clause and not a single sentence: the
    /// clause is the whole information.
    ///
    /// **Not a confidence score**, exactly as for the other three: it names the clause that
    /// declined and never grades how close the lines came.
    pub const TRACKS_TABLE_CANDIDATE_REFUSED: &str = "tracks-table-candidate-refused";
    /// The **line-chart** rule stopped on some pages before it had compared every line they draw,
    /// and read no table there (decision #215).
    ///
    /// Document-scoped, and only present when it happened: comparing the lines had cost what one
    /// page is given. Declared because a page whose line chart was not looked at is not a page
    /// with none.
    pub const LINE_CHART_RULE_STOPPED: &str = "line-chart-rule-stopped";
    /// [`crate::Capabilities::measured_ink_boxes`] is false: geometry is typed-absent throughout.
    pub const MEASURED_INK_BOXES_NOT_EMITTED: &str = "measured-ink-boxes-not-emitted";
    /// [`crate::Capabilities::multi_column_reading_order`] is false: order is single-column.
    ///
    /// **The limitation v0 had to declare explicitly** (`docs/history/03-V0-SCOPE.md` §3.2). A two-column
    /// document was read in the wrong order and the artifact said so, rather than silently
    /// producing interleaved text.
    ///
    /// **Not on the default profile since v1-S5**, which shipped the rule. Kept, not deleted: a
    /// profile may still turn the capability off, and when it does this is the true statement
    /// about what that profile emits. A limitation code that exists only for the profiles it is
    /// true of is the S3 lesson — `structural-locators-not-claimed` survived its slice the same
    /// way.
    pub const MULTI_COLUMN_READING_ORDER: &str = "multi-column-reading-order";
    /// Text on this document was drawn in an invisible rendering mode (v1-S6).
    ///
    /// **A count of an observation, not a warning.** Every affected run is still in the artifact,
    /// with its text and its origin; this says how many there are so a consumer reading a summary
    /// learns of them without diffing node lists.
    pub const INVISIBLE_RENDER_MODE_TEXT: &str = "invisible-render-mode-text";
    /// Text on this document sits outside the visible page box (v1-S6).
    ///
    /// Same posture as [`INVISIBLE_RENDER_MODE_TEXT`]: counted, never removed.
    pub const OFF_PAGE_TEXT: &str = "off-page-text";
    /// Text on this document was drawn with a rendered em under one point (decision #139).
    ///
    /// Same posture as [`INVISIBLE_RENDER_MODE_TEXT`]: counted, never removed.
    pub const TINY_TEXT: &str = "tiny-text";
    /// Text on this document lies in optional content its default configuration hides (decision
    /// #139). Same posture as [`INVISIBLE_RENDER_MODE_TEXT`]: counted, never removed.
    pub const HIDDEN_LAYER_TEXT: &str = "hidden-layer-text";
    /// Text on this document is filled in the colour of what was painted beneath it, or white
    /// where nothing was (decision #139). Same posture as [`INVISIBLE_RENDER_MODE_TEXT`]: counted,
    /// never removed.
    pub const FILL_MATCHES_BACKGROUND_TEXT: &str = "fill-matches-background-text";
    /// Runs inside optional content an `/OCMD` membership dictionary governs, which this profile
    /// does not evaluate (decision #139): whether a viewer shows them is not known, and they carry
    /// no `hidden-layer` finding. Document-scoped and counted.
    pub const OPTIONAL_CONTENT_MEMBERSHIP_NOT_EVALUATED: &str =
        "optional-content-membership-not-evaluated";
    /// Form XObjects were drawn on this document and not descended into (v2.2-S2).
    ///
    /// **Document-scoped, where `form-xobject-text-not-descended` is profile-scoped**, and the
    /// pair is the point. The profile one is on every artifact this engine writes — including
    /// documents containing no XObject at all — so it states what the engine never does. This one
    /// says it happened *here*, and how often. Without it a page whose whole content is
    /// `q /Xf1 Do Q` emits zero nodes with `pages_failed: 0`, and nothing distinguishes it from a
    /// blank page.
    pub const FORM_XOBJECTS_NOT_DESCENDED: &str = "form-xobjects-not-descended";
    /// A page that showed no text and placed an image was not read by the recognizer the profile
    /// pins (v3, `docs/35-OCR-SCOPE.md` §7). Page-scoped, its reason named in the detail. Under a
    /// profile that pins none, a page `--ocr` would read is counted here as `ocr-not-requested`
    /// (decision #132).
    pub const SCANNED_PAGE_NOT_RECOGNIZED: &str = "scanned-page-not-recognized";
    /// A page its fonts left text undecoded on, read from its drawing instead under a profile that
    /// pins a renderer (decision #199). Page-scoped. Its extracted runs stay in the record, in no
    /// line, block or table, and Markdown, HTML and the element view write its recognized runs in
    /// their place.
    pub const BROKEN_FONT_PAGE_RECOGNIZED: &str = "broken-font-page-recognized";
    /// Such a page not read from its drawing, its reason named in the detail (decision #199). It
    /// keeps its extracted runs as they were.
    pub const BROKEN_FONT_PAGE_NOT_RECOGNIZED: &str = "broken-font-page-not-recognized";
    /// Recognized words left unwritten because the page's visible box does not show where they lie.
    pub const RECOGNIZED_WORDS_OUTSIDE_VISIBLE_BOX: &str = "recognized-words-outside-visible-box";
    /// Recognized words left unwritten because a drawn run's box lies where they would, on a page
    /// read as a scan carrying a few drawn words (decision #161).
    pub const RECOGNIZED_WORDS_UNDER_DRAWN_TEXT: &str = "recognized-words-under-drawn-text";
    /// Under the OCR profile: text turned within an upright page is not turned before it is read;
    /// a whole page turned is (decision #153).
    pub const RECOGNIZED_TEXT_ORIENTATION_NOT_CORRECTED: &str =
        "recognized-text-orientation-not-corrected";
    /// Under the OCR profile: a recognized run has no font, so no emphasis and no font size.
    pub const RECOGNIZED_TEXT_HAS_NO_FONT: &str = "recognized-text-has-no-font";
    /// An image file read as one page that is its pixel grid, one pixel to one point (v3,
    /// `docs/35-OCR-SCOPE.md` §4): the resolution it declares is not read.
    pub const IMAGE_RESOLUTION_NOT_READ: &str = "image-resolution-not-read";
    /// Marked-content ids opened inside form XObjects bind nothing
    /// (`docs/30-FORM-XOBJECTS-SCOPE.md` §7).
    ///
    /// Document-scoped and conditional. Such an id indexes the form's own `/StructParents`, which
    /// this reader does not open; read as the page's id it would bind the form's text to whatever
    /// element the page's id names, so the runs inside carry no id instead, and this says how many
    /// sequences that was.
    pub const FORM_XOBJECT_MCIDS_NOT_BOUND: &str = "form-xobject-mcids-not-bound";
    /// Low-contrast text is not detected, at any threshold (v1-S6).
    ///
    /// The leftover beside the findings that did ship. Since decision #139 the PDF reader
    /// compares a run's fill with the fill painted beneath it, operand for operand
    /// ([`crate::TextFinding::FillMatchesBackground`]), which catches white on white and nothing
    /// that is merely faint: `/ExtGState` is never resolved, so alpha is unreachable, and no
    /// colour is converted or measured against another. Detecting contrast would need a
    /// threshold, and a threshold over appearance is the `garbled` trap this project already
    /// refuses once.
    pub const LOW_CONTRAST_NOT_DETECTED: &str = "low-contrast-not-detected";
    /// The document's own author-declared metadata is not read, under any profile.
    ///
    /// **Unconditional and profile-scoped, exactly like [`LOW_CONTRAST_NOT_DETECTED`]**, and for
    /// the same reason: no code path in this workspace opens a metadata part for its values, so
    /// the sentence is true of every run under every profile this build can produce.
    ///
    /// **Profile scope rather than document scope**, because [`super::LimitationScope::Document`]
    /// means *declared only where it actually applies*, and knowing whether THIS document carries
    /// an `/Info` dictionary would mean reading it. The gap belongs to the profile, not to the
    /// document.
    ///
    /// **Not partnered to a [`Capabilities`] flag, deliberately.** A capability claims that *this
    /// profile looks*; this profile does not look. A flag belongs to the slice that ships a
    /// reader, where it would move `profile_sha256` for a real change in what an artifact
    /// contains rather than to record a `false`.
    pub const DOCUMENT_METADATA_NOT_READ: &str = "document-metadata-not-read";
    /// Inline images are counted and not emitted as nodes (v1-S6).
    ///
    /// `BI`/`ID`/`EI` embeds sample data directly in the content stream rather than in an XObject,
    /// so it has no object number to address and no stream to digest independently. It is counted
    /// so that "this page has no image nodes" cannot be read as "this page has no images".
    pub const INLINE_IMAGES_NOT_EMITTED: &str = "inline-images-not-emitted";
    /// Right-to-left text is reported in the order the page drew it, unreordered.
    ///
    /// **Document-scoped and conditional**, unlike [`LOW_CONTRAST_NOT_DETECTED`] and
    /// [`DOCUMENT_METADATA_NOT_READ`]: whether a document holds right-to-left scalars is a fact
    /// about *that document*, and the reader already has its text, so the condition is measurable
    /// rather than a guess.
    ///
    /// A producer whose layout engine has resolved bidi draws Hebrew or Arabic in **visual**
    /// order, so the run's text is the logical word reversed. This engine applies no bidi
    /// algorithm anywhere — doing so would reorder characters no byte of the page put in that
    /// order. The consequence a consumer cannot otherwise see: **a quote copied out of a viewer
    /// matches this text, and a quote typed in logical order does not.**
    pub const RIGHT_TO_LEFT_NOT_REORDERED: &str = "right-to-left-not-reordered";
    /// Text runs holding `U+FFFD` because a font of the document maps a code to it (review
    /// 2026-09-26).
    ///
    /// **Document-scoped and conditional**, as [`RIGHT_TO_LEFT_NOT_REORDERED`] is: the reader has
    /// the text in hand. This engine never puts `U+FFFD` in a run itself — a code no mapping names
    /// drops its run under `broken-font-encoding` — so every one in a run is the document's own
    /// statement, read as written, and counted because nothing downstream can otherwise tell it
    /// from a substitution.
    pub const REPLACEMENT_CHARACTER_IN_TEXT: &str = "replacement-character-in-text";
    /// Text runs holding a control character that is not white space (decision #192).
    ///
    /// Document-scoped, conditional and counted, as [`REPLACEMENT_CHARACTER_IN_TEXT`] is: the
    /// character is kept as read, mostly as a font of the document maps a code to it, and a font's
    /// character map can be wrong in a way nothing downstream can otherwise see. A fact, not a
    /// verdict on the text.
    pub const CONTROL_CHARACTER_IN_TEXT: &str = "control-character-in-text";
    /// Text runs holding a private-use character (decision #192). Counted as
    /// [`CONTROL_CHARACTER_IN_TEXT`] is: Unicode gives such a value no meaning of its own.
    pub const PRIVATE_USE_CHARACTER_IN_TEXT: &str = "private-use-character-in-text";
    /// `/ActualText`, `/Alt` and `/E` are not read (review 2026-09-26).
    ///
    /// **Document-scoped and conditional**: declared where a marked-content property list or a
    /// structure element carries one. Each is the document's own text for what it marks —
    /// replacement text, an alternate description, the expansion of an abbreviation (PDF 32000-1
    /// §14.9.3–§14.9.5) — and a viewer copying text may give `/ActualText` where this engine gives
    /// the glyphs drawn.
    pub const ACTUAL_TEXT_NOT_READ: &str = "actual-text-not-read";
    /// The document's own declared outline is not read (`docs/29-OUTLINES-SCOPE.md`).
    ///
    /// Partners a **false** [`Capabilities::outlines`], and exists so that
    /// `RepresentationPayload::outlines` being an empty array cannot read as *"the reader
    /// looked and the catalog named none"*. It means nobody looked, and an empty array on its
    /// own cannot say which.
    pub const OUTLINES_NOT_READ: &str = "outlines-not-read";
    /// No figure region is inferred from the paths a page paints (decision #46,
    /// `docs/34-FIGURE-REGIONS-SCOPE.md`).
    ///
    /// Partners a **false** [`Capabilities::figures`], and exists so that
    /// `RepresentationPayload::figures` being an empty array cannot read as *"the rule looked and
    /// found none"*. It means nobody looked.
    pub const FIGURES_NOT_DETECTED: &str = "figures-not-detected";
    /// This document's catalog declares no outline (`docs/29-OUTLINES-SCOPE.md`).
    ///
    /// Document-scoped, on `untagged-structure-tree-absent`'s precedent: a statement about the
    /// DOCUMENT, where [`OUTLINES_NOT_READ`] is a statement about the profile.
    pub const OUTLINE_ABSENT: &str = "outline-absent";
    /// Outline titles holding a byte this engine will not decode, counted.
    pub const OUTLINE_TITLE_UNDECODABLE: &str = "outline-title-undecodable";
    /// Runs whose string ends part-way through a character code, read as Ghostscript renders it
    /// and counted (review 2026-09-26).
    pub const STRING_ENDS_MID_CODE: &str = "string-ends-mid-code";
    /// Outline destinations that named no page of this document, counted.
    pub const OUTLINE_DESTINATION_UNRESOLVED: &str = "outline-destination-unresolved";
    /// [`crate::Capabilities::images`] is true: what an image node does and does not say.
    pub const IMAGE_PAYLOAD_NOT_EMBEDDED: &str = "image-payload-not-embedded";
    /// A composite font's code width came from its `/ToUnicode` codespace (v1-S6.1).
    ///
    /// The declared interim: `/Encoding` CMaps are not parsed, so a Type0 font's width comes from
    /// the wrong authority. Right for `Identity-H`, unverified otherwise, and said out loud
    /// because the simple-font half of the same decision was wrong for six slices in silence.
    pub const COMPOSITE_FONT_CODES_FROM_TOUNICODE: &str = "composite-font-codes-from-tounicode";
    /// A `Do` named an XObject this profile could not resolve (v1-S6).
    pub const XOBJECT_NAME_UNRESOLVED: &str = "xobject-name-unresolved";
    /// [`crate::Capabilities::images`] is false: no image is located or fingerprinted.
    pub const IMAGES_NOT_EMITTED: &str = "images-not-emitted";
    /// [`crate::Capabilities::page_screenshots`] is false: no page raster is produced.
    pub const PAGE_RASTER_NOT_EMITTED: &str = "page-raster-not-emitted";
    /// [`crate::Capabilities::multi_column_reading_order`] is true: the rule reads geometry only.
    ///
    /// The narrower leftover that replaced [`MULTI_COLUMN_READING_ORDER`] on the default
    /// profile at v1-S5 — the same move `stroke-ruled-tables-not-detected` made when the
    /// alignment rule retired `unruled-tables-not-detected`.
    pub const READING_ORDER_GEOMETRIC_ONLY: &str = "reading-order-geometric-only";
    /// The leading-gap block cut reads vertical whitespace against a band's modal leading and
    /// nothing else (0.55.0's `TextRunAttributes::block`).
    ///
    /// The partner of [`READING_ORDER_GEOMETRIC_ONLY`] for the cut's horizontal half, and declared
    /// for the same reason: the field says less than its name may suggest, and a consumer must
    /// not read past it. Four things it states, none of which was on the wire before it existed —
    /// they stood in `blocks.rs` comments, where no consumer reads. The index is computed from
    /// vertical whitespace against the band's own modal leading only. There is **no indent
    /// branch**, so a paragraph break marked by indentation with no extra leading opens no block.
    /// Recall was measured on **one document**: 63.7% of real paragraph breaks at 100% precision
    /// on `nist-sp-800-207`, the only gate document able to carry a real paragraph label. And a
    /// block is **not a paragraph** — no role may be read from it (P14), the line
    /// `docs/19-BLOCK-SUBDIVISION-SCOPE.md` §6 draws.
    ///
    /// Profile-scoped, because every one of those is true of every document this build reads.
    /// Declared by the PDF crate beside its other extract-time profile limitations rather than
    /// derived from a capability here: the capability turns the reading-order rule on, which rule
    /// runs under it is the profile's `reading_order_rule`, and `ethos-parser-core` interprets
    /// neither.
    pub const BLOCK_SUBDIVISION_LEADING_GAP_ONLY: &str = "block-subdivision-leading-gap-only";
    /// [`crate::Capabilities::structural_locators`] is false: no structural address is claimed.
    pub const STRUCTURAL_LOCATORS_NOT_CLAIMED: &str = "structural-locators-not-claimed";

    /// [`crate::Capabilities::form_fields`] is false: the document's form-field tree is not read.
    pub const FORM_FIELDS_NOT_EXTRACTED: &str = "form-fields-not-extracted";

    /// [`crate::Capabilities::annotations`] is false: page annotations are not read.
    pub const ANNOTATIONS_NOT_EXTRACTED: &str = "annotations-not-extracted";

    /// The document carries a dynamic-form packet this profile does not parse (v1-S4).
    ///
    /// Document-scoped and conditional. The packet is an XML form description living beside — or
    /// instead of — the document's static field tree, and parsing it means reading a second format
    /// inside the first (checklist L15). Static fields alongside it are still read; what this
    /// declares is that the *dynamic* form's real content was not, so an empty or sparse field set
    /// on such a document must not be read as "this form is blank".
    pub const XFA_FORMS_NOT_EXTRACTED: &str = "xfa-forms-not-extracted";

    /// A form control names a parent field that could not be resolved (v1-S4).
    ///
    /// Document-scoped and conditional. LiteParse "repairs orphaned widgets in memory" and always
    /// flattens; this engine does neither. The control is emitted with whatever it declares itself
    /// and the unresolved link is **declared**, because a repair nobody recorded is a document
    /// this engine edited on the reader's behalf (checklist L12).
    pub const FORM_FIELD_PARENT_UNRESOLVED: &str = "form-field-parent-unresolved";

    /// Form field values and annotation `/Contents` holding bytes this engine will not decode,
    /// counted (review 2026-09-26).
    ///
    /// Document-scoped and conditional, as [`OUTLINE_TITLE_UNDECODABLE`] is for a title: such a
    /// field carries the value `unsupported`, and such an annotation no text.
    pub const FORM_ANNOTATION_TEXT_UNDECODABLE: &str = "form-annotation-text-undecodable";

    /// Check box and radio button widgets whose state this engine does not report (decision #162):
    /// none stated, one not drawn, or a drawn one whose name is not UTF-8.
    ///
    /// Document-scoped and conditional: such a widget's `state` is absent with its reason, and
    /// never read from the field's shared value.
    pub const FORM_FIELD_STATE_NOT_DETERMINABLE: &str = "form-field-state-not-determinable";

    /// Nodes whose kind `ethos.grounding.v1` cannot express, omitted from the projection (v1-S4).
    ///
    /// Document-scoped and conditional, and **distinct from
    /// [`GEOMETRY_ABSENT_NOT_GROUNDABLE`]**: that one means "no ink box could be measured", which
    /// is a gap in what was read. This one means the node was read perfectly well and the target
    /// schema has nowhere to put it. Folding the two together would make one count answer two
    /// questions.
    pub const NON_TEXT_NODES_NOT_PROJECTED: &str = "non-text-nodes-not-projected";

    /// The document declares **no** tagged-structure tree, so no role path exists to report.
    ///
    /// Document-scoped and conditional. The honest answer for an untagged file, and the reason
    /// `capabilities.structural_locators` being true is a claim about *looking* rather than about
    /// finding: this profile read the catalog, found no `/StructTreeRoot`, and invented nothing.
    /// A role deduced from a font size would be indistinguishable on the wire from one the author
    /// wrote, which is the defect the parity checklist records as P14.
    pub const UNTAGGED_STRUCTURE_TREE_ABSENT: &str = "untagged-structure-tree-absent";

    /// The content stream marked text with an id **no structure element claims**.
    ///
    /// Document-scoped and conditional. A real hole in the join, and distinct from an untagged
    /// document: here there *is* a tree and it does not reach this content. The run keeps its bare
    /// marked-content id and gains no role path, because none was found.
    pub const STRUCTURE_MCID_UNBOUND: &str = "structure-mcid-unbound";

    /// The structure tree cites content **no run carried**.
    ///
    /// Document-scoped and conditional. The mirror of [`STRUCTURE_MCID_UNBOUND`]: the tree says
    /// there is content at some `(page, mcid)` and the content stream never marked any. Counted,
    /// and never filled with a fabricated run — an empty node standing in for cited-but-absent
    /// content would be text this engine authored.
    pub const STRUCTURE_ITEM_WITHOUT_CONTENT: &str = "structure-item-without-content";

    /// The structure tree names an object **the file does not hold**.
    ///
    /// Document-scoped and conditional. A `/K` reference to an object the cross-reference table
    /// lists as no object in use, as at offset 0, is read as the null PDF 32000-1 §7.3.10 makes it,
    /// and counted. Whatever element the author meant there is in no role path.
    pub const STRUCTURE_REFERENCE_UNDEFINED: &str = "structure-reference-undefined";

    /// A page this reader could not read, while others in the document read (decision #197).
    ///
    /// Page-scoped and conditional, with `lost` 1: the page. Its state is `unsupported` or
    /// `failed`, as the error was; the detail holds the error. A document none of whose pages
    /// read is refused with its first page's error instead, as before.
    pub const PAGE_NOT_READ: &str = "page-not-read";

    /// The structure tree describes a `/Table` that no detector found.
    ///
    /// Document-scoped and conditional. The tree's claim is reported and **no table is emitted
    /// for it**: cells placed from `/TD` elements alone would be cells this engine positioned,
    /// and a consumer could not tell them from cells reconstructed off the page.
    pub const TAGGED_TABLE_WITHOUT_GEOMETRIC_TABLE: &str = "tagged-table-without-geometric-table";

    /// The structure tree this artifact's role paths come from is **this engine's own**, read
    /// back out of the file (`docs/23-AUTO-TAGGING-SCOPE.md` §4.2).
    ///
    /// Document-scoped and conditional. Declared when the tree carries elements owned by
    /// `/O /EthosParser`: the detail says how many, how many runs bound under them, which rule
    /// names their attribute carries, and the fact it exists to state — the input carried no
    /// author structure tree, so every role path here is this engine's block cut read back and
    /// none is the author's. A disclosure in the limitation slot on the precedent of
    /// [`TAGGED_TABLE_WITHOUT_GEOMETRIC_TABLE`] (v2-S24), and like that code it still names
    /// something missing: an author's structure. [`UNTAGGED_STRUCTURE_TREE_ABSENT`] is **not**
    /// declared beside it, because a tree was read and a role path does exist; its detail would
    /// be false on both counts.
    pub const STRUCTURE_TREE_ENGINE_WRITTEN: &str = "structure-tree-engine-written";

    /// Headings in this artifact were **inferred from the type the page draws**, because the
    /// document declared no structure (decision #29, `docs/28-HEADINGS-SCOPE.md` §5.1) — or,
    /// since decision #94, a structure tree that tags no heading.
    ///
    /// Document-scoped and conditional: declared when the profile's `heading_inference_rule` set
    /// `TextRunAttributes::inferred_heading` on at least one run. The detail states how many
    /// lines the rule fired on, the rule id, the body reference in centipoints it measured on
    /// this document, and the fact it exists to state — every heading here is this engine's
    /// measurement of type and none is the author's. A disclosure in the limitation slot on the
    /// precedent of [`STRUCTURE_TREE_ENGINE_WRITTEN`], and like it, it still names something
    /// missing: the author's structure. [`UNTAGGED_STRUCTURE_TREE_ABSENT`] stays declared beside
    /// it as the precondition, where the catalog declares no `/StructTreeRoot`; on a tree that tags
    /// no heading the detail names that tree as its precondition instead.
    pub const HEADINGS_INFERRED_FROM_TYPE: &str = "headings-inferred-from-type";

    /// A `BDC` supplied its property list **by name**, so any id in it went unread.
    ///
    /// Document-scoped and conditional. PDF 32000-1 §14.6.2 allows a property list to indirect
    /// through the page's `/Properties` resource; this profile does not resolve that, so the
    /// sequence may carry an `/MCID` this reader never saw. Declared because an *unread* id and an
    /// *absent* id are different facts, and only the second means "outside the structure tree".
    pub const MCID_PROPERTY_LIST_BY_NAME: &str = "mcid-property-list-by-name";
    /// A configured page budget stopped processing before the document ended.
    ///
    /// Document-scoped, and only present when the budget actually bit.
    pub const RESOURCE_LIMIT_PAGES: &str = "resource-limit-pages";

    /// Some nodes carry no measurable ink box, so a grounding projection must omit them.
    ///
    /// Document-scoped, and only present when it applies. The count travels in the detail
    /// because `ethos.grounding.v1` is `additionalProperties: false` and cannot carry a
    /// limitation list of its own — so the record is the only place a consumer can come back to
    /// and find out what the projection dropped.
    pub const GEOMETRY_ABSENT_NOT_GROUNDABLE: &str = "geometry-absent-not-groundable";
}

/// How wide a limitation reaches.
///
/// Ordered `Profile < Document < Page` so a normalized limitation list sorts from "this engine
/// can never" down to "this one page could not", which is also the order a reader wants them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
pub enum LimitationScope {
    /// True of every run under this profile, whatever the document. Always declared.
    Profile,
    /// True of this document under this profile. Declared only when it actually applies.
    Document,
    /// True of one **1-based** page.
    Page(u32),
}

/// A named gap: something this profile cannot do, or this document/run could not do.
///
/// **Limitations live in the artifact, not in a doc comment.** A limitation a reviewer can read
/// and a consumer cannot is not a declaration; it is an apology. `05-MILESTONES.md` M4 states
/// the rule as an "Out": *any limitation that exists only in a doc comment*.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limitation {
    /// Stable machine-matchable code, kebab-case. See [`codes`].
    pub code: String,
    /// Human-readable detail. Stable enough to assert on, because a limitation nobody can match
    /// against is only marginally better than an undeclared one.
    pub detail: String,
    /// How far the limitation reaches.
    pub scope: LimitationScope,
    /// How many of what `code` counts this page lost. Absent where the limitation counts no loss
    /// (decision #189).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u32>,
    /// How many of the same this page kept, where that is counted too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<u32>,
}

impl Limitation {
    /// A limitation of the profile itself.
    pub fn profile(code: &str, detail: impl Into<String>) -> Self {
        Self::new(code, detail, LimitationScope::Profile)
    }

    /// A limitation of this document under this profile.
    pub fn document(code: &str, detail: impl Into<String>) -> Self {
        Self::new(code, detail, LimitationScope::Document)
    }

    /// A limitation of one 1-based page.
    pub fn page(index: u32, code: &str, detail: impl Into<String>) -> Self {
        Self::new(code, detail, LimitationScope::Page(index))
    }

    fn new(code: &str, detail: impl Into<String>, scope: LimitationScope) -> Self {
        Self {
            code: code.to_string(),
            detail: detail.into(),
            scope,
            lost: None,
            kept: None,
        }
    }

    /// Sort and deduplicate a limitation list into its canonical order.
    ///
    /// Order on the wire must not depend on the order code happened to append in, or two runs
    /// that observed the same gaps would produce different bytes — and byte identity is a test
    /// here, not an aspiration (`docs/history/05-MILESTONES.md`, standing rule 6).
    pub fn normalize(list: &mut Vec<Self>) {
        list.sort();
        list.dedup();
    }
}

/// What one page of the source lost before the record, as every projection carries it (decision
/// #189): a [`Limitation`] that counts a loss, without its prose.
///
/// **A fact the record states, not a census of its own.** [`crate::Coverage`] counts what a
/// projection left out of the record; this is what the record never held.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceLoss {
    /// The limitation's code, which says what is counted.
    pub code: String,
    /// The **1-based** page.
    pub page: u32,
    /// How many the page lost.
    pub lost: u32,
    /// How many it kept, where that is counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<u32>,
}

impl Capabilities {
    /// Every `false` capability, as a declared profile-scope [`Limitation`].
    ///
    /// This is the mirror of the rule that no capability may be `true` without a proof test: no
    /// capability may be `false` without a declared limitation. Both directions are gated
    /// exhaustively — the destructuring below fails to **compile** when a capability is added
    /// without a code, and `ethos-parser-pdf`'s capability table fails the build when a `true` one
    /// arrives without a named proof.
    ///
    /// Deriving these rather than hand-listing them is what stops the two from drifting: a
    /// capability flipped to `false` in a profile cannot leave a stale "we do this" behind.
    pub fn declared_limitations(&self) -> Vec<Limitation> {
        // Exhaustiveness gate. Adding a capability without a limitation code is a compile error.
        let Capabilities {
            spans,
            char_offsets,
            tables,
            outlines,
            figures,
            measured_ink_boxes,
            multi_column_reading_order,
            structural_locators,
            form_fields,
            annotations,
            images,
            page_screenshots,
            markdown,
            html,
        } = *self;

        let mut out = Vec::new();

        if !spans {
            out.push(Limitation::profile(
                codes::SPANS_NOT_EMITTED,
                "This profile emits no text spans, so no run-level evidence exists to bind a \
                 claim to. An empty node list is a statement about this profile, not about the \
                 document.",
            ));
        }
        if !char_offsets {
            out.push(Limitation::profile(
                codes::CHAR_OFFSETS_NOT_EMITTED,
                "This profile claims no character offsets, so no span in an `ethos.grounding.v1` \
                 artifact projected from a record it produced carries `char_start`/`char_end`, \
                 and the artifact states `capabilities.char_offsets: false`. For a source without \
                 pages that follows from the schema rather than from this profile: grounding \
                 schema 1.1.0 admits no spans there, so an offset has nothing to sit on even \
                 though the record carries runs. A consumer needing `char_start`/`char_end` must \
                 not infer them from concatenation order.",
            ));
        }
        if markdown {
            // **A limitation partnering a TRUE capability**, like the table one below: it declares
            // the scope of what the projection does rather than the absence of one.
            out.push(Limitation::profile(
                codes::MARKDOWN_TABLE_SPANS_FLATTENED,
                "The Markdown projection carries the document's TEXT, its table GRID, and an \
                 Anchor Map that inverts every source byte of both back to representation nodes. \
                 What it cannot carry is a MERGE: GFM has no rowspan and no colspan, so a cell \
                 covering several slots is expanded — its text stays in the origin slot and the \
                 slots it covered come out empty. GFM also has no headerless table, so the \
                 delimiter row after row 0 asserts a header on every table, whether or not the \
                 record states one; the Markdown text reads no cell's `header`, and \
                 `gfm-row-zero-separator-v1` is counted only on a table whose row 0 the record \
                 does not declare a header. Both are structural erasures rather than lost \
                 characters — \
                 every character still reaches the Markdown and the `coverage` census accounts \
                 for it — so each is counted per document in `coverage.structural_erasures` \
                 rather than as a dropped-character bucket that would read `0` and disclose \
                 nothing. A consumer needing the unflattened grid must read `tables` on the \
                 representation, where the spans are intact.",
            ));
        } else {
            out.push(Limitation::profile(
                codes::MARKDOWN_NOT_PROJECTED,
                "This profile emits no Markdown projection. That is a position rather than a gap:                  `docs/01-CONTRACT.md` §12 declines a Markdown projection on Workbench rule 8 — a                  projection sitting between what a retriever ranks and what a citation binds is                  where a locator dies silently — and the parity checklist's O8 records that the                  rule PREFERS no projection at all to one without an Anchor Map. A consumer                  wanting Markdown from this build must project it itself, and owns the                  consequence: a quote taken from that Markdown cannot be inverted to evidence by                  anything this engine emitted.",
            ));
        }
        if !html {
            out.push(Limitation::profile(
                codes::HTML_NOT_PROJECTED,
                "This profile emits no HTML projection. Same position as the Markdown one and \
                 for the same reason (`docs/01-CONTRACT.md` §12, checklist O8): a projection \
                 without an Anchor Map severs a citation from its evidence, and no projection at \
                 all is preferable to one that does. A consumer wanting HTML from this build \
                 must produce it itself, and owns the consequence.",
            ));
        }
        if !outlines {
            out.push(Limitation::profile(
                codes::OUTLINES_NOT_READ,
                "This profile does not read the document's own declared outline, so the \
                 `outlines` array is empty because NOBODY LOOKED — not because the document \
                 declares none. The two are different statements and an empty array cannot \
                 carry both, which is the whole reason this code exists. For a PDF that means \
                 the catalog's `/Outlines` tree is unread: a hierarchy the author wrote down, \
                 not an inference over the page, and therefore not something a consumer can \
                 reconstruct from the nodes. For the office formats it is permanent — an OOXML \
                 or ODF package has no PDF catalog to carry one.",
            ));
        }
        if !figures {
            out.push(Limitation::profile(
                codes::FIGURES_NOT_DETECTED,
                "This profile infers no figure region from the paths a page paints, so the \
                 `figures` array is empty because NOBODY LOOKED — not because the document draws \
                 no chart, diagram or logo. A raster image is still an image node where the \
                 profile emits images; a drawing made of paths has no record at all.",
            ));
        }
        if tables && measured_ink_boxes {
            // **A limitation partnering a TRUE capability**, and not the only one. This said
            // "every other arm here declares what a `false` capability does not do" until
            // v2-S13.5, and that stopped being true at **v1-S5**, three slices before this
            // sentence was rewritten at v1-S8: `multi_column_reading_order` (v1-S5) and `images`
            // (v1-S6) already partnered TRUE capabilities, and `markdown` (v1.1-S2) joined them.
            // Four arms do it, and the other three number themselves in the order they were
            // WRITTEN — which is why `images` below says "the third" and reads correctly.
            // The distinction this draws is still real: MOST arms fire on a `false` capability.
            //
            // v1-S1 declared `unruled-tables-not-detected` here. v1-S2 shipped the alignment rule
            // and replaced it with `stroke-ruled-tables-not-detected`. **v1-S8 ships
            // `stroke-ruled-v1`, so that one is gone in its turn** — each time the code is
            // removed rather than reworded, because a stale limitation is worse than a missing
            // one: a reader acts on it. What is left after three rules is narrower again, and it
            // is about edges rather than about rules — nothing here invents one.
            out.push(Limitation::profile(
                codes::UNDRAWN_TABLE_EDGES_NOT_SUPPLIED,
                "All three table rules report the grid the document DREW, and none of them \
                 supplies an edge nobody drew. A table ruled across its rows and between its \
                 columns but never down its sides is read by `ruled-rects-v14` with its first and \
                 last columns bounded there only by where its rules stop: an outer line counts as \
                 drawn across a row whose rules above and below both run out to it, and nowhere \
                 else. `stroke-ruled-v2` reads rows as the regions \
                 BETWEEN ruling lines, so n baselines bound n-1 rows — and a form ruled \
                 underneath each of its cells never draws the top edge of its first row. Such a \
                 table is emitted ONE ROW SHORT, its remaining rows numbered from zero, rather \
                 than completed with a coordinate no operator in the file produced: a consumer \
                 comparing this grid against the page must expect the offset rather than read it \
                 as a missing cell. Two narrower misses follow from the same discipline. Rows come \
                 from HORIZONTAL rules — vertical ink corroborates that a column boundary was \
                 drawn, and opens one only where it runs across a whole band of ruled rows — so \
                 a grid ruled down its columns and not across its rows implies no rows here and \
                 is not emitted. And curves are never flattened into \
                 ruling lines, so a grid drawn with Béziers is missed rather than approximated.",
            ));
        } else if !tables {
            // Decision #135: `tables` with no measured ink reaches neither arm. That is a page-less
            // profile reading the grid its file states (an XLSX sheet, a PPTX `<a:tbl>`, and since
            // decision #136 a DOCX `<w:tbl>`); no rule the arm above describes runs there — each
            // reads drawn ink — so its scope is not this profile's to declare, and it did look,
            // so it owes no absence either.
            out.push(Limitation::profile(
                codes::TABLES_NOT_EXTRACTED,
                "No table is detected, reconstructed, or emitted. Ruling lines may still be \
                 counted as a layout reason code, which is an observation about the page and not \
                 a table.",
            ));
        }
        if images {
            // The third limitation partnering a TRUE capability, and the one most likely to be
            // misread: "images: true" invites a reader to expect the pictures.
            out.push(Limitation::profile(
                codes::IMAGE_PAYLOAD_NOT_EMBEDDED,
                "An image node says WHERE a picture was drawn and WHICH BYTES it is — page, \
                 object number, the rectangle the `Do` painted into, and a sha256 over the \
                 stream as stored. It does not carry the picture, and it does not say what the \
                 picture SHOWS. There is no description, caption or alt text on any image node \
                 and there will not be one under this profile: reading text out of pixels is OCR, \
                 which this version does not do, and a model's account of an image is not \
                 evidence. The digest covers the ENCODED bytes, so a consumer decoding them needs \
                 the `/Filter` chain named beside it; where those bytes are not a standalone file \
                 the media type says so rather than guessing one. Two further gaps are counted \
                 separately where they occur: images drawn inside a form XObject this reader does \
                 not enter are not seen, and inline images are counted rather than emitted.",
            ));
        } else {
            out.push(Limitation::profile(
                codes::IMAGES_NOT_EMITTED,
                "No image is located, measured or fingerprinted. The absence of image nodes is \
                 NOT evidence that a document contains no images — classification may still count \
                 image XObjects a page's resources declare, which is a different question from \
                 where any of them was drawn.",
            ));
        }
        if !page_screenshots {
            out.push(Limitation::profile(
                codes::PAGE_RASTER_NOT_EMITTED,
                "No page raster is produced, at any resolution. Rendering a page means a PDF \
                 renderer — glyph rasterization, shadings, blend modes, image filters — and this \
                 build has none by decision rather than by omission: PDFium is admitted only \
                 caller-provided under an explicit ADR, no AGPL renderer clears the dependency \
                 licence allowlist, and shelling out to an external converter would put an \
                 unpinned binary between the document and the artifact. `raster_dpi` records the \
                 not-emitted state on the profile rather than leaving the field absent, so a \
                 renderer arriving later moves `profile_sha256` and artifacts from before and \
                 after are correctly non-comparable.",
            ));
        }
        // Declared unconditionally, because it is true under every profile this build can
        // produce: no code path measures contrast.
        out.push(Limitation::profile(
            codes::LOW_CONTRAST_NOT_DETECTED,
            "Text that is hard to see BY COLOUR — light grey on white, colour on a near colour, \
             or transparent — is not detected, and no threshold for it exists. The one colour \
             test this build makes is exact: under `page-observations-v5` a PDF run filled in a \
             device colour the same as the last rectangle a fill painted beneath it, or exactly \
             white where nothing was painted beneath it, carries `fill-matches-background`. \
             Colours are compared operand for operand and never converted; `/ExtGState` is never \
             resolved, so alpha, blend modes and soft masks are unreachable, and a fill painted \
             under one is not compared, nor text drawn under one that may blend or mask it; \
             text over an image, a shading, a stroke, a path that is not one rectangle or a \
             text clip is not compared; and paint laid over a run is not read. No \
             other format's reader reads colour. A contrast threshold is deliberately \
             not approximated: it is the same shape as the vowel-frequency test this project \
             refuses for `garbled`, and a wrong one would flag ordinary light-grey body text as \
             hidden.",
        ));
        // Declared unconditionally, for the reason above it: no reader in this workspace opens a
        // metadata part for its values, in any of the nine formats, so it is true of every run
        // under every profile. Profile-scoped because the gap belongs to the profile — deciding
        // that a document HAS no metadata would mean reading the metadata.
        out.push(Limitation::profile(
            codes::DOCUMENT_METADATA_NOT_READ,
            "No document-level METADATA is read, under any profile this build can produce. Every \
             format this engine reads carries author-declared metadata and no reader opens it for \
             its values: a PDF's `/Info` dictionary and its `/Metadata` XMP stream, an OOXML \
             package's `docProps/`, an ODF `meta.xml`, and an EPUB package document's `<dc:>` \
             elements — that package document is read for its SPINE and walked past for its \
             values. So no title, author, producer, creation date, keyword or language from the \
             document's own header reaches this artifact, and no node addresses one. Where a \
             format keeps metadata in a part of its own, that part may already be inside this \
             reader's unread-entry count — but a count names a part and never what it holds. An \
             artifact that names no author is not evidence that the document declares none.",
        ));
        if !measured_ink_boxes {
            out.push(Limitation::profile(
                codes::MEASURED_INK_BOXES_NOT_EMITTED,
                "No ink box is measured, so geometry is typed-absent throughout. A box is never \
                 derived from a font size to fill the gap.",
            ));
        }
        if multi_column_reading_order {
            // **A limitation partnering a TRUE capability**, the second one here, and for the
            // same reason as `tables`: a reader who sees the flag and no limitation concludes
            // reading order is solved.
            //
            // v0 declared `multi-column-reading-order` — "read in the WRONG ORDER" — on every
            // artifact. v1-S5 shipped the rule, so that sentence became false and the code is
            // GONE from this arm rather than reworded, exactly as `unruled-tables-not-detected`
            // went at S2. It survives below for a profile that turns the capability off, which
            // is a different claim and still a true one.
            //
            // What is left is genuinely narrower, and it is the part a consumer can be misled by.
            out.push(Limitation::profile(
                codes::READING_ORDER_GEOMETRIC_ONLY,
                "Reading order is decided by WHITESPACE IN PAGE SPACE and by nothing else. Two \
                 consequences a consumer must not read past. First, a document whose column \
                 structure exists only in its tag tree — columns that touch, or two flows \
                 interleaved without a clear vertical band between them — is NOT read as \
                 columns: it is read top to bottom by the stretches its own leading separates, \
                 in content-stream order within each, so two such columns breaking at one \
                 height are read across the gap; the structure tree is read for addresses and \
                 is never consulted as a sorter, because emitting nodes in `/K` order is a \
                 different rule and would need its own id. Second, a run whose font supplies no \
                 advance has an UNKNOWN horizontal extent, so the rule gives it a fixed minimum \
                 rather than a measured width and judges gutters against that floor, and \
                 whether a band is narrow enough to be set on its neighbour's rows, which joins \
                 it to that neighbour rather than reading it as a column. No extent is \
                 ever derived from a font size. Where the rule finds no gutter it moves only \
                 whole stretches its leading separates, and a page with no such gap keeps \
                 content-stream order, which is what a single-column page means and not a \
                 failure to look. \
                 THE `region` FIELD, added at D4-S2, is that same cut reporting where it put \
                 each run, and it says less than its name may suggest. A region is opened by a \
                 VERTICAL cut only, so a region boundary is a COLUMN boundary: runs stacked \
                 within one column share one region however many paragraphs, headings or blank \
                 lines separate them on the page, and a region is therefore NOT a paragraph, a \
                 heading, a section or anything a role could be read from — roles come from the \
                 structure tree or from nowhere. The number is also a FLAT ordinal over a cut \
                 that recurses, so it says two runs are in different regions and never why the \
                 boundary between them exists or how deeply it nests. Where the field is ABSENT \
                 the cut made no division, which is not the same claim as `single column`.",
            ));
        } else {
            out.push(Limitation::profile(
                codes::MULTI_COLUMN_READING_ORDER,
                "Reading order is single-column: runs appear in content-stream order with no \
                 reordering. A multi-column document is therefore read in the WRONG ORDER, and \
                 this declaration is the engine saying so rather than silently interleaving \
                 text. No multi-column detector runs either. This profile has turned the rule \
                 off; the default one has it on, under a versioned id, and `reading_order_rule` \
                 says which of the two produced any given artifact.",
            ));
        }
        if !form_fields {
            out.push(Limitation::profile(
                codes::FORM_FIELDS_NOT_EXTRACTED,
                "Interactive form fields are not read. This profile does not walk the document's \
                 form-field tree, so no field name, type or value is emitted, and the ABSENCE OF \
                 FIELD NODES IS NOT EVIDENCE that the document carries no form. A field's value \
                 is held as document metadata rather than drawn as page content, so it is not \
                 recoverable from the text layer either.",
            ));
        }
        if !annotations {
            out.push(Limitation::profile(
                codes::ANNOTATIONS_NOT_EXTRACTED,
                "Annotations are not read. This profile does not walk each page's annotation \
                 list, so comments, highlights, stamps and free-text callouts are absent from the \
                 record — and their absence is not evidence the document carries none. Annotation \
                 text is markup laid OVER a document rather than content it draws, so it is never \
                 part of the text layer and cannot be recovered from the runs either.",
            ));
        }
        if !structural_locators {
            out.push(Limitation::profile(
                codes::STRUCTURAL_LOCATORS_NOT_CLAIMED,
                "No structural address is claimed. A marked-content id is captured verbatim \
                 where a page's own content stream supplies one via BDC, and omitted where it \
                 does not — but the tagged-structure tree is not read, so an absent id is not \
                 evidence the document is untagged, and no role path is available. Full \
                 structural addressing is v1.",
            ));
        }

        out
    }
}

/// What happened to one authorized page.
///
/// **Naming is load-bearing here.** A caller must not be able to read "this page was never
/// looked at" as "this page has no text". [`Self::NotAttempted`] says which of the two it is, in
/// the variant name, before anyone reads a reason string — the same discipline that makes
/// [`crate::GeometryPresence`] a type rather than an `Option`.
///
/// Every non-[`Self::Processed`] variant carries a **limitation code**, not free prose. The prose
/// lives once, in the matching [`Limitation`]; the page state points at it. That keeps a
/// 500-page document's state list small and makes "every gap names a declared limitation" an
/// invariant a test can check rather than a convention.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    tag = "state",
    content = "reason",
    deny_unknown_fields
)]
pub enum PageState {
    /// Read to this profile's declared capabilities. The only state that supports a positive
    /// answer to a query.
    Processed,
    /// Processing was attempted and failed.
    Failed(String),
    /// The page holds something this profile does not claim to handle.
    ///
    /// Distinct from [`Self::Failed`]: the page may be perfectly valid and the gap is ours —
    /// the same distinction [`EngineError::Unsupported`] draws against
    /// [`EngineError::Malformed`].
    Unsupported(String),
    /// Held back deliberately — a resource budget, or a policy this profile declares.
    Quarantined(String),
    /// Never attempted. **Not** "empty", and not a failure.
    ///
    /// Bounded classification reaches this state by design: sampling `N` pages and stopping is
    /// the point, and the pages past `N` were not observed at all. Reporting them as processed
    /// with nothing on them would be the lie this variant exists to prevent.
    NotAttempted(String),
}

impl PageState {
    /// Whether the page was read to the profile's declared capabilities.
    pub fn is_processed(&self) -> bool {
        matches!(self, Self::Processed)
    }

    /// The limitation code this state points at, if it is a gap.
    pub fn limitation_code(&self) -> Option<&str> {
        match self {
            Self::Processed => None,
            Self::Failed(c)
            | Self::Unsupported(c)
            | Self::Quarantined(c)
            | Self::NotAttempted(c) => Some(c.as_str()),
        }
    }
}

/// One page's disposition, keyed by its **1-based** index.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageStateEntry {
    /// 1-based page number, as the document numbers its own pages.
    pub index: u32,
    /// What happened to it.
    pub state: PageState,
}

/// The reconciliation between what a run was authorized to read and what it did read.
///
/// **Present on every artifact representing a read attempt**, including a fully successful one.
/// Zeros in the gap buckets are the correct output for a clean document; the *absence* of this
/// object is what is forbidden, because then "no gaps declared" and "gaps not tracked" look
/// identical.
///
/// The invariant that makes it worth having:
/// `pages_authorized == processed + failed + unsupported + quarantined + not_attempted`.
/// [`Self::reconciles`] checks it, [`Self::from_page_states`] cannot produce a summary that
/// violates it, and a test asserts it on every fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverageSummary {
    /// Pages this run was authorized to read — the denominator, not a bucket.
    pub pages_authorized: u32,
    /// Pages read to the profile's declared capabilities.
    pub pages_processed: u32,
    /// Pages where processing was attempted and failed.
    pub pages_failed: u32,
    /// Pages holding something this profile does not claim to handle.
    pub pages_unsupported: u32,
    /// Pages held back by a budget or a declared policy.
    pub pages_quarantined: u32,
    /// Pages never attempted.
    ///
    /// **The bucket a four-bucket summary would have had to lie about.** Bounded classification
    /// samples `N` pages and stops; folding the rest into "processed" would claim observations
    /// nobody made, and folding them into "failed" would claim failures that never happened.
    pub pages_not_attempted: u32,
}

impl CoverageSummary {
    /// Tally a page-state list into a summary.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the states do not describe exactly the authorized pages:
    /// a wrong count, a duplicate index, a zero index (pages are 1-based), or an index past the
    /// authorized count. Each of those would produce a summary that reconciles arithmetically
    /// while describing a document that does not exist.
    pub fn from_page_states(
        pages_authorized: u32,
        states: &[PageStateEntry],
    ) -> Result<Self, EngineError> {
        let malformed = |detail: String| EngineError::Malformed {
            what: "coverage summary".into(),
            detail,
        };

        if states.len() as u64 != u64::from(pages_authorized) {
            return Err(malformed(format!(
                "{} page states for {pages_authorized} authorized pages; every authorized page \
                 needs exactly one disposition",
                states.len()
            )));
        }

        let mut seen = vec![false; pages_authorized as usize];
        let mut s = Self {
            pages_authorized,
            pages_processed: 0,
            pages_failed: 0,
            pages_unsupported: 0,
            pages_quarantined: 0,
            pages_not_attempted: 0,
        };

        for entry in states {
            if entry.index == 0 || entry.index > pages_authorized {
                return Err(malformed(format!(
                    "page index {} is outside 1..={pages_authorized}; page numbers are 1-based",
                    entry.index
                )));
            }
            let slot = &mut seen[(entry.index - 1) as usize];
            if *slot {
                return Err(malformed(format!(
                    "page {} has more than one disposition",
                    entry.index
                )));
            }
            *slot = true;

            match entry.state {
                PageState::Processed => s.pages_processed += 1,
                PageState::Failed(_) => s.pages_failed += 1,
                PageState::Unsupported(_) => s.pages_unsupported += 1,
                PageState::Quarantined(_) => s.pages_quarantined += 1,
                PageState::NotAttempted(_) => s.pages_not_attempted += 1,
            }
        }

        debug_assert!(s.reconciles(), "construction guarantees reconciliation");
        Ok(s)
    }

    /// Whether the buckets sum to the authorized count.
    pub fn reconciles(&self) -> bool {
        let sum = u64::from(self.pages_processed)
            + u64::from(self.pages_failed)
            + u64::from(self.pages_unsupported)
            + u64::from(self.pages_quarantined)
            + u64::from(self.pages_not_attempted);
        sum == u64::from(self.pages_authorized)
    }

    /// Pages that did not reach [`PageState::Processed`].
    pub fn pages_not_processed(&self) -> u32 {
        self.pages_authorized.saturating_sub(self.pages_processed)
    }

    /// Whether every authorized page was processed.
    pub fn is_fully_processed(&self) -> bool {
        self.reconciles() && self.pages_not_processed() == 0
    }
}

/// Where the gap is, when processing did not complete.
///
/// A **pointer** to the gaps, not a copy of them: the full disposition is in the page-state list,
/// and duplicating 484 skipped page numbers into the terminal state would make a bounded run's
/// output scale with the page count it exists to avoid scaling with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessingGaps {
    /// How many authorized pages did not reach [`PageState::Processed`].
    pub pages_not_processed: u32,
    /// The lowest 1-based page index that did not.
    pub first_gap_page: u32,
}

/// How a processing run ended. **Partial is a terminal state, not a degraded success.**
///
/// `docs/01-CONTRACT.md` §7: a representation where some pages failed may still support claims
/// binding to pages that succeeded — *but the gap must be visible to every consumer*. Making
/// this an enum rather than a boolean is what stops "complete" from being the default a caller
/// gets by not looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    tag = "state",
    content = "value",
    deny_unknown_fields
)]
pub enum ProcessingTerminalState {
    /// Every authorized page was processed.
    Complete,
    /// At least one authorized page was not.
    Partial(ProcessingGaps),
    /// The source could not be opened or parsed, so no page was ever authorized.
    ///
    /// **Not reachable from an emitted v0 artifact**, and that is deliberate rather than an
    /// oversight: a hard open failure (encrypted, bad magic, a malformed xref) exits 2 with a
    /// named error and *no body at all*, because a body would be a representation of a document
    /// nobody read. The variant exists so a caller modelling outcomes has a name for that case
    /// and does not reach for `Partial`, which means something materially different — refusal is
    /// "I read nothing", partial is "I read some of it and here is exactly which".
    Refused(RefusalCode),
}

impl ProcessingTerminalState {
    /// Derive the terminal state from a coverage summary and its page states.
    ///
    /// Private-by-discipline in spirit: [`Assurance::new`] is the only caller, so an artifact
    /// cannot be handed a terminal state that disagrees with its own coverage.
    fn derive(coverage: &CoverageSummary, states: &[PageStateEntry]) -> Self {
        if coverage.is_fully_processed() {
            return Self::Complete;
        }
        let first_gap_page = states
            .iter()
            .filter(|e| !e.state.is_processed())
            .map(|e| e.index)
            .min()
            // Unreachable while `states` is the list `coverage` was tallied from: a non-zero
            // not-processed count means at least one such entry exists. Reported as page 0 —
            // an impossible 1-based index — rather than panicking or inventing page 1.
            .unwrap_or(0);
        Self::Partial(ProcessingGaps {
            pages_not_processed: coverage.pages_not_processed(),
            first_gap_page,
        })
    }

    /// Whether the run processed everything it was authorized to.
    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Complete)
    }
}

/// Why a run was refused before any page was authorized.
///
/// Mirrors [`EngineError::code`] rather than restating it: the taxonomy already exists and a
/// second, drifting copy of it is worse than a mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    /// A format, version, or feature this profile does not claim to handle.
    Unsupported,
    /// The source violates its own format specification.
    Malformed,
    /// The source is encrypted.
    Encrypted,
    /// A declared resource bound was hit before reading began.
    ResourceLimit,
    /// A required structure was absent.
    MissingPart,
    /// The source could not be read at all.
    Io,
}

impl RefusalCode {
    /// The refusal a given error represents.
    ///
    /// The match is **exhaustive on purpose**, with no wildcard arm. `EngineError` is
    /// `#[non_exhaustive]` for downstream crates, but inside this one a new variant must stop
    /// the build until someone decides what it means to a caller — which is the whole reason the
    /// taxonomy exists. A `_ => Unsupported` arm would let a new outcome ship silently wearing
    /// another one's name.
    pub fn of(error: &EngineError) -> Self {
        match error {
            EngineError::Unsupported { .. } => Self::Unsupported,
            EngineError::Malformed { .. } => Self::Malformed,
            EngineError::Encrypted { .. } => Self::Encrypted,
            EngineError::ResourceLimit { .. } => Self::ResourceLimit,
            EngineError::MissingPart { .. } => Self::MissingPart,
            EngineError::Io { .. } => Self::Io,
        }
    }
}

/// The assurance envelope every classify/extract artifact embeds.
///
/// Constructed, never assembled field by field: [`Self::new`] tallies the coverage and derives
/// the terminal state from the page states it is given, so the three cannot disagree with each
/// other. An artifact that claims `Complete` while carrying a quarantined page is not a bug this
/// type can have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "AssuranceWire")]
pub struct Assurance {
    /// What the profile that produced this artifact claims it can do.
    pub capabilities: Capabilities,
    /// What it could not do — profile-wide, on this document, or on a page. Canonically ordered.
    pub limitations: Vec<Limitation>,
    /// The authorized/processed reconciliation.
    pub coverage: CoverageSummary,
    /// Every authorized page's disposition, in page order.
    pub page_states: Vec<PageStateEntry>,
    /// How the run ended. Derived from the page states, never asserted independently.
    pub terminal_state: ProcessingTerminalState,
}

/// The parse-time shape of [`Assurance`], which exists so the type's own invariant
/// survives deserialization.
///
/// The doc comment above says the three cannot disagree, and that was true of every
/// artifact this crate BUILDS — `Assurance::new` derives the coverage from the page
/// states and the terminal state from the coverage, so no producer can assert them
/// apart. Parsing did not go through that door. A derived `Deserialize` over five
/// `pub` fields accepted whatever the wire said, so an artifact edited to claim
/// `Complete` while carrying a quarantined page loaded cleanly, and
/// `verify_fingerprint` did not catch it: the fingerprint binds a payload to itself,
/// not to the truth of what it asserts. `is_complete()` then answered `true` for a
/// record whose own page states say otherwise.
///
/// This re-derives both on the way in and refuses a disagreement. It is the same
/// door, opened from the other side.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceWire {
    capabilities: Capabilities,
    limitations: Vec<Limitation>,
    coverage: CoverageSummary,
    page_states: Vec<PageStateEntry>,
    terminal_state: ProcessingTerminalState,
}

impl TryFrom<AssuranceWire> for Assurance {
    type Error = EngineError;

    fn try_from(w: AssuranceWire) -> Result<Self, Self::Error> {
        let malformed = |detail: String| EngineError::Malformed {
            what: "assurance".into(),
            detail,
        };

        // Derived from the page states exactly as `new` derives them. `pages_authorized`
        // is the one coverage figure that is an input rather than a tally, so it is taken
        // from the wire and everything else is recomputed against it.
        let derived_coverage =
            CoverageSummary::from_page_states(w.coverage.pages_authorized, &w.page_states)?;
        if derived_coverage != w.coverage {
            return Err(malformed(format!(
                "the coverage summary does not match the page states it claims to tally: the \
                 states give {derived_coverage:?}, the artifact says {:?}. `Assurance::new` \
                 derives one from the other, so a record where they differ was not built by \
                 this engine.",
                w.coverage
            )));
        }

        let derived_terminal = ProcessingTerminalState::derive(&derived_coverage, &w.page_states);
        if derived_terminal != w.terminal_state {
            return Err(malformed(format!(
                "the terminal state does not follow from the page states: they give \
                 {derived_terminal:?}, the artifact says {:?}. An artifact claiming a terminal \
                 state its own pages contradict is the one thing this envelope exists to make \
                 impossible.",
                w.terminal_state
            )));
        }

        Ok(Self {
            capabilities: w.capabilities,
            limitations: w.limitations,
            coverage: derived_coverage,
            page_states: w.page_states,
            terminal_state: derived_terminal,
        })
    }
}

impl Assurance {
    /// Build an envelope from a profile's capabilities, a page-state list, and declared gaps.
    ///
    /// The capability-derived limitations are added here, so no caller can emit an artifact whose
    /// `capabilities.tables == false` is not matched by a declared limitation.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] when the page states do not describe exactly the authorized
    /// pages — see [`CoverageSummary::from_page_states`].
    pub fn new(
        capabilities: Capabilities,
        pages_authorized: u32,
        mut page_states: Vec<PageStateEntry>,
        extra_limitations: Vec<Limitation>,
    ) -> Result<Self, EngineError> {
        page_states.sort_by_key(|e| e.index);
        let coverage = CoverageSummary::from_page_states(pages_authorized, &page_states)?;
        let terminal_state = ProcessingTerminalState::derive(&coverage, &page_states);

        let mut limitations = capabilities.declared_limitations();
        limitations.extend(extra_limitations);
        Limitation::normalize(&mut limitations);

        Ok(Self {
            capabilities,
            limitations,
            coverage,
            page_states,
            terminal_state,
        })
    }

    /// Whether this artifact may be presented as a complete reading of its source.
    ///
    /// The one question a consumer must ask before treating an artifact as the whole document.
    pub fn is_complete(&self) -> bool {
        self.terminal_state.is_complete()
    }

    /// What a query binding to `page` may honestly conclude. See [`page_binding_status`].
    ///
    /// A processed page that carries a page-scoped limitation is capability-limited as well: the
    /// artifact declares a gap on that page, so a negative search over it is not a real
    /// observation.
    pub fn page_binding_status(&self, page: u32) -> PageBindingResult {
        match page_binding_status(&self.coverage, &self.page_states, page) {
            PageBindingResult::Ok => match self
                .limitations
                .iter()
                .find(|l| l.scope == LimitationScope::Page(page))
            {
                Some(l) => PageBindingResult::CapabilityLimited {
                    limitation_code: l.code.clone(),
                },
                None => PageBindingResult::Ok,
            },
            other => other,
        }
    }

    /// What the source lost before the record: every page-scoped limitation that counts a loss, by
    /// code and then page. Empty where nothing counted was lost.
    ///
    /// A document-scoped limitation is not one: a document's total is the sum of its pages', and
    /// listing both would count each loss twice.
    pub fn source_losses(&self) -> Vec<SourceLoss> {
        let mut losses: Vec<SourceLoss> = self
            .limitations
            .iter()
            .filter_map(|l| match (l.scope, l.lost) {
                (LimitationScope::Page(page), Some(lost)) => Some(SourceLoss {
                    code: l.code.clone(),
                    page,
                    lost,
                    kept: l.kept,
                }),
                _ => None,
            })
            .collect();
        losses.sort();
        losses
    }

    /// Whether every gap names a limitation this artifact actually declares.
    ///
    /// The cross-check that keeps page states and limitations from drifting: a page pointing at
    /// `resource-limit-pages` is only informative if that code is in [`Self::limitations`] with
    /// prose attached.
    pub fn every_gap_names_a_declared_limitation(&self) -> bool {
        self.page_states
            .iter()
            .all(|e| match e.state.limitation_code() {
                None => true,
                Some(code) => self.limitations.iter().any(|l| l.code == code),
            })
    }
}

/// What a claim binding to a given page may honestly conclude.
///
/// There is deliberately **no "not present" variant**. Workbench rule 4: absence of extractable
/// content is never evidence of absence in the source. A caller that wants to say "the document
/// does not contain X" must reach that conclusion from [`Self::Ok`] pages only; every other
/// answer here carries the reason the engine cannot help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageBindingResult {
    /// The page was processed. A negative search result over it is a real observation.
    Ok,
    /// The page exists and was authorized, but was not processed. **Indeterminate, never
    /// negative** — the limitation code says why.
    CapabilityLimited {
        /// The declared limitation explaining the gap.
        limitation_code: String,
    },
    /// The page is outside the document this run read.
    ///
    /// A structural fact about the source, not a processing gap: page 900 of a 3-page document
    /// was never authorized because it does not exist. Distinct from `CapabilityLimited` on
    /// purpose — conflating "we skipped it" with "there is no such page" is the same category
    /// error as conflating "we could not read it" with "it does not say that".
    NotInDocument,
}

impl PageBindingResult {
    /// Whether this result supports a positive or negative conclusion about page content.
    pub fn is_determinate(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

/// What a query binding to `page` (1-based) may conclude, given a run's coverage and states.
///
/// **Never returns a boolean.** The signature is the enforcement: there is no way to express
/// "missing" here, so a caller cannot accidentally turn an unprocessed page into evidence of
/// absence (`docs/01-CONTRACT.md` §7, Workbench rule 4).
pub fn page_binding_status(
    coverage: &CoverageSummary,
    states: &[PageStateEntry],
    page: u32,
) -> PageBindingResult {
    if page == 0 || page > coverage.pages_authorized {
        return PageBindingResult::NotInDocument;
    }
    match states.iter().find(|e| e.index == page) {
        Some(entry) => match entry.state.limitation_code() {
            None => PageBindingResult::Ok,
            Some(code) => PageBindingResult::CapabilityLimited {
                limitation_code: code.to_string(),
            },
        },
        // Authorized but undescribed. Unreachable through `Assurance::new`, which refuses a
        // state list that does not cover every authorized page — and if it were ever reachable,
        // "we have no record of what happened to this page" is capability-limited, not fine.
        None => PageBindingResult::CapabilityLimited {
            limitation_code: "page-state-unrecorded".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {

    /// **The invariant survives the parse door, not just the constructor door.**
    ///
    /// `Assurance`'s own doc comment says an artifact claiming `Complete` while
    /// carrying a quarantined page "is not a bug this type can have". That was true
    /// of everything this crate BUILDS and false of everything it READS: a derived
    /// `Deserialize` over five `pub` fields took the wire's word for all three, and
    /// `verify_fingerprint` cannot help — it binds a payload to itself, not to the
    /// truth of what the payload asserts. Reproduced end to end before this landed:
    /// a real artifact edited to quarantine a page, its fingerprint recomputed with
    /// the public c14n rules, was accepted by `ethos-parser ground`, which then emitted a
    /// grounding artifact from it.
    #[test]
    fn a_terminal_state_its_pages_contradict_does_not_deserialize() {
        let honest = Assurance::new(
            Capabilities::default(),
            2,
            vec![
                PageStateEntry {
                    index: 1,
                    state: PageState::Processed,
                },
                PageStateEntry {
                    index: 2,
                    state: PageState::Processed,
                },
            ],
            Vec::new(),
        )
        .expect("two processed pages reconcile");
        assert!(honest.is_complete());

        let wire = serde_json::to_value(&honest).expect("serializes");
        let round_tripped: Assurance =
            serde_json::from_value(wire.clone()).expect("its own output parses back");
        assert_eq!(round_tripped, honest);

        // Quarantine a page while leaving the tally and the terminal state alone —
        // exactly the edit the fingerprint cannot detect.
        let mut forged = wire.clone();
        forged["page_states"][1]["state"] =
            serde_json::json!({ "state": "quarantined", "reason": "resource-limit-pages" });
        let err = serde_json::from_value::<Assurance>(forged)
            .expect_err("a coverage tally its pages contradict must not parse");
        assert!(
            err.to_string().contains("does not match the page states"),
            "the refusal names the disagreement: {err}"
        );

        // And the mirror case: pages and coverage agreeing, terminal state lying.
        let mut forged = wire;
        forged["page_states"][1]["state"] =
            serde_json::json!({ "state": "quarantined", "reason": "resource-limit-pages" });
        forged["coverage"]["pages_processed"] = serde_json::json!(1);
        forged["coverage"]["pages_quarantined"] = serde_json::json!(1);
        let err = serde_json::from_value::<Assurance>(forged)
            .expect_err("a terminal state its own coverage contradicts must not parse");
        assert!(
            err.to_string()
                .contains("does not follow from the page states"),
            "the refusal names the derivation: {err}"
        );
    }
    use super::*;
    use crate::c14n::c14n_bytes;

    /// **A loss is a page's count, in page order, and a limitation without one is none.** The list
    /// of limitations sorts by `detail`, where page 2's `10 text run(s)` precedes page 1's `3`.
    #[test]
    fn source_losses_are_the_counted_pages_in_page_order() {
        let counted = |page, lost, kept| Limitation {
            lost: Some(lost),
            kept,
            ..Limitation::page(page, "b-code", format!("{lost} text run(s)"))
        };
        let mut limitations = vec![
            Limitation {
                lost: Some(13),
                ..Limitation::document("b-code", "the document's total, which the pages state")
            },
            counted(1, 3, Some(4)),
            counted(2, 10, None),
            Limitation {
                code: "a-code".into(),
                ..counted(9, 1, None)
            },
            Limitation::page(3, "c-code", "a gap nobody counted"),
        ];
        Limitation::normalize(&mut limitations);
        let state = |index| PageStateEntry {
            index,
            state: PageState::Processed,
        };
        let a = Assurance::new(
            Capabilities::default(),
            9,
            (1..=9).map(state).collect(),
            limitations,
        )
        .expect("nine processed pages reconcile");
        let losses = serde_json::to_value(a.source_losses()).expect("serializes");
        assert_eq!(
            losses,
            serde_json::json!([
                { "code": "a-code", "page": 9, "lost": 1 },
                { "code": "b-code", "page": 1, "lost": 3, "kept": 4 },
                { "code": "b-code", "page": 2, "lost": 10 },
            ])
        );
    }

    /// The counts are keys only where something was counted, so a limitation that states none has
    /// the bytes it always had.
    #[test]
    fn a_limitation_without_counts_writes_no_count_keys() {
        let wire = serde_json::to_value(Limitation::page(1, "a-code", "nothing counted"))
            .expect("serializes");
        let keys: Vec<&String> = wire.as_object().expect("an object").keys().collect();
        assert_eq!(keys, ["code", "detail", "scope"]);
    }

    fn states(v: &[(u32, PageState)]) -> Vec<PageStateEntry> {
        v.iter()
            .map(|(index, state)| PageStateEntry {
                index: *index,
                state: state.clone(),
            })
            .collect()
    }

    fn processed(n: u32) -> Vec<PageStateEntry> {
        (1..=n)
            .map(|index| PageStateEntry {
                index,
                state: PageState::Processed,
            })
            .collect()
    }

    #[test]
    fn a_clean_document_still_carries_a_coverage_object() {
        let a = Assurance::new(Capabilities::V0, 3, processed(3), Vec::new()).unwrap();
        assert_eq!(a.coverage.pages_authorized, 3);
        assert_eq!(a.coverage.pages_processed, 3);
        assert_eq!(a.coverage.pages_not_attempted, 0);
        assert!(a.is_complete());

        // The object exists in the bytes even when every gap bucket is zero. "No gaps declared"
        // and "gaps not tracked" must not look the same on the wire.
        let s = String::from_utf8(c14n_bytes(&serde_json::to_value(&a).unwrap()).unwrap()).unwrap();
        assert!(s.contains("\"coverage\""), "{s}");
        assert!(s.contains("\"pages_failed\":0"), "{s}");
    }

    #[test]
    fn the_buckets_always_reconcile_with_the_authorized_count() {
        let s = states(&[
            (1, PageState::Processed),
            (2, PageState::Failed("x".into())),
            (3, PageState::Unsupported("x".into())),
            (4, PageState::Quarantined("x".into())),
            (5, PageState::NotAttempted("x".into())),
        ]);
        let c = CoverageSummary::from_page_states(5, &s).unwrap();
        assert!(c.reconciles());
        assert_eq!(c.pages_processed, 1);
        assert_eq!(c.pages_failed, 1);
        assert_eq!(c.pages_unsupported, 1);
        assert_eq!(c.pages_quarantined, 1);
        assert_eq!(c.pages_not_attempted, 1);
        assert_eq!(c.pages_not_processed(), 4);
        assert!(!c.is_fully_processed());
    }

    #[test]
    fn a_state_list_that_does_not_describe_the_document_is_refused() {
        // Too few.
        assert!(CoverageSummary::from_page_states(3, &processed(2)).is_err());
        // Duplicate index.
        let dup = states(&[(1, PageState::Processed), (1, PageState::Processed)]);
        assert!(CoverageSummary::from_page_states(2, &dup).is_err());
        // Zero index — pages are 1-based.
        let zero = states(&[(0, PageState::Processed), (1, PageState::Processed)]);
        assert!(CoverageSummary::from_page_states(2, &zero).is_err());
        // Past the end.
        let past = states(&[(1, PageState::Processed), (9, PageState::Processed)]);
        assert!(CoverageSummary::from_page_states(2, &past).is_err());
    }

    #[test]
    fn partial_processing_cannot_be_presented_as_complete() {
        let mut s = processed(4);
        s[2].state = PageState::Quarantined(codes::RESOURCE_LIMIT_PAGES.into());
        let a = Assurance::new(
            Capabilities::V0,
            4,
            s,
            vec![Limitation::document(codes::RESOURCE_LIMIT_PAGES, "budget")],
        )
        .unwrap();

        assert!(!a.is_complete(), "a gap must not read as a complete run");
        assert_eq!(
            a.terminal_state,
            ProcessingTerminalState::Partial(ProcessingGaps {
                pages_not_processed: 1,
                first_gap_page: 3,
            })
        );
    }

    /// The whole point of deriving rather than accepting the terminal state.
    #[test]
    fn the_terminal_state_cannot_disagree_with_the_coverage() {
        for gap in [
            PageState::Failed("c".into()),
            PageState::Unsupported("c".into()),
            PageState::Quarantined("c".into()),
            PageState::NotAttempted("c".into()),
        ] {
            let mut s = processed(2);
            s[1].state = gap.clone();
            let a = Assurance::new(
                Capabilities::V0,
                2,
                s,
                vec![Limitation::document("c", "detail")],
            )
            .unwrap();
            assert!(!a.is_complete(), "{gap:?} must not produce Complete");
            assert!(!a.coverage.is_fully_processed());
        }
    }

    #[test]
    fn capability_limited_beats_negative_for_every_gap_state() {
        for gap in [
            PageState::Failed("gap-code".into()),
            PageState::Unsupported("gap-code".into()),
            PageState::Quarantined("gap-code".into()),
            PageState::NotAttempted("gap-code".into()),
        ] {
            let mut s = processed(3);
            s[1].state = gap.clone();
            let a = Assurance::new(
                Capabilities::V0,
                3,
                s,
                vec![Limitation::document("gap-code", "detail")],
            )
            .unwrap();

            assert_eq!(a.page_binding_status(1), PageBindingResult::Ok);
            assert_eq!(
                a.page_binding_status(2),
                PageBindingResult::CapabilityLimited {
                    limitation_code: "gap-code".into()
                },
                "{gap:?} must bind capability-limited, never absent"
            );
            assert!(!a.page_binding_status(2).is_determinate());
        }
    }

    #[test]
    fn a_page_outside_the_document_is_not_a_processing_gap() {
        let a = Assurance::new(Capabilities::V0, 2, processed(2), Vec::new()).unwrap();
        assert_eq!(a.page_binding_status(3), PageBindingResult::NotInDocument);
        assert_eq!(a.page_binding_status(0), PageBindingResult::NotInDocument);
        assert_eq!(a.page_binding_status(2), PageBindingResult::Ok);
    }

    /// An unrecorded page is indeterminate, not fine.
    #[test]
    fn an_unrecorded_authorized_page_is_capability_limited() {
        // Constructed by hand: `Assurance::new` refuses this shape, which is the point.
        let coverage = CoverageSummary {
            pages_authorized: 3,
            pages_processed: 2,
            pages_failed: 0,
            pages_unsupported: 0,
            pages_quarantined: 0,
            pages_not_attempted: 1,
        };
        let s = processed(2);
        assert!(!page_binding_status(&coverage, &s, 3).is_determinate());
    }

    #[test]
    fn every_false_capability_declares_a_limitation() {
        let none = Capabilities {
            markdown: false,
            html: false,
            spans: false,
            char_offsets: false,
            tables: false,
            outlines: false,
            figures: false,
            images: false,
            page_screenshots: false,
            measured_ink_boxes: false,
            multi_column_reading_order: false,
            structural_locators: false,
            form_fields: false,
            annotations: false,
        };
        let declared = none.declared_limitations();
        for code in [
            codes::SPANS_NOT_EMITTED,
            codes::CHAR_OFFSETS_NOT_EMITTED,
            codes::TABLES_NOT_EXTRACTED,
            codes::MEASURED_INK_BOXES_NOT_EMITTED,
            codes::MULTI_COLUMN_READING_ORDER,
            codes::STRUCTURAL_LOCATORS_NOT_CLAIMED,
            codes::FORM_FIELDS_NOT_EXTRACTED,
            codes::ANNOTATIONS_NOT_EXTRACTED,
            codes::IMAGES_NOT_EMITTED,
            codes::PAGE_RASTER_NOT_EMITTED,
            codes::MARKDOWN_NOT_PROJECTED,
            // v1.1-S4 added `html` as the twelfth capability and grew the count assertion below
            // from twelve to thirteen, but not this list. For four slices the name said *every*
            // false capability over eleven of the twelve, and the one it omitted was the newest —
            // which is the one a reader is least able to assume was checked. The count caught a
            // missing limitation; it could not catch the wrong code being emitted for `html`.
            codes::HTML_NOT_PROJECTED,
            codes::FIGURES_NOT_DETECTED,
        ] {
            assert!(
                declared.iter().any(|l| l.code == code),
                "`{code}` must be declared when its capability is false"
            );
        }
        assert_eq!(
            declared.len(),
            16,
            "one limitation per false capability, plus the two declared UNCONDITIONALLY: \
             `low-contrast-not-detected`, because no profile this build can produce reads colour, \
             and `document-metadata-not-read`, because none of them opens a metadata part for its \
             values. Neither is partnered to a capability in either direction, and pretending \
             otherwise would mean inventing a `contrast` or `metadata` flag nothing sets. \
             Thirteen since v1.1-S4, which added `html`; fourteen since the metadata declaration; fifteen \
             since `outlines` joined the capability set with `outlines-not-read` beside it; \
             sixteen since `figures` joined it with `figures-not-detected` (decision #46)"
        );

        // The mirror, with one deliberate exception. A profile claiming everything declares no
        // *false-capability* limitations — but `tables: true` still declares the SCOPE of what it
        // looked for, because "the detector found no table it can recognise" and "this page has
        // no table" are different statements and only the first one is true. At v1-S2 that scope
        // narrowed from "ruled only" to "no stroked-line grids".
        let all = Capabilities {
            markdown: true,
            html: true,
            spans: true,
            char_offsets: true,
            tables: true,
            // True here like every other flag: this literal exists to check what survives when NOTHING
            // is switched off, and leaving one false would quietly turn a false-capability
            // limitation into evidence about true ones — the argument `page_screenshots` below
            // already makes.
            outlines: true,
            figures: true,
            measured_ink_boxes: true,
            multi_column_reading_order: true,
            structural_locators: true,
            form_fields: true,
            annotations: true,
            images: true,
            // Genuinely all-true, including the one no build can currently satisfy. The point of
            // this literal is to check what survives when nothing is switched off, so leaving a
            // flag false here would quietly turn a false-capability limitation into evidence
            // about true ones.
            page_screenshots: true,
        };
        let all_declared = all.declared_limitations();
        let remaining: Vec<&str> = all_declared.iter().map(|l| l.code.as_str()).collect();
        assert_eq!(
            remaining,
            vec![
                codes::MARKDOWN_TABLE_SPANS_FLATTENED,
                codes::UNDRAWN_TABLE_EDGES_NOT_SUPPLIED,
                codes::IMAGE_PAYLOAD_NOT_EMBEDDED,
                codes::LOW_CONTRAST_NOT_DETECTED,
                codes::DOCUMENT_METADATA_NOT_READ,
                codes::READING_ORDER_GEOMETRIC_ONLY,
            ],
            "an all-true profile keeps the limitations that partner TRUE capabilities — what the \
             Markdown projection does NOT carry, what the table rules still miss, what an image \
             node does NOT say, and what the reading-order rule cannot see — plus the two \
             unconditional ones: `low-contrast-not-detected`, because no profile this build can \
             produce reads colour at all, and `document-metadata-not-read`, because none of them \
             opens a metadata part for its values"
        );
        assert!(
            !remaining.contains(&"markdown-table-structure-not-projected"),
            "v1.1-S2 projects tables as GFM, so the blanket `the grid is not carried` limitation \
             must be GONE rather than reworded — the same move v1-S2 and v1-S8 made when they \
             shipped the rules that retired their own disclosures. A reader ACTS on a stale \
             limitation: this one would send them to `tables` on the representation for a grid \
             the Markdown now has."
        );
        assert!(
            !remaining.contains(&codes::MARKDOWN_NOT_PROJECTED),
            "a profile that projects Markdown must not also declare that it does not"
        );
        assert!(
            !remaining.contains(&"unruled-tables-not-detected"),
            "v1-S2 ships the alignment rule, so the blanket ruled-only limitation must be GONE, \
             not reworded: a stale limitation is acted on"
        );
        assert!(
            !remaining.contains(&codes::MULTI_COLUMN_READING_ORDER),
            "v1-S5 ships the reading-order rule, so `read in the WRONG ORDER` must be GONE from \
             a profile that claims the capability — same reason, and the same move S2 made"
        );
        // Decision #169: the delimiter row is not counted where the record declares row 0 its
        // header, and the sentence must say so rather than that no `header` is read.
        let spans = &all_declared[0].detail;
        assert!(
            !spans.contains("does not read a cell's `header`")
                && spans
                    .contains("counted only on a table whose row 0 the record does not declare"),
            "{spans}"
        );
    }

    /// **Both halves of the retirement** (v1-S5).
    ///
    /// The default profile no longer says a two-column document is read in the wrong order,
    /// because it no longer is. A profile that turns the rule off still says it, because for
    /// that profile it is still true — the code is kept for exactly that reader, the way
    /// `structural-locators-not-claimed` was kept at S3.
    #[test]
    fn the_multi_column_limitation_retires_with_the_capability_and_not_before() {
        let on = Assurance::new(Capabilities::V0, 1, processed(1), Vec::new()).unwrap();
        assert!(
            !on.limitations
                .iter()
                .any(|l| l.code == codes::MULTI_COLUMN_READING_ORDER),
            "the default profile orders by geometry and must not declare that it does not"
        );
        let kept = on
            .limitations
            .iter()
            .find(|l| l.code == codes::READING_ORDER_GEOMETRIC_ONLY)
            .expect("what the rule still cannot see is declared in its place");
        assert_eq!(kept.scope, LimitationScope::Profile);
        assert!(
            kept.detail.contains("WHITESPACE IN PAGE SPACE"),
            "the declaration must say what the order is actually built from: {}",
            kept.detail
        );

        let off = Assurance::new(
            Capabilities {
                multi_column_reading_order: false,
                ..Capabilities::V0
            },
            1,
            processed(1),
            Vec::new(),
        )
        .unwrap();
        let l = off
            .limitations
            .iter()
            .find(|l| l.code == codes::MULTI_COLUMN_READING_ORDER)
            .expect("a profile with the rule off reads single-column and must still say so");
        assert_eq!(l.scope, LimitationScope::Profile);
        assert!(l.detail.contains("WRONG ORDER"));
        assert!(
            !off.limitations
                .iter()
                .any(|l| l.code == codes::READING_ORDER_GEOMETRIC_ONLY),
            "the true-capability partner must not be declared by a profile that has the \
             capability off — it would describe a rule that did not run"
        );
    }

    /// **Both halves of the retirement** (0.58.0), the twin of the one directly above.
    ///
    /// The default profile no longer says its spans carry no offsets, because they do. A profile
    /// that claims the capability off still says it — the eight page-less ones do, and for them
    /// it is the schema's answer rather than this engine's. What the detail must NOT still say is
    /// the reason v2.2-S7 spent: that an element and a span are one object, so an offset would be
    /// `0..len`. A reader ACTS on a stale limitation.
    #[test]
    fn the_char_offsets_limitation_retires_with_the_capability_and_not_before() {
        let on = Assurance::new(Capabilities::V0, 1, processed(1), Vec::new()).unwrap();
        assert!(
            !on.limitations
                .iter()
                .any(|l| l.code == codes::CHAR_OFFSETS_NOT_EMITTED),
            "the default profile emits offsets and must not declare that it does not"
        );

        let off = Assurance::new(
            Capabilities {
                char_offsets: false,
                ..Capabilities::V0
            },
            1,
            processed(1),
            Vec::new(),
        )
        .unwrap();
        let l = off
            .limitations
            .iter()
            .find(|l| l.code == codes::CHAR_OFFSETS_NOT_EMITTED)
            .expect("a profile claiming no offsets must still say so");
        assert_eq!(l.scope, LimitationScope::Profile);
        assert!(
            !l.detail.contains("0..len") && !l.detail.contains("no line or block grouping"),
            "the spent reason must be GONE rather than reworded: {}",
            l.detail
        );
        assert!(
            l.detail.contains("must not infer"),
            "what a consumer must not do is the part that is still true: {}",
            l.detail
        );
    }

    #[test]
    fn every_gap_state_points_at_a_declared_limitation() {
        let mut s = processed(2);
        s[0].state = PageState::Quarantined(codes::RESOURCE_LIMIT_PAGES.into());
        let with = Assurance::new(
            Capabilities::V0,
            2,
            s.clone(),
            vec![Limitation::document(codes::RESOURCE_LIMIT_PAGES, "budget")],
        )
        .unwrap();
        assert!(with.every_gap_names_a_declared_limitation());

        let without = Assurance::new(Capabilities::V0, 2, s, Vec::new()).unwrap();
        assert!(
            !without.every_gap_names_a_declared_limitation(),
            "a page pointing at an undeclared code is exactly the drift this check exists for"
        );
    }

    #[test]
    fn limitations_are_canonically_ordered_and_deduplicated() {
        let mut list = vec![
            Limitation::page(2, "b", "d"),
            Limitation::document("a", "d"),
            Limitation::profile("z", "d"),
            Limitation::document("a", "d"),
            Limitation::page(1, "b", "d"),
        ];
        Limitation::normalize(&mut list);
        assert_eq!(list.len(), 4, "the duplicate is gone");
        let scopes: Vec<LimitationScope> = list.iter().map(|l| l.scope).collect();
        assert_eq!(
            scopes,
            vec![
                LimitationScope::Document,
                LimitationScope::Page(1),
                LimitationScope::Page(2),
                LimitationScope::Profile,
            ],
            "sorted by code first, then scope: a(document), b(page 1), b(page 2), z(profile)"
        );
    }

    #[test]
    fn the_envelope_is_order_stable_regardless_of_input_order() {
        let a = Assurance::new(
            Capabilities::V0,
            3,
            states(&[
                (3, PageState::Processed),
                (1, PageState::Processed),
                (2, PageState::Processed),
            ]),
            Vec::new(),
        )
        .unwrap();
        let indices: Vec<u32> = a.page_states.iter().map(|e| e.index).collect();
        assert_eq!(
            indices,
            vec![1, 2, 3],
            "page states are emitted in page order"
        );

        let b = Assurance::new(Capabilities::V0, 3, processed(3), Vec::new()).unwrap();
        assert_eq!(
            c14n_bytes(&serde_json::to_value(&a).unwrap()).unwrap(),
            c14n_bytes(&serde_json::to_value(&b).unwrap()).unwrap()
        );
    }

    #[test]
    fn refusal_names_the_error_it_came_from() {
        assert_eq!(
            RefusalCode::of(&EngineError::Encrypted { detail: "x".into() }),
            RefusalCode::Encrypted
        );
        assert_eq!(
            RefusalCode::of(&EngineError::Malformed {
                what: "xref entry".into(),
                detail: "19 bytes, expected 20".into(),
            }),
            RefusalCode::Malformed
        );
        // Refusal is not partial: nothing was read, so there is no gap to point at.
        let refused = ProcessingTerminalState::Refused(RefusalCode::Encrypted);
        assert!(!refused.is_complete());
        assert!(!matches!(refused, ProcessingTerminalState::Partial(_)));
    }

    #[test]
    fn the_envelope_round_trips_through_c14n() {
        let mut s = processed(3);
        s[1].state = PageState::NotAttempted(codes::RESOURCE_LIMIT_PAGES.into());
        let a = Assurance::new(
            Capabilities::V0,
            3,
            s,
            vec![Limitation::page(2, codes::RESOURCE_LIMIT_PAGES, "budget")],
        )
        .unwrap();
        let bytes = c14n_bytes(&serde_json::to_value(&a).unwrap()).unwrap();
        let back: Assurance = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn every_assurance_type_refuses_an_unknown_field() {
        let cases: Vec<serde_json::Value> = vec![
            serde_json::json!({"code":"c","detail":"d","scope":{"kind":"profile"},"extra":1}),
            serde_json::json!({"index":1,"state":{"state":"processed"},"extra":1}),
        ];
        assert!(serde_json::from_value::<Limitation>(cases[0].clone()).is_err());
        assert!(serde_json::from_value::<PageStateEntry>(cases[1].clone()).is_err());

        // Guard the guard: the exact shapes still parse.
        assert!(serde_json::from_value::<Limitation>(
            serde_json::json!({"code":"c","detail":"d","scope":{"kind":"page","value":2}})
        )
        .is_ok());
    }

    /// Absence is expressed by a variant, never by an implied full value.
    ///
    /// `docs/01-CONTRACT.md` §9.1: *a processor that reports no uncertainty produces an absent
    /// field, never an implied `1.0`.* v0 has no uncertainty to report, so the check is that no
    /// numeric field appears anywhere in this envelope that could be read as one — every number
    /// it carries is a page count.
    #[test]
    fn nothing_here_carries_an_implied_full_value() {
        let a = Assurance::new(Capabilities::V0, 1, processed(1), Vec::new()).unwrap();
        let s = String::from_utf8(c14n_bytes(&serde_json::to_value(&a).unwrap()).unwrap()).unwrap();

        // Prose legitimately contains full stops; a bare decimal point outside a string means a
        // float reached canonical output, which c14n should already have refused.
        let mut in_string = false;
        let chars: Vec<char> = s.chars().collect();
        for i in 0..chars.len() {
            match chars[i] {
                '"' if i == 0 || chars[i - 1] != '\\' => in_string = !in_string,
                '.' if !in_string => panic!("a float reached the assurance envelope: {s}"),
                _ => {}
            }
        }
    }
}
