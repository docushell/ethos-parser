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

//! The limitations a PDF profile declares (`docs/01-CONTRACT.md` §7).
//!
//! `ethos-parser-core` derives one limitation per `false` capability, which covers everything a
//! caller can read off the capability set. This module owns the rest: the gaps that exist
//! because of **this backend, this vendored data, and this format** — none of which
//! `ethos-parser-core` is allowed to know about (`docs/04-ARCHITECTURE.md` §1).
//!
//! # These replace M2's `not_detected` and M3's `not_decoded`
//!
//! Both were stand-ins, and both said so in their own doc comments. Two ad-hoc lists beside a
//! capability block is two vocabularies a consumer has to learn and reconcile, and the second
//! one is always the one nobody reads. There is now one list, one shape, and one place to look:
//! `assurance.limitations`.
//!
//! # A limitation code is a promise
//!
//! Callers match on these strings, so they are kebab-case, stable, and renamed only as a schema
//! change. The prose attached to each is stable enough to assert on for the same reason: a
//! declaration nobody can match against is barely better than no declaration.

use ethos_parser_core::Limitation;

use crate::thresholds::NOT_DETECTED;

/// Classification samples a bounded number of pages and stops.
pub const CLASSIFY_SAMPLE_BOUND: &str = "classify-sample-bound";

/// The backend refuses xref entries that are not exactly 20 bytes.
pub const BACKEND_XREF_STRICT_20_BYTE: &str = "backend-xref-strict-20-byte";

/// The Adobe predefined CJK CMaps are not vendored, so a document drawing text with a font
/// naming one is refused.
pub const PREDEFINED_CMAPS_NOT_VENDORED: &str = "predefined-cmaps-not-vendored";

/// What form XObject descent does not reach (`docs/30-FORM-XOBJECTS-SCOPE.md`): until 0.64.0, every
/// form; since, its edges. The code is kept because consumers match on it.
pub const FORM_XOBJECT_TEXT_NOT_DESCENDED: &str = "form-xobject-text-not-descended";

/// A font supplied no usable widths, so advances are absent rather than guessed.
pub const FONT_WIDTHS_ABSENT: &str = "font-widths-absent";

/// This document's cross-reference table was padded from 19-byte entries to the specified 20.
///
/// Declared on every artifact produced from a repaired open. New at v0.1 — see
/// `crate::xref` for the repair and `docs/01-CONTRACT.md` §12 for the decision.
pub const XREF_ENTRY_PADDED: &str = "xref-entry-padded";

/// This file carried bytes after its last `%%EOF`, and they were dropped before parsing.
///
/// Declared on every artifact produced from a trimmed open. New at decision #177 — see
/// [`crate::xref::trim_after_eof`] for the repair and its preconditions.
pub const TRAILING_BYTES_TRIMMED: &str = "trailing-bytes-trimmed";

/// A content stream's deflate data reached its end, its Adler-32 check failed, and the backend
/// returned the stream **short** (decision #183).
///
/// **Here and not in core's `codes`, on the merits.** Core's module holds the codes a capability
/// or a *rule* partners — the four table-rule refusals among them. This one says what the backend
/// did with a stream of this document, which is [`XREF_ENTRY_PADDED`]'s and
/// [`TRAILING_BYTES_TRIMMED`]'s class exactly: a `lopdf` boundary, PDF-only, document-scoped,
/// counted. It is the thirteenth code in this module and the count in
/// `every_code_is_stable_kebab_case` moves with it.
///
/// **Declared, not refused, and that was the owner's call.** Decision #180 closed the three
/// filters' *truncation* case by refusing it, because a stream whose data does not reach its end
/// has lost data nobody can recover. This one is different in the way that matters: the deflate
/// data is intact and reaches its end — every byte is recoverable — and what is short is only what
/// `lopdf` chose to return. Refusing it would take away documents that read today, which the
/// standing per-document bar forbids; saying nothing hid a fault that cost one measured
/// 70,054-byte stream its last 123 of 1,900 text operations at exit 0. So the artifact says what
/// happened and the reader keeps `lopdf`'s bytes.
pub const CONTENT_STREAM_CHECK_FAILED_SHORT: &str = "content-stream-check-failed-short";

/// `classify` reads no structure tree, so its exit 0 does not predict `extract`'s.
///
/// Declared on every classification. `classify` counts operators and resources over the sampled
/// pages; the structure tree is read only by `extract`, which refuses a malformed one. A document
/// can therefore classify cleanly and be refused by `extract` — measured on 1 of 297 PDFs
/// (`docs/25-KNOBS-SCOPE.md` §5.2, proposal 5, accepted as decision #31).
pub const CLASSIFY_READS_NO_STRUCTURE_TREE: &str = "classify-reads-no-structure-tree";

/// This document's bytes are encrypted, and the empty user password opened them.
///
/// Declared on every artifact from such a document. Nothing is withheld and nothing is guessed —
/// the backend authenticated with the empty password, decrypted every object and removed
/// `/Encrypt` before this engine looked — but without this code a consumer cannot tell from the
/// artifact that the bytes `source.sha256` names are ciphertext, where `docs/01-CONTRACT.md` §8
/// gives an encrypted source its own signal. Decision #31, `docs/25-KNOBS-SCOPE.md` proposal 1.
pub const ENCRYPTED_EMPTY_USER_PASSWORD: &str = "encrypted-empty-user-password";

/// A font's encoding could not map every code, so the affected runs were dropped, not guessed.
///
/// New at v0.1. The alternative every other reader takes is a substitution character, which puts
/// text in the evidence that the document does not contain.
pub const BROKEN_FONT_ENCODING: &str = "broken-font-encoding";

/// Runs holding a code their font's declared map left unmapped, read through what the font itself
/// states (decision #43).
pub const UNMAPPED_CODES_READ_FROM_FONT: &str = "unmapped-codes-read-from-font";

/// A symbolic font supplied no `/ToUnicode` and named no base encoding, so its codes were
/// resolved through `StandardEncoding` anyway.
///
/// **The characters may be wrong, and until this code existed the artifact did not say so.**
/// PDF 32000-1 §9.6.6.2 gives `StandardEncoding` as the fallback for a NONSYMBOLIC font; a
/// symbolic font's built-in encoding is its own font program's, which this profile does not read.
/// A TeX math font is the clear case — CMEX10 code 90 is `integraldisplay` and resolves here to
/// `Z`, code 88 is `summationdisplay` and resolves to `X` — and the run carries
/// `scalar_code_mismatch: false`, because one code did produce one scalar. It was simply the
/// wrong one.
///
/// **Why the codes are still emitted rather than refused.** Measured over a corpus of 981
/// documents, 42 carry such a font, and the flag does not separate the two populations: the same
/// condition holds for `MathematicalPiLTStd-1`, where the decode is wrong, and for `Europa-Bold`
/// and `NewBaskervilleStd-Roman`, where the font is ordinary prose that merely sets the symbolic
/// bit and the decode is right. Refusing all of them would drop correct text from most of the
/// documents to fix a minority — so this profile reports rather than deletes, which is `O21`.
/// Separating them needs the embedded font program's own encoding, which is not read here.
pub const SYMBOLIC_FONT_BUILTIN_ENCODING_ASSUMED: &str = "symbolic-font-builtin-encoding-assumed";

/// The code declaring that a reason in the classification vocabulary is never emitted.
///
/// Derived from the reason's own wire spelling rather than hand-written, so the declaration and
/// the vocabulary cannot drift into disagreeing about what a reason is called.
pub fn undetected_reason_code(reason: &str) -> String {
    format!("{reason}-reason-not-detected")
}

/// Limitations true of **any** run under a PDF profile, whatever the document holds.
///
/// Always declared, on both artifacts. A backend that refuses one document in twenty-six is not
/// a property of the twenty-five it accepted, and a reader of a successful artifact still needs
/// to know which documents this engine would have turned away.
pub fn backend_limitations() -> Vec<Limitation> {
    vec![
        Limitation::profile(
            BACKEND_XREF_STRICT_20_BYTE,
            "This backend requires the exactly-20-byte cross-reference entries PDF 32000-1 \
             §7.5.4 mandates and refuses 19-byte ones (`0000000015 00000 n\\n`, missing the \
             trailing space). **v0.1 decided repair-or-refuse in favour of a bounded repair**: \
             where the table is the last structure in the file, `startxref` names it, no `/Prev` \
             chain exists, and every in-use offset precedes the table, the entries are padded to \
             the specified width and the document is parsed normally — and the artifact declares \
             `xref-entry-padded`. Any document failing one of those preconditions still exits 2 \
             with a named malformed-structure error and produces no artifact at all; it is never \
             partially read. The repair is recorded in the profile as `xref_repair`, so an \
             artifact from a repairing build is correctly non-comparable with one from a build \
             that refuses. **Decision #177 adds a second bounded class and no more:** bytes a \
             writer appended past the last `%%EOF`, which PDF 32000-1 §7.5.5 makes the last line \
             of a file, are dropped where the backend's 512-byte `%%EOF` search window would \
             otherwise hide the whole cross-reference table behind them — refused where the file \
             states no `%%EOF`, where nothing follows the last one, where the tail itself holds \
             `startxref`, or where the trimmed bytes still do not parse. An artifact from a \
             trimmed open declares `trailing-bytes-trimmed` and the profile records \
             `pad-19-to-20-and-trim-after-eof-v1`. Both repairs are reached only after a parse of \
             the file as written has already failed, so neither can alter a document that reads. \
             Other malformations are not repaired: these are two bounded classes, counted, not \
             PDFium-style general recovery.",
        ),
        Limitation::profile(
            PREDEFINED_CMAPS_NOT_VENDORED,
            "The Adobe predefined CJK CMaps are not vendored. A page that draws text with a font \
             naming one is not read, and a document none of whose pages read is refused, with a \
             named error, rather than decoded approximately, because a substituted character is \
             a character the document does not contain — save the eighteen `Uni*-UCS2` and `Uni*-UTF16` CMaps of PDF 32000-1 Table 118, whose \
             codes are their characters' own Unicode values and are read as such \
             (`annex-d-encodings-6`); a font under one carries no widths, because its CIDs, by \
             which `/W` is keyed, need the CMap file. If the CMap files land, \
             `cmap_data_version` changes and artifacts from before and after become correctly \
             non-comparable. Adobe's CID-to-Unicode mappings for its own character collections \
             are vendored (`annex-d-encodings-5`): a font under `/Identity-H` with no \
             `/ToUnicode`, whose `/CIDSystemInfo` names Adobe-Japan1, -GB1, -CNS1, -Korea1 or \
             -KR, is read through them.",
        ),
    ]
}

/// Limitations specific to classification.
///
/// Absorbs M2's `not_detected` list. The honesty it encoded is unchanged and now travels in the
/// same shape as everything else: a vocabulary that lists `garbled` while no detector can ever
/// produce it invites a caller to read an empty reason list as evidence the document is not
/// garbled — absence of a reason mistaken for evidence of its absence.
pub fn classify_limitations(sample_pages: u32) -> Vec<Limitation> {
    let mut out = backend_limitations();

    out.push(Limitation::profile(
        CLASSIFY_READS_NO_STRUCTURE_TREE,
        "Classification reads no structure tree, and interprets text only to count the runs a \
         sampled page loses to its fonts and keeps: the rest is operators, images, paths and \
         annotations, counted. Where it cannot interpret a page's text that page's two run counts \
         are null, and `extract` does not read that page, and refuses the document if no page \
         reads. A malformed structure tree — one whose elements cite each other in a cycle, \
         say — is found by `extract`, which refuses the document for it. **So exit 0 here is \
         not a prediction that `extract` will succeed**, and a caller that needs one must run \
         `extract`. Measured over 297 PDFs: 1 classifies cleanly and is refused by `extract`.",
    ));

    out.push(Limitation::profile(
        CLASSIFY_SAMPLE_BOUND,
        format!(
            "Classification samples at most {sample_pages} page(s) and stops; cost must not \
             scale with total page count. Pages past the bound are reported `not_attempted` — \
             they were never observed, which is not the same as observed and empty. A caller \
             needing every page must raise the sample count, which changes `profile_sha256`."
        ),
    ));

    for (reason, why) in NOT_DETECTED {
        out.push(Limitation::profile(
            &undetected_reason_code(reason),
            format!(
                "The `{reason}` reason code is in this profile's vocabulary and is never \
                 emitted by it. {why} An empty reason list is therefore not evidence that \
                 `{reason}` does not apply to this document."
            ),
        ));
    }

    out
}

/// Limitations specific to extraction.
///
/// Absorbs M3's `not_decoded` list. `font-widths-absent` is document-scoped and appended by the
/// extractor when it actually occurs; the rest are true of every run.
pub fn extract_limitations() -> Vec<Limitation> {
    let mut out = backend_limitations();

    out.push(Limitation::profile(
        FORM_XOBJECT_TEXT_NOT_DESCENDED,
        "A form XObject a page draws with `Do` is read as content the page draws: its text runs \
         are the page's, placed under the form's `/Matrix` (`docs/30-FORM-XOBJECTS-SCOPE.md`). \
         Four edges are not reached. A form that draws itself, directly or through another, \
         one nested deeper than eight, and one whose `/Matrix` is not six numbers are not \
         entered, and where that happens the document counts it as \
         `form-xobjects-not-descended`. A form's `/BBox` is not applied as a clip, as no clip \
         path is applied to a page's own text. An `/MCID` opened inside a form binds \
         nothing, counted where it occurs as `form-xobject-mcids-not-bound`. And the rectangles \
         and lines a form paints are not offered to the table rules: a table whose rules a \
         form draws is not detected from them.",
    ));

    // The block cut's limits (0.55.0's `TextRunAttributes::block`). The wording is taken from
    // `blocks.rs`'s header and from the field's rustdoc, so the three places cannot drift apart:
    // whitespace only, no indent branch, recall measured on one document, never a paragraph.
    // Profile-scoped because every one of those holds on every document this build reads,
    // including a page the rule declined — which is the common page.
    out.push(Limitation::profile(
        ethos_parser_core::codes::BLOCK_SUBDIVISION_LEADING_GAP_ONLY,
        "Every text run's `block` is computed from VERTICAL WHITESPACE against its band's own \
         modal leading and from nothing else: a gap of at least 1.6 x that leading (5*gap >= \
         8*leading, in integer centipoints) opens a block, and a band whose modal gap is under \
         six points, or is held by fewer than a quarter of its gaps, is declined rather than cut. \
         There is NO INDENT BRANCH, so a paragraph break marked by indentation with no extra \
         leading opens no block: the affected band simply gets no cut, which is the same absence \
         a page of uniform body text carries, and never a guessed one. Measured on the one gate \
         document able to carry a real paragraph label (`nist-sp-800-207`: 135 \
         paragraph-to-paragraph boundaries and 719 mid-paragraph pairs), the rule finds 63.7% OF \
         REAL PARAGRAPH BREAKS AT 100% PRECISION — it never fires mid-paragraph, and it misses \
         better than a third of the breaks, because 35.1% of them carry no extra leading for any \
         gap rule to see. That recall is a property of one document as much as of the rule; under \
         proxy labels its per-document range is 32.3% to 97.1%. A block is NOT a paragraph, a \
         heading, a list item or a section, and no role may be read from it: roles come from the \
         document's own structure tree or from nowhere. Where `block` is absent the rule \
         declined, which is the common case and not a failure to look.",
    ));

    out
}

/// The document-scoped limitation for a symbolic font decoded through `StandardEncoding`.
pub fn symbolic_font_builtin_encoding_assumed(detail: &str) -> Limitation {
    Limitation::document(
        SYMBOLIC_FONT_BUILTIN_ENCODING_ASSUMED,
        format!(
            "A font on this document declares itself SYMBOLIC, supplies no `/ToUnicode` CMap and \
             names no base encoding, so its codes were resolved through `StandardEncoding` — \
             which PDF 32000-1 §9.6.6.2 specifies for a NONSYMBOLIC font. A symbolic font's \
             built-in encoding belongs to its own font program, which this profile does not read, \
             so the characters from this font MAY NOT BE THE ONES THE DOCUMENT DRAWS. A TeX math \
             font is the clear case: CMEX10 code 90 is `integraldisplay` and arrives here as `Z`. \
             The affected runs are emitted rather than dropped because the same condition holds \
             for ordinary prose fonts that merely set the symbolic bit, where the decode is \
             correct, and this profile reports rather than deletes. Detail: {detail}"
        ),
    )
}

/// The document-scoped limitation for a font that supplied no usable widths.
pub fn font_widths_absent(detail: &str) -> Limitation {
    Limitation::document(
        FONT_WIDTHS_ABSENT,
        format!(
            "A font on this document supplies no usable width information, so affected runs \
             report an ABSENT advance rather than a guessed one — and no ink box is measured \
             for them, since a box with no width would have to be invented. The origin is \
             unaffected: it comes from the content stream. Detail: {detail}"
        ),
    )
}

/// The document-scoped declaration for a document the empty user password opened.
pub fn encrypted_empty_user_password() -> Limitation {
    Limitation::document(
        ENCRYPTED_EMPTY_USER_PASSWORD,
        "This document's bytes are encrypted and its user password is empty, so the backend \
         authenticated with that password, decrypted every object and removed `/Encrypt` before \
         this engine read anything: no secret was needed and none was supplied. Nothing was \
         withheld — the runs, boxes and locators are the decrypted document's own, and \
         `source.sha256` binds to the ciphertext on disk, which is the file a reader holds. What \
         this declares is that those bytes ARE ciphertext, which nothing else on the artifact \
         says. An owner password, where the document carries one, states what a conforming reader \
         may let a user do with the document; it is not a reading key, and this engine enforces \
         no such permission.",
    )
}

/// The document-scoped limitation for an open that needed the cross-reference repair.
///
/// Document-scoped rather than profile-scoped, deliberately: the *policy* is on the profile
/// (`xref_repair`) and is declared on every artifact, while this says something about **this
/// document** — that it was malformed and what was done about it. A reader must be able to tell
/// "the repair was available" from "the repair fired here".
pub fn xref_entry_padded(entries_padded: u32) -> Limitation {
    Limitation::document(
        XREF_ENTRY_PADDED,
        crate::xref::repaired_detail(entries_padded),
    )
}

/// The document-scoped limitation for an open that needed the bytes-past-`%%EOF` trim.
///
/// Document-scoped for the same reason as [`xref_entry_padded`]: the policy is on the profile
/// (`xref_repair`), and this says that the repair fired **here** and how much it dropped.
pub fn trailing_bytes_trimmed(bytes_trimmed: u32) -> Limitation {
    Limitation::document(
        TRAILING_BYTES_TRIMMED,
        crate::xref::trimmed_detail(bytes_trimmed),
    )
}

/// Content streams the backend returned short of a failed Adler-32 check (decision #183).
///
/// **What it says is bounded by what is known**, which is the whole design of it. Known: the
/// check failed, on how many streams, and how many bytes of decoded content the backend did not
/// return — the deflate data inflates to a length this engine measures, and `lopdf` returned
/// fewer. Not known, and therefore not claimed: what those bytes held. A content stream's bytes
/// are operators, so a missing tail may be a page's last paragraph, one table rule, or nothing
/// that draws at all, and the count of operations or characters lost is not derivable without
/// reading a stream the backend has already decided not to return.
///
/// Document-scoped and counted, as [`trailing_bytes_trimmed`] is: the fact is about these bytes,
/// not about the profile.
pub fn content_stream_check_failed_short(streams: u64, bytes_lost: u64) -> Limitation {
    Limitation::document(
        CONTENT_STREAM_CHECK_FAILED_SHORT,
        format!(
            "{streams} content stream(s) of this document carry deflate data that reaches its end \
             and FAILS ITS ADLER-32 CHECK, and the backend returned {bytes_lost} fewer byte(s) of \
             decoded content than that data inflates to. The page is read from the bytes it \
             returned, so the text, boxes and locators in this artifact are real and nothing is \
             invented — but the tail of each affected stream is NOT in the artifact, and no \
             limitation on a shorter read says so. WHAT THOSE BYTES HELD IS NOT STATED, because it \
             is not known: a content stream's bytes are operators, so a missing tail may be the \
             page's last paragraph, a single ruling line, or nothing that draws at all. It is not a \
             count of lost text and must not be read as one. The check failing is the document's \
             own integrity claim about those bytes failing; `lopdf`'s zlib reader drops the output \
             of the read that fails and retries raw deflate only where no read before it returned \
             bytes, so a stream failing early comes back whole and is not counted here. Nothing \
             was refused and nothing was repaired: decision #180 refuses a stream whose data does \
             NOT reach its end, where the data itself is gone, and this stream's data is intact.",
        ),
    )
}

/// Runs read through what their font itself states, where the map it declares has no answer
/// (decision #43, `declared-font-codes-v3`).
pub fn unmapped_codes_read_from_font(runs: u32) -> Limitation {
    Limitation::document(
        UNMAPPED_CODES_READ_FROM_FONT,
        format!(
            "{runs} text run(s) held character codes the font's declared map does not cover — no \
             entry in its `/ToUnicode` CMap, a `/Differences` glyph name outside this profile's \
             glyph table, or no map at all — and were read through what the font itself states: \
             its declared encoding behind the `/ToUnicode`, a glyph name by the Adobe Glyph List \
             or its specification's rules (`uniXXXX`, `uXXXX`, components joined by underscores, \
             a suffix after a full stop dropped), or an embedded TrueType program's \
             own cmap and glyph names. Only codes the declared map leaves unmapped are read this \
             way, so nothing the document declared is overridden; no character is supplied that \
             the font does not state, and a control or private-use value is refused. A run with a \
             code none of these maps is still omitted and counted under `broken-font-encoding`."
        ),
    )
}

/// The document-scoped limitation for a font whose encoding could not map every code.
///
/// The runs that could not be decoded are **absent from the artifact**, and their count is here.
/// Never a substitution character: a `U+FFFD` this engine put in a run would be a character the
/// document does not contain, and downstream nothing could tell it from one the document states —
/// which a font may, and which [`replacement_character_in_text`] counts.
pub fn broken_font_encoding(runs_dropped: u32, detail: &str) -> Limitation {
    Limitation::document(
        BROKEN_FONT_ENCODING,
        format!(
            "{runs_dropped} text run(s) contained character codes THIS PROFILE could not map — \
             neither the font's `/ToUnicode` CMap nor its simple encoding produced a character for \
             them. Those runs are OMITTED from this artifact rather than decoded approximately: no \
             `U+FFFD`, no best-guess glyph, and nothing dropped silently. Text that IS decodable on \
             the same page is present and unaffected, with exact origins. A consumer must read this \
             document's text as incomplete, and must not infer from a run's absence that the page \
             is blank there.\n\n\
             **This does not say the document is at fault, and until v1-S6.1 it did.** The earlier \
             wording opened `A font on this document has an incomplete or damaged encoding`, which \
             was a false statement about conformant files: the reader was splitting simple fonts' \
             single-byte codes into pairs, so codes that were never in the document arrived here \
             unmappable, and 8 417 runs were dropped from one 28-page corpus document under that \
             sentence. A declaration that misattributes is worse than none, because a reader acts \
             on it — someone would have gone to fix a document with nothing wrong with it. What \
             this code reports now is what can actually be established: a code arrived, and this \
             profile had no character for it. Whether the cause is a damaged font, an encoding this \
             profile does not vendor, or a defect in this reader is NOT decided here. Detail: \
             {detail}"
        ),
    )
}

/// The same gap as [`broken_font_encoding`], stated on the page it cost: how many runs the page
/// lost and how many it kept. The document total names no page, so a page that kept 2 of its 317
/// runs read as whole, and `page_binding_status` called a negative search over it a real
/// observation. Two counts and no ratio: the reader judges.
///
/// `kept` counts runs read from the page's own text, not recognized ones.
pub fn broken_font_encoding_on_page(page: u32, lost: u32, kept: u32) -> Limitation {
    Limitation {
        lost: Some(lost),
        kept: Some(kept),
        ..Limitation::page(
            page,
            BROKEN_FONT_ENCODING,
            format!(
                "{lost} text run(s) lost, {kept} kept: this profile could not map the lost runs' \
                 character codes, so they are omitted and this page's text is incomplete. A short \
                 or empty run list on this page is a declared gap, not a sparse page."
            ),
        )
    }
}

/// A page its fonts left text undecoded on, read from its drawing instead (decision #199): drawn
/// whole without its images and read by the recognizer the profile pins. Its `words` recognized
/// runs are arranged as the page's text and written in Markdown, HTML and the element view; its
/// `kept` extracted runs stay in the record, after them, in no line, block or table, and those
/// views leave them out. No `lost`: [`broken_font_encoding_on_page`] counts what the fonts lost.
pub fn broken_font_page_recognized(page: u32, words: u32, kept: u32) -> Limitation {
    Limitation::page(
        page,
        ethos_parser_core::codes::BROKEN_FONT_PAGE_RECOGNIZED,
        format!(
            "This page's fonts left text undecoded, so the page was drawn without its images and \
             read by the recognizer: its {words} recognized run(s) are the page's text in Markdown, \
             HTML and the element view. Its {kept} extracted run(s) stay in this record, after \
             them and in no line, block or table, and those views leave them out: text a font did \
             decode may still not be the text the page shows."
        ),
    )
}

/// A page its fonts left text undecoded on that was not read from its drawing, and why (decision
/// #199): the renderer would not draw it — `type3-glyph-images` where its Type3 glyphs draw images
/// a drawing without images leaves out — or the recognizer did not read it. The page keeps its
/// extracted runs as they were. The reason stays the first code in backticks of the detail.
pub fn broken_font_page_not_recognized(page: u32, reason: &str) -> Limitation {
    Limitation::page(
        page,
        ethos_parser_core::codes::BROKEN_FONT_PAGE_NOT_RECOGNIZED,
        format!(
            "This page's fonts left text undecoded, and the page was NOT read from its drawing: \
             `{reason}`. Its text is its extracted runs, as without `--ocr-undecoded`."
        ),
    )
}

/// The document-scoped limitation for pages where the alignment rule refused a candidate grid.
///
/// **The near-miss disclosure** (`docs/history/09-V1-MILESTONES.md` S2, decision 7). Columns that almost
/// line up must not become a table — but a reader who sees only `tables: []` cannot tell that
/// case from a page with nothing grid-shaped on it at all. This says which pages the alignment
/// rule looked hard at, and which precondition each one failed.
///
/// **Not a confidence field.** It reports that a refusal happened and names the rule that
/// refused. It never grades how close the candidate came, because a "0.8 table" is exactly the
/// number `docs/01-CONTRACT.md` §9 forbids.
pub fn unruled_candidate_refused(refusals: &[(u32, crate::unruled::Refusal)]) -> Limitation {
    let mut detail = String::from(
        "On some pages the alignment rule built a candidate grid from the text's own positions \
         and REFUSED it, so no table was emitted there. This is the difference between `no grid \
         was implied here` and `a grid was implied and judged incoherent`, and only the second \
         one is reported below. Nothing was repaired, relaxed or partially emitted: a candidate \
         either satisfies every precondition of `unruled-align-v1` or it produces no table. \
         Refused by page:",
    );
    for (page, r) in refusals {
        detail.push_str(&format!("\n  - page {page}: {}", r.detail()));
    }
    Limitation::document(
        ethos_parser_core::codes::UNRULED_TABLE_CANDIDATE_REFUSED,
        detail,
    )
}

/// Pages where the **ruled** rule built a candidate lattice and refused it (v1-S7b).
///
/// The companion to [`unruled_candidate_refused`], and it exists for the same reason: without it,
/// a page where rectangles implied a grid that their own ink did not draw is indistinguishable
/// from a page that painted nothing. Both say `tables: []`.
pub fn ruled_candidate_refused(refusals: &[(u32, crate::tables::RuledRefusal)]) -> Limitation {
    let mut detail = format!(
        "On some pages the rectangles the document painted implied a grid and the ruled rule \
         REFUSED it, so no table was emitted there. This is the difference between `nothing \
         grid-shaped was drawn here` and `a grid was implied and judged incoherent`, and only the \
         second one is reported below. Nothing was repaired or partially emitted: a candidate \
         either satisfies every precondition of `{}` or it produces no table.",
        ethos_parser_core::TABLE_DETECTION_V14
    );
    // **Grouped by precondition, so the reasoning is stated once.** The ruled rule refuses 481 of
    // `nist-sp-800-53r5`'s 492 pages; repeating a five-line explanation per page would put a
    // quarter of a megabyte of identical prose inside a hashed artifact. Every page is still
    // named with its own numbers, so nothing is truncated — only the prose is de-duplicated.
    let mut kinds: std::collections::BTreeMap<&'static str, (String, Vec<String>)> =
        std::collections::BTreeMap::new();
    for (page, r) in refusals {
        let e = kinds
            .entry(r.kind())
            .or_insert_with(|| (r.explanation(), Vec::new()));
        e.1.push(format!("page {page} ({})", r.detail()));
    }
    for (kind, (explanation, pages)) in kinds {
        detail.push_str(&format!(
            "\n\n  {kind}: {explanation}\n  Refused on {} page(s): {}",
            pages.len(),
            pages.join(", ")
        ));
    }
    Limitation::document(
        ethos_parser_core::codes::RULED_TABLE_CANDIDATE_REFUSED,
        detail,
    )
}

/// Pages where the **stroke-ruled** rule built a candidate band and refused it (v1-S8).
///
/// The third companion to [`unruled_candidate_refused`] and [`ruled_candidate_refused`], grouped
/// by precondition for the same reason the ruled one is: this rule builds a candidate on any page
/// that draws two rows of lines ending at common x positions, so a per-page copy of a five-line
/// explanation would put more prose about refusals into the artifact than there is text on the
/// pages. Every page is still named with its own numbers; only the reasoning is de-duplicated.
pub fn stroke_ruled_candidate_refused(
    refusals: &[(u32, crate::stroke_ruled::Refusal)],
) -> Limitation {
    let mut detail = format!(
        "On some pages the ruling lines the document stroked implied a grid and the stroke-ruled \
         rule REFUSED it, so no table was emitted there. This is the difference between `nothing \
         grid-shaped was ruled here` and `a grid was implied and judged incoherent`, and only the \
         second one is reported below. Nothing was repaired or partially emitted: a candidate \
         either satisfies every precondition of `{}` or it produces no table.",
        ethos_parser_core::TABLE_DETECTION_STROKE_V2
    );
    let mut kinds: std::collections::BTreeMap<&'static str, (String, Vec<String>)> =
        std::collections::BTreeMap::new();
    for (page, r) in refusals {
        let e = kinds
            .entry(r.kind())
            .or_insert_with(|| (r.explanation(), Vec::new()));
        e.1.push(format!("page {page} ({})", r.detail()));
    }
    for (kind, (explanation, pages)) in kinds {
        detail.push_str(&format!(
            "\n\n  {kind}: {explanation}\n  Refused on {} page(s): {}",
            pages.len(),
            pages.join(", ")
        ));
    }
    Limitation::document(
        ethos_parser_core::codes::STROKE_RULED_TABLE_CANDIDATE_REFUSED,
        detail,
    )
}

/// Candidates the **tracks** rule grew from the whitespace across a page's lines and refused
/// (decision #182).
///
/// The fourth companion, and the one that was missing while it mattered most: the census for
/// decision #182 found 189 documents over three corpora that hold a table in ground truth, emit
/// none, and declare a refusal from `unruled-align-v1` or `ruled-rects-v14` — a reason from a rule
/// that was not the one that would have had to fire. On 187 of them this rule ran and declined in
/// silence, so the artifact named the wrong near miss and the right one not at all.
///
/// **Grouped by clause, and per page by clause**, for the reason the ruled builder gives: this
/// rule grows a candidate wherever two lines share tracks, so a page can refuse several, and a
/// per-candidate copy of a three-line explanation would put more prose about refusals in the
/// artifact than there is text on the page. The count and the widest candidate are kept per page,
/// so nothing is hidden — only the reasoning is said once.
pub fn tracks_candidate_refused(refusals: &[(u32, crate::tracks::Refusal)]) -> Limitation {
    let mut detail = format!(
        "On some pages the whitespace across the document's own lines grew a candidate grid and \
         the tracks rule REFUSED it, so no table was emitted there. This is the difference \
         between `no grid was implied here` and `a grid was implied and one clause of the rule \
         declined it`, and only the second one is reported below — a candidate of a single line \
         is neither. Nothing was repaired, relaxed or partially emitted: a candidate either \
         satisfies every clause of `{}` or it produces no table. The clause that declined is \
         named, because which precondition failed is the whole of what this says.",
        ethos_parser_core::TABLE_DETECTION_TRACKS_V16
    );
    // kind -> (explanation, page -> (candidates, the widest shape))
    type PerPage = std::collections::BTreeMap<u32, (usize, crate::tracks::Shape)>;
    let mut kinds: std::collections::BTreeMap<&'static str, (String, PerPage)> =
        std::collections::BTreeMap::new();
    for (page, r) in refusals {
        let e = kinds
            .entry(r.kind())
            .or_insert_with(|| (r.explanation().to_string(), PerPage::new()));
        let slot = e.1.entry(*page).or_insert((0, r.shape()));
        slot.0 += 1;
        let widest = slot.1;
        let shape = r.shape();
        if (shape.rows, shape.columns) > (widest.rows, widest.columns) {
            slot.1 = shape;
        }
    }
    for (kind, (explanation, pages)) in kinds {
        let listed: Vec<String> = pages
            .iter()
            .map(|(page, (count, widest))| {
                format!("page {page} ({count} candidate(s), the largest {widest})")
            })
            .collect();
        detail.push_str(&format!(
            "\n\n  {kind}: {explanation}\n  Refused on {} page(s): {}",
            listed.len(),
            listed.join(", ")
        ));
    }
    Limitation::document(
        ethos_parser_core::codes::TRACKS_TABLE_CANDIDATE_REFUSED,
        detail,
    )
}

/// The document-scoped limitation for a file that carries no tagged-structure tree.
///
/// **The honest answer for an untagged document**, and the reason
/// `capabilities.structural_locators: true` is a claim about *looking* rather than about finding.
/// This profile read the catalog, found no `/StructTreeRoot`, and invented nothing — no role
/// deduced from a font size, no table inferred from a `"Table 3:"` prefix (parity checklist P14).
pub fn untagged_structure_tree_absent() -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::UNTAGGED_STRUCTURE_TREE_ABSENT,
        "This document's catalog declares no `/StructTreeRoot`, so it carries no tagged-structure \
         tree and NO ROLE PATH EXISTS to report. Marked-content ids are still captured verbatim \
         where the content stream supplies them, and they are still not structural addresses — an \
         id with no tree to resolve it against names nothing. No role path is inferred to fill \
         the gap, and no table is read from a caption's wording. Headings may be inferred from \
         the type the page draws where the profile's `heading_inference_rule` runs, but never as \
         a role path: such a run carries `inferred_heading` and the artifact then declares \
         `headings-inferred-from-type`, so on the wire an inferred heading is distinguishable \
         from structure the author wrote — the one condition that makes inferring one honest.",
    )
}

/// The document-scoped disclosure that headings were inferred from type (decision #29).
///
/// Declared only when the rule fired on at least one line. It names the count, the rule and the
/// body reference it measured on this document, so a reader can re-derive the cut — six fifths of
/// that reference — without the engine. [`untagged_structure_tree_absent`] stays declared beside
/// it as the precondition: the catalog still declares no `/StructTreeRoot`. Where the document
/// declares a tree that tags no heading (decision #94), `tagged`, the detail says that instead.
pub fn headings_inferred_from_type(
    lines: u32,
    bold: u32,
    labels: u32,
    as_text: u32,
    rule: &str,
    body_em: i64,
    tagged: bool,
) -> Limitation {
    let precondition = if tagged {
        "The document's structure tree tags no heading — none of its elements is an `H` or \
         `H1`–`H6`"
    } else {
        "The document declares no author structure — no `/StructTreeRoot`, or only one this \
         engine wrote"
    };
    let sized = lines.saturating_sub(bold).saturating_sub(labels);
    // Decision #77: said only where it happened, so a document with no lede reads as before.
    let ledes = if as_text > 0 {
        format!(
            " {as_text} further line(s) the rule read stand in a unit of more than {} words, a lede \
             set in display type, and were read as text: their runs carry no `inferred_heading`.",
            crate::units::HEADING_MAX_WORDS
        )
    } else {
        String::new()
    };
    Limitation::document(
        ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE,
        format!(
            "{lines} line(s) of this document were read as headings from the TYPE THE PAGE DRAWS, \
             under `{rule}`, and their runs carry `inferred_heading`. {sized} of them are set at \
             least 6/5 of the body em measured here, {body_em} centipoints — the document's \
             largest common size, the largest rendered em holding a twentieth of its body \
             characters on ten or more lines — and are ranked by that size, the largest level 1. \
             {bold} are bold lines at the body em or larger that stand apart from their \
             neighbours, where the leading-gap cut put the line in a block of its own or, for a \
             line opening with a section number, more than half a line of space stands above \
             it, in a document whose body is not bold; they are the level \
             below the smallest size. {labels} are labels: bold lines at the head of their text \
             that do not stand apart, of at most 60 characters, whose text no three lines of the \
             document share, at level 7, below every ranked level, which the projections write \
             as bold lines and never with `#` — except, in a document that declares no author \
             structure and no line of which ranks, labels heading recurring sections: the last \
             inked run before each is not bold, the two lines after it are text in no bold, and \
             another label in its font and size does the same; those are level 1 — and where \
             no font and size recur so, the first such label over a paragraph, the text after it \
             opening in no lower-case letter and the next line after that text in reading order \
             set below it no farther than it is from the label, that names no figure or table, \
             is level 1 alone.{ledes} A line of one character is read by its type: a digit at any \
             size, a letter unless the line is set at twice the body em or more — a drop cap, \
             which is sunk into the lines it opens — and no other character at any size; and a \
             line is the runs reading order puts on one baseline, never every run the page drew \
             at that height. A level deeper than 1 travels as \
             `inferred_heading_level`. \
             {precondition} — so EVERY heading in this artifact is this engine's measurement of \
             type and NONE is the author's, and each level is a rank of type sizes, not the \
             author's outline."
        ),
    )
}

/// The document-scoped limitation for marked content the structure tree never claims.
///
/// Distinct from an untagged document: here there **is** a tree and it does not reach this
/// content. The runs keep their bare marked-content ids and gain no role path.
pub fn structure_mcid_unbound(runs: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::STRUCTURE_MCID_UNBOUND,
        format!(
            "{runs} text run(s) carry a marked-content id that NO structure element in this \
             document's tree claims. This document is tagged; its tree simply does not reach that \
             content. Those runs are present and complete, with exact origins, and carry their \
             marked-content id alone rather than a role path — the id is the join key, and a join \
             that found nothing produces no address. No nearest-match was attempted: binding a run \
             to a role path the tree did not give it would file text under a heading that does not \
             claim it."
        ),
    )
}

/// The document-scoped limitation for tree citations no run answered.
///
/// The mirror of [`structure_mcid_unbound`]. Never filled in: a node standing in for
/// cited-but-absent content would be text this engine authored.
pub fn structure_item_without_content(items: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::STRUCTURE_ITEM_WITHOUT_CONTENT,
        format!(
            "This document's structure tree cites {items} marked-content item(s) that NO run on \
             the named page carried. The tree says there is content there and the content stream \
             did not mark any. Counted rather than filled: an empty node standing in for cited \
             content would be a node this engine authored, and a consumer could not tell it from \
             one the document produced. A reader must not conclude from this that those pages are \
             blank — only that the tree and the content stream disagree about what is marked."
        ),
    )
}

/// The document-scoped limitation for structure-tree references to objects the file does not hold.
pub fn structure_reference_undefined(references: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::STRUCTURE_REFERENCE_UNDEFINED,
        format!(
            "{references} reference(s) in this document's structure tree name an object the \
             cross-reference table lists as no object in use, as a row at offset 0 does. Each is \
             read as null, as PDF 32000-1 §7.3.10 reads a reference to an undefined object, so \
             whatever element the author meant there is in no role path; a run it would have \
             claimed is counted in `structure-mcid-unbound`. The text itself is read."
        ),
    )
}

/// A page this reader could not read, and why (decision #197). Its `lost` is 1, the page, so the
/// projections carry it as `source_losses`.
pub fn page_not_read(page: u32, error: &ethos_parser_core::EngineError) -> Limitation {
    Limitation {
        lost: Some(1),
        ..Limitation::page(
            page,
            ethos_parser_core::codes::PAGE_NOT_READ,
            format!(
                "This page was NOT read, so nothing on it is in this artifact, and the \
                 document's other pages are read. A page with no record here is a declared gap, \
                 not a blank page. Why: {error}"
            ),
        )
    }
}

/// The document-scoped limitation for `BDC` property lists supplied by name.
///
/// An **unread** id and an **absent** id are different facts, and only the second means "this
/// content is outside the structure tree".
pub fn mcid_property_list_by_name(sequences: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::MCID_PROPERTY_LIST_BY_NAME,
        format!(
            "{sequences} marked-content sequence(s) supplied their property list as a NAME \
             indirecting through the page's `/Properties` resource (PDF 32000-1 §14.6.2) rather \
             than inline. This profile does not resolve that indirection, so any `/MCID` in those \
             property lists went unread and their content can look unmarked when it is not. \
             Declared rather than silently treated as `no id`: an id this reader did not resolve \
             is not the same as an id the document did not write."
        ),
    )
}

/// The document-scoped disclosure for a tagged table emitted with geometry typed-absent (v2-S24).
///
/// **What this meant changed at v2-S24, and the change is the slice.** Through v1-S3 it declared
/// that a `/Table` the tree describes was found by no detector and *therefore emitted nothing* —
/// the engine declining to place cells it could not distinguish on the wire from reconstructed
/// ones. `DerivationClass` is now that distinction, so the engine emits the table under
/// its tagged rule as `Extracted` and this limitation instead **discloses** that it carries no
/// geometry: a consumer reading only the assurance block learns some of this document's tables have
/// no box and cannot enter a grounding projection.
pub fn tagged_table_without_geometric_table(pages: &[u32]) -> Limitation {
    let list: Vec<String> = pages.iter().map(u32::to_string).collect();
    Limitation::document(
        ethos_parser_core::codes::TAGGED_TABLE_WITHOUT_GEOMETRIC_TABLE,
        format!(
            "This document's structure tree describes a `/Table` on page(s) {} that NO geometric \
             detector matched — the page paints no grid of rectangles there and its text implies \
             no coherent alignment lattice. The table IS emitted, under `{}`: its \
             shape is read from the document's own `/TR`/`/TD`/`/RowSpan`/`/ColSpan` tags and its \
             cell text from the runs the tree binds beneath each cell, so it is `Extracted` — the \
             document's own statement — rather than a grid this engine inferred. It carries NO \
             geometry: the structure tree names no coordinate, so the box is reported absent \
             (`not_reported_by_structure_tree`) and none is invented, and the geometric \
             cross-check is not-applicable because there is no box to compare. Because it has no \
             box it is OMITTED from any `ethos.grounding.v1` projection of this document, which is \
             what this disclosure exists to make visible; the text is present and complete, so the \
             table's content is addressable even though its grid is not.",
            list.join(", "),
            ethos_parser_core::TABLE_DETECTION_TAGGED_V2
        ),
    )
}

/// The document-scoped disclosure for a structure tree this engine's own writer created
/// (auto-tagging S1, `docs/23-AUTO-TAGGING-SCOPE.md` §4.2).
///
/// A disclosure in the limitation slot on the precedent of
/// [`tagged_table_without_geometric_table`] (v2-S24), and like that code it still names something
/// missing: an author's structure. Declared beside — never instead of — the `derivation` every
/// `pdf_tagged` locator carries, so a consumer reading only the assurance block learns whose tree
/// the role paths came from. `untagged_structure_tree_absent` is not declared with it: a tree was
/// read and a role path exists, so that code's detail would be false on both counts.
///
/// `elements` is how many elements carry the owner attribute and `tree_elements` how many the
/// tree holds in all. The writer tags only a document with no tree, so on its output the two are
/// equal and the detail says every role path is this engine's; a tree that mixes an author's
/// elements with this engine's — a shape nothing produces, and nothing forbids a hand from
/// producing — is said to be mixed rather than described by a sentence that would be false of it.
pub fn structure_tree_engine_written(
    elements: u32,
    tree_elements: u32,
    runs: u32,
    rules: &std::collections::BTreeSet<String>,
) -> Limitation {
    let rules = if rules.is_empty() {
        "no `/Rule` name".to_string()
    } else {
        let list: Vec<&str> = rules.iter().map(String::as_str).collect();
        format!("`/Rule` {}", list.join(", "))
    };
    let whose = if elements >= tree_elements {
        "The input carried no author structure tree — the writer tags only such a document — so \
         EVERY role path in this artifact is this engine's own block cut read back and NONE is \
         the author's: a `/Div` here says where a stretch of text lies, never what it is."
            .to_string()
    } else {
        format!(
            "The other {} element(s) of the tree carry no such attribute, so this tree MIXES an \
             author's elements with this engine's — a shape the writer never produces, because \
             it tags only a document with no tree — and each locator's `derivation` says which \
             element cited it.",
            tree_elements.saturating_sub(elements)
        )
    };
    Limitation::document(
        ethos_parser_core::codes::STRUCTURE_TREE_ENGINE_WRITTEN,
        format!(
            "This document's structure tree is THIS ENGINE'S OWN, read back out of the file: \
             {elements} of its {tree_elements} structure element(s) carry an attribute object \
             owned by `/EthosParser` with `/Derivation /Computed` ({rules}), and {runs} text \
             run(s) bind under them with `derivation: computed` on their `pdf_tagged` locator. \
             {whose} A reader that does not read the owner attribute sees author structure; this \
             declaration and the class on every tagged locator are what say otherwise."
        ),
    )
}

/// The document-scoped limitation for an XFA packet this profile does not parse (v1-S4).
///
/// **Detected, declared, never parsed** (checklist L15). XFA is an XML form description living
/// beside — or instead of — the static AcroForm, and reading it is a different format inside a
/// PDF wrapper.
pub fn xfa_forms_not_extracted() -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::XFA_FORMS_NOT_EXTRACTED,
        "This document's `/AcroForm` declares an `/XFA` packet: an XML form description this \
         profile does NOT parse. Static AcroForm fields alongside it are still read and emitted, \
         but a dynamic XFA form keeps its real field set and values in that packet — so a sparse \
         or empty set of field nodes on this document must NOT be read as `this form is blank`. \
         Parsing XFA is reading a second format inside a PDF wrapper, with its own escaping, its \
         own versions and its own failure modes; doing it badly would produce field values that \
         look exactly like ones read from the file's own dictionaries.",
    )
}

/// The document-scoped limitation for a widget whose parent field would not resolve (v1-S4).
///
/// **The repair that is not performed.** LiteParse repairs orphaned widgets in memory and always
/// flattens; this engine emits the widget with what it declares about itself and says the link was
/// broken. A repair nobody recorded hands the reader a document other than the one they have.
pub fn form_field_parent_unresolved(widgets: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::FORM_FIELD_PARENT_UNRESOLVED,
        format!(
            "{widgets} widget annotation(s) name a `/Parent` field that could not be resolved — \
             a missing object, or a `/Parent` chain that loops. Those widgets ARE emitted, \
             carrying whatever they declare about themselves; what is missing is the part of \
             their fully-qualified name, type or value that only an ancestor held. NOTHING WAS \
             REPAIRED: no parent was inferred from position, no `/Kids` array was rewritten, and \
             the source bytes are untouched. A field name here may therefore be shorter than the \
             form intends, or absent — and that is visible rather than papered over."
        ),
    )
}

/// Check box and radio button widgets whose state this engine does not report (decision #162).
pub fn form_field_state_not_determinable(widgets: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::FORM_FIELD_STATE_NOT_DETERMINABLE,
        format!(
            "{widgets} check box or radio button widget(s) carry no state this engine reports: the \
             widget names no appearance state (`/AS`), names one its normal appearance \
             (`/AP /N`) does not draw, or names a drawn state whose name is not UTF-8 (on, but \
             which option cannot be read). Each carries `state` \
             `not_determinable` with that reason. Nothing stands in for it: `/V` is the field's \
             value, shared by every widget of a radio group, not the state a widget shows, and is \
             not read in its place; a form has no third state, so none is reported."
        ),
    )
}

/// Runs whose string ends part-way through a character code (review 2026-09-26).
pub fn string_ends_mid_code(runs: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::STRING_ENDS_MID_CODE,
        format!(
            "{runs} text run(s) end part-way through a character code: a string of odd length \
             shown with a font whose codes are two bytes. Its lone last byte is read as a code of \
             its own — `<004142>` as the codes `0x41` and `0x42` — which is what Ghostscript \
             renders; pdf.js reads the byte as the first of a code, and PDF 32000-1 §9.7.6.3 maps \
             it to `.notdef`. The renderers disagree, so no reading is the document's own. These \
             runs keep the one a renderer draws, text and pen travel alike, because dropping them \
             lost text renderers show on real documents; this declaration is how a consumer knows \
             which runs hold it."
        ),
    )
}

/// Form field values and annotation `/Contents` holding bytes this engine will not decode (review
/// 2026-09-26), on `outline-title-undecodable`'s precedent.
pub fn form_annotation_text_undecodable(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::FORM_ANNOTATION_TEXT_UNDECODABLE,
        format!(
            "{count} form field value(s) and label(s) and annotation `/Contents` hold bytes this \
             engine will not decode, so those fields carry the value `unsupported` or no label and \
             those annotations no text, each keeping its object id, its rectangle and its flags. A PDF text string is \
             UTF-16BE or UTF-8 behind a byte-order mark and PDFDocEncoding otherwise (§7.9.2.2). \
             This engine reads PDFDocEncoding through a table qpdf, pdf.js and Ghostscript agree \
             on, and will not guess where they part — `0x1B`, `0x7F`, `0x9F` and `0xAD` — nor read \
             a control character other than tab, line feed and carriage return, or a malformed \
             UTF-16 or UTF-8 string. A name-valued `/V` that is not UTF-8 is counted here too. \
             Absent and counted, as an outline title is (`outline-title-undecodable`)."
        ),
    )
}

/// The document-scoped limitation for a run stopped by the configured page budget.
pub fn resource_limit_pages(budget: u32, page_count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::RESOURCE_LIMIT_PAGES,
        format!(
            "A configured page budget of {budget} stopped this run before the document's \
             {page_count} pages were exhausted. Pages past the budget are `quarantined`: they \
             exist, they were never read, and nothing may be concluded about their contents. \
             The artifact's terminal state is `partial` for exactly this reason and must not be \
             presented as a complete reading of the source."
        ),
    )
}

/// A text finding, counted and declared (v1-S6).
///
/// **Document-scoped, because it is a fact about this document** rather than about the profile.
/// The runs it counts are all still in the artifact, with their text, their origins and their
/// place in reading order — this is a summary so that a consumer reading the assurance block
/// learns the observation exists without diffing node lists. It is not a record of anything
/// removed, because nothing was removed.
pub fn text_finding(code: &str, count: u32) -> Limitation {
    let detail = match code {
        ethos_parser_core::codes::INVISIBLE_RENDER_MODE_TEXT => format!(
            "{count} text run(s) were drawn in an INVISIBLE rendering mode — `Tr 3`, or `Tr 7` \
             with nothing painted through the clip it sets — which fill nothing and stroke \
             nothing (PDF 32000-1 Table 106). Every one of them is \
             in this artifact, with its text and its origin, and NONE was removed: text that is \
             invisible to a human reader is still text a machine reads, and deleting it would \
             make a document that hides an instruction indistinguishable from one that says \
             nothing. This profile does not decide what it is looking at. The same mode carries a \
             scanner's OCR layer under a page image, which is ordinary and useful, and a prompt \
             hidden behind a picture, which is not — and nothing in the content stream tells the \
             two apart. A consumer with context this engine does not have decides; the engine \
             reports."
        ),
        ethos_parser_core::codes::OFF_PAGE_TEXT => format!(
            "{count} text run(s) have an origin OUTSIDE the page's visible box — outside \
             `/CropBox` where the page declares one, outside `/MediaBox` otherwise, measured \
             after `/Rotate`. They are in the file and not on the page. Every one is in this \
             artifact and none was removed, for the reason invisible text is not removed: content \
             a reader cannot see is still content a machine reads. Ordinary causes exist — \
             printer's marks, a trimmed bleed area, an editing remnant — and this profile does \
             not distinguish them from deliberate concealment, because the geometry does not."
        ),
        ethos_parser_core::codes::TINY_TEXT => format!(
            "{count} text run(s) were drawn with a rendered em UNDER ONE POINT — the vertical scale \
             of the text rendering matrix, the `Tf` size carried through the text matrix and the \
             CTM — and none was removed: text too small to read is still text a machine reads. \
             Fine print a magnifier shows is flagged as well as text shrunk out of sight; this \
             profile reports the size, not whether anyone could read it. A Type 3 font whose \
             `/FontMatrix` is not the 1/1000 default is not measured."
        ),
        ethos_parser_core::codes::HIDDEN_LAYER_TEXT => format!(
            "{count} text run(s) lie in OPTIONAL CONTENT the document's default configuration \
             switches off — a `BDC /OC` sequence, or a form XObject whose `/OC`, names a group \
             `/OCProperties /D` lists `/OFF`, or does not list `/ON` under `/BaseState /OFF` — so a \
             viewer opening the file does not show them, and none was removed. A layer a reader \
             can switch on, a watermark set aside for printing and a hidden instruction look the \
             same here; `/AS` auto-state, usage and intents are not read."
        ),
        ethos_parser_core::codes::FILL_MATCHES_BACKGROUND_TEXT => format!(
            "{count} text run(s) are FILLED IN THE COLOUR BENEATH THEM — the same device colour, \
             operand for operand, as the last rectangle a fill painted under the whole run, or \
             exactly white where nothing was painted beneath it — and none was removed. A comparison of \
             operands and never of contrast: faint text is not flagged, colours in different \
             spaces are not converted, transparency is not read — a fill painted under a `gs` \
             is not compared — and neither text over an image, a shading, a stroke or any other \
             shape, nor under a text clip, nor text the page clips away, draws under a `gs` \
             that may blend or mask it, draws with no known advance or in a Type 3 font is \
             compared; a glyph painted as a box is not read as one."
        ),
        ethos_parser_core::codes::OPTIONAL_CONTENT_MEMBERSHIP_NOT_EVALUATED => format!(
            "{count} text run(s) lie in optional content an `/OCMD` membership dictionary \
             governs, which this profile does not evaluate: whether a viewer shows them is not \
             known, so they carry no `hidden-layer` finding, and every one is in this artifact."
        ),
        other => format!("{count} run(s) carry the `{other}` observation."),
    };
    Limitation::document(code, detail)
}

/// Form XObjects were drawn on THIS document and not descended into (v2.2-S2).
///
/// The sibling of [`inline_images_not_emitted`] and `xobject_name_unresolved`, and it should have
/// existed with them. All three answer the same question — *did this reader lose something here?*
/// — and form XObjects were the one case where the answer was only ever given about the engine
/// rather than about the document: `FORM_XOBJECT_TEXT_NOT_DESCENDED` is profile-scoped and rides
/// on every artifact, so a reader holding one learned that this profile never descends and never
/// learned whether it had just needed to.
pub fn form_xobjects_not_descended(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED,
        format!(
            "{count} XObject(s) were drawn on this document with `Do` and NOT entered, so any \
             text they draw is absent from this artifact: a form that draws itself, directly or \
             through another, one nested deeper than eight, one whose `/Matrix` is not six \
             numbers, or an XObject that reads as neither an image nor a form this reader can \
             open. Every other form is read as the page's own content. The count is the point: a \
             page whose only drawing is such a `Do` otherwise emits zero nodes while \
             `pages_failed` reads 0. **A short run list on this document is a declared gap, not a \
             sparse page.** The profile's `form-xobject-text-not-descended` states the policy; \
             this states what it cost here."
        ),
    )
}

/// Marked-content ids opened inside form XObjects on THIS document, which bind nothing
/// (`docs/30-FORM-XOBJECTS-SCOPE.md` §7).
pub fn form_xobject_mcids_not_bound(sequences: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::FORM_XOBJECT_MCIDS_NOT_BOUND,
        format!(
            "{sequences} marked-content sequence(s) opened inside a form XObject carry an \
             `/MCID`. Such an id indexes the form's own `/StructParents` (PDF 32000-1 §14.7.4), \
             which this profile does not open, so the runs inside carry no marked-content id and \
             no role path: read as the page's id, it would bind the form's text to whatever \
             element the page's id names. Those runs are present and complete, with exact \
             origins; only their structural address is missing."
        ),
    )
}

/// The same gap as [`form_xobjects_not_descended`], stated on the page it cost (review 2026-09-26).
/// Without the page, a page whose only drawing is an undescended form reads `processed` with
/// no runs, and `page_binding_status` called a negative search over it a real observation.
///
/// Since decision #193 the count is the page's `lost` too, so the projections carry it as
/// `source_losses`.
pub fn form_xobjects_not_descended_on_page(page: u32, count: u32) -> Limitation {
    Limitation {
        lost: Some(count),
        ..Limitation::page(
            page,
            ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED,
            format!(
                "{count} XObject(s) drawn on this page with `Do` were NOT entered, so any text \
                 they draw is absent from this page's runs. A short or empty run list on this \
                 page is a declared gap, not a sparse page."
            ),
        )
    }
}

/// A scanned page the OCR profile's recognizer did not read, and why (v3, `docs/35-OCR-SCOPE.md`
/// §7): never dropped in silence, because a page with no runs would otherwise read as blank. Read
/// without `--ocr`, the reason is `ocr-not-requested` (decision #132).
///
/// `images` is the page's `lost` (decision #193): the images it draws, inline ones included, and
/// any `Do` this reader could not resolve, none of them read. The projections carry it as
/// `source_losses`. The reason stays the first code in backticks of the detail, where the CLI's
/// hint reads it.
pub fn scanned_page_not_recognized(page: u32, reason: &str, images: u32) -> Limitation {
    Limitation {
        lost: Some(images),
        ..Limitation::page(
            page,
            ethos_parser_core::codes::SCANNED_PAGE_NOT_RECOGNIZED,
            format!(
                "This page showed no text, or a few words over images that paint much of it \
                 (decision #161), and placed an image, and was NOT read by the recognizer: \
                 `{reason}`. The image's text, if it has any, is absent from this artifact. A run \
                 list empty or short on this page is a declared gap, not a blank page."
            ),
        )
    }
}

/// Recognized words not written because no viewer shows where they lie (v3).
pub fn recognized_words_outside_visible_box(words: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::RECOGNIZED_WORDS_OUTSIDE_VISIBLE_BOX,
        format!(
            "{words} word(s) the recognizer read lie outside their page's visible box, where an \
             image runs past the crop, and were NOT written: text a viewer does not show is not \
             the page's."
        ),
    )
}

/// The pages whose lines cost more to compare than one page is given (decision #215).
pub fn line_chart_rule_stopped(pages: &[u32]) -> Limitation {
    let listed: Vec<String> = pages.iter().map(u32::to_string).collect();
    Limitation::document(
        ethos_parser_core::codes::LINE_CHART_RULE_STOPPED,
        format!(
            "On {} page(s) the line-chart rule (`{}`) STOPPED and read no table: {}. Each line a \
             page draws is compared with the lines near it, so that one drawn twice is read once, \
             and there that had already cost what one page is given. The text of these pages is \
             read as it is on any other, and so are the tables the other rules find. Whether a \
             line chart on them prints its values is not known.",
            listed.len(),
            ethos_parser_core::TABLE_DETECTION_LINES_V1,
            listed.join(", ")
        ),
    )
}

/// Recognized words not written because a drawn run lies where they would (decision #161).
pub fn recognized_words_under_drawn_text(words: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::RECOGNIZED_WORDS_UNDER_DRAWN_TEXT,
        format!(
            "{words} word(s) the recognizer read on a page that also shows drawn text lie where a \
             drawn run's box lies, or have no box to tell them from one, and were NOT written: \
             the drawn text is the page's, and a recognized word is never merged into it."
        ),
    )
}

/// An image file's page is its pixel grid (v3, `docs/35-OCR-SCOPE.md` §4).
pub fn image_resolution_not_read() -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::IMAGE_RESOLUTION_NOT_READ,
        "This document is an image file, read as one page that is its own pixel grid, one pixel \
         to one point: every length on it is in pixels. The resolution the file may declare is \
         not read, so the page's size is not the size the image was scanned or printed at."
            .to_string(),
    )
}

/// What the OCR profile's recognized runs do not carry (v3, `docs/35-OCR-SCOPE.md` §7), declared
/// on every artifact made under it.
pub fn recognized_text_limitations() -> Vec<Limitation> {
    vec![
        Limitation::profile(
            ethos_parser_core::codes::RECOGNIZED_TEXT_ORIENTATION_NOT_CORRECTED,
            "A scanned image is stood upright as its page shows it, then turned a quarter or a \
             half where an orientation model reads the whole page so in every view. Text turned \
             against the rest of its page — a sideways table header, an upside-down stamp — is \
             read as it stands, which is usually not at all; so is a turned page the model does \
             not read so in every view; and a body turned under an upright header is turned \
             whole, its header then read sideways.",
        ),
        Limitation::profile(
            ethos_parser_core::codes::RECOGNIZED_TEXT_HAS_NO_FONT,
            "A recognized run has no font: its `font_id` is empty and its `font_size` is its \
             line's height, as a text layer written by a recognizer states it. So no recognized \
             run is bold or italic, and a rule that reads a font reads none on a recognized page.",
        ),
    ]
}

/// The catalog declares no outline (`docs/29-OUTLINES-SCOPE.md`).
///
/// On `untagged_structure_tree_absent`'s precedent, and it is the same distinction: **a statement
/// about THIS DOCUMENT**, not about the profile. `capabilities.outlines` says the reader looks;
/// this says it looked here and the catalog named nothing. Without it an empty `outlines` array
/// cannot tell those two apart.
pub fn outline_absent() -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::OUTLINE_ABSENT,
        "This document's catalog declares no `/Outlines`, so the `outlines` array is empty \
         because the document has no outline — not because this reader did not look. \
         `capabilities.outlines` carries the other half of that distinction. Nothing is \
         inferred to fill the gap: an outline is a hierarchy an author writes down, and a \
         document that writes none has none."
            .to_string(),
    )
}

/// Outline titles holding a byte this engine will not decode.
pub fn outline_title_undecodable(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::OUTLINE_TITLE_UNDECODABLE,
        format!(
            "{count} outline entry title(s) hold a byte this engine will not decode, so those \
             entries carry NO title while keeping their depth, their object id and their page. \
             A PDF text string is UTF-16BE or UTF-8 behind a byte-order mark and PDFDocEncoding \
             otherwise (§7.9.2.2). This engine reads PDFDocEncoding through a table qpdf, pdf.js \
             and Ghostscript agree on, and will not guess where they part — `0x1B`, `0x7F`, \
             `0x9F` and `0xAD` — nor read a control character or a malformed UTF-16 or UTF-8 \
             string into a title. Absent and counted is the honest answer."
        ),
    )
}

/// Outline destinations that named no page of this document.
pub fn outline_destination_unresolved(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::OUTLINE_DESTINATION_UNRESOLVED,
        format!(
            "{count} outline entry destination(s) named no page of this document, so those \
             entries carry NO page while keeping their title and their depth. The entry is \
             emitted either way: dropping it would lose a declaration the author made, and \
             guessing a page would invent one. A destination may be explicit, a name or string \
             through `/Names`→`/Dests`, or a `/GoTo` action — all three are resolved. One that \
             is none of those, or whose first array element is an integer, is a REMOTE \
             destination naming a page in another file, which is not this document's to report."
        ),
    )
}

/// Right-to-left text left in the order the page drew it (`OPEN-WORK.md` §4, 2026-09-23; since
/// decision #54, only what the right-to-left rule did not read).
///
/// The count is runs, not scalars, because the run is the unit a citation quotes.
///
/// **What the test actually checks is blocks, and the wording says so.** A scalar counts when it
/// lies in `U+0590`–`U+08FF` (Hebrew through Arabic Extended-A), `U+FB1D`–`U+FDFF` (Hebrew and
/// Arabic presentation forms A), `U+FE70`–`U+FEFF` (Arabic presentation forms B), or the two
/// astral ranges Unicode reserves for right-to-left scripts, `U+10800`–`U+10FFF` and
/// `U+1E800`–`U+1EFFF`. That is a
/// *block* test, not Unicode's `Bidi_Class`, which the right-to-left rule reads — so it also
/// catches a few scalars in those blocks that are not themselves right-to-left, an Arabic-Indic
/// digit among them. Over-declaring a limitation is the safe direction and the claim is written to
/// be true of what it measures.
pub fn right_to_left_not_reordered(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::RIGHT_TO_LEFT_NOT_REORDERED,
        format!(
            "{count} run(s) on this document hold scalars from a right-to-left block — Hebrew, \
             Arabic, Syriac, Thaana, NKo and the Arabic presentation forms — and carry no \
             `reading`: their text is in the order the PAGE DREW IT and nothing beside it gives \
             another. The profile's `right_to_left_rule` reads a line whose right-to-left letters \
             outnumber its left-to-right ones right to left, and these runs sit on lines it did \
             not read: a line mostly left to right, a line where a run's glyphs would not be read \
             together, or one holding a run of several right-to-left glyphs whose pen states no \
             direction. A producer whose layout engine has already resolved bidi emits the glyphs \
             left to right as they sit on the page, so such a run's text may be the logical word \
             REVERSED, with `char_codes` carrying the page's order beside it: **a quote copied out \
             of a viewer matches this text, and a quote typed in logical order may not.** The test \
             is a block test, not Unicode's `Bidi_Class`."
        ),
    )
}

/// Text runs holding `U+FFFD` a font of the document maps a code to (review 2026-09-26).
///
/// The count is runs, as [`right_to_left_not_reordered`]'s is, because the run is the unit a
/// citation quotes.
pub fn replacement_character_in_text(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::REPLACEMENT_CHARACTER_IN_TEXT,
        format!(
            "{count} text run(s) hold `U+FFFD` REPLACEMENT CHARACTER because a font of this \
             document maps a code to it, as a `/ToUnicode` CMap does when it names `<FFFD>` as a \
             destination. That is the document's own statement and is read as written; the glyph \
             it stands for is named nowhere this reader looks. This engine never puts `U+FFFD` in \
             a run itself: a run holding a code no mapping names is omitted and counted under \
             `broken-font-encoding` instead, so a `U+FFFD` in this artifact's runs is always the \
             document's."
        ),
    )
}

/// Text runs holding a control character that is not white space (decision #192): a fact about
/// the text, counted as [`replacement_character_in_text`] counts, and no judgement of it.
pub fn control_character_in_text(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::CONTROL_CHARACTER_IN_TEXT,
        format!(
            "{count} text run(s) hold a CONTROL CHARACTER that is not white space: a value in \
             `U+0000`–`U+001F` or `U+007F`–`U+009F` other than tab, line feed, vertical tab, form \
             feed, carriage return and next line. Each is kept as read: as a font of this document \
             maps a code to it, or, in a recognized run, as the recognizer read it. A control \
             character has no visible form, so what the glyph shows is named nowhere this reader \
             looks."
        ),
    )
}

/// Text runs holding a private-use character (decision #192), counted as
/// [`control_character_in_text`] is.
pub fn private_use_character_in_text(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::PRIVATE_USE_CHARACTER_IN_TEXT,
        format!(
            "{count} text run(s) hold a PRIVATE-USE character: a value in `U+E000`–`U+F8FF` or in \
             planes 15 and 16. Each is kept as read: as a font of this document maps a code to it, \
             or, in a recognized run, as the recognizer read it. Unicode gives such a value no \
             meaning: what it stands for is agreed privately, by the font that draws it, and no \
             other reader of this text is told."
        ),
    )
}

/// `/ActualText`, `/Alt` and `/E`, counted and not read (review 2026-09-26).
pub fn actual_text_not_read(sequences: u32, elements: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::ACTUAL_TEXT_NOT_READ,
        format!(
            "{sequences} marked-content sequence(s) and {elements} structure element(s) on this \
             document carry `/ActualText`, `/Alt` or `/E` — the document's own replacement text, \
             alternate description or abbreviation expansion for what they mark (PDF 32000-1 \
             §14.9.3–§14.9.5). None of it is read. A run's text is the glyphs the page draws, so \
             a quote copied from a viewer that gives `/ActualText` instead may not match it, and \
             a figure's `/Alt` description is not in this artifact. A property list given by \
             name is not resolved, so is not counted here: `mcid-property-list-by-name` counts \
             those."
        ),
    )
}

/// Inline images were drawn and are not nodes (v1-S6).
pub fn inline_images_not_emitted(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::INLINE_IMAGES_NOT_EMITTED,
        format!(
            "{count} inline image(s) (`BI` … `ID` … `EI`) were drawn on this document and are NOT \
             emitted as image nodes. An inline image carries its samples in the content stream \
             itself, so it has no object number to address it by and no independent stream to \
             digest — the two things an image node IS. Counted rather than skipped, because \
             without this an artifact showing no image nodes could not be told apart from a \
             document that draws no images. The pixels were never read and no filter was run."
        ),
    )
}

/// A `Do` named an XObject this profile could not resolve (v1-S6).
pub fn xobject_name_unresolved(count: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::XOBJECT_NAME_UNRESOLVED,
        format!(
            "{count} `Do` operator(s) named an XObject this profile could not resolve — a name \
             absent from the page's `/Resources /XObject`, a resource embedded directly rather \
             than by reference, an image that did not load as a stream, or an operand that is not \
             a name. The page drew something; this reader cannot say what, so it emits no node \
             for it and counts it here instead. \
             **Not a refusal**: the operator is known, the document is malformed only in this \
             bounded way, and rejecting the whole file over it would turn documents that read \
             today into failures. Not a silent skip either — that is what this count is for."
        ),
    )
}

/// A composite font's code width came from its `/ToUnicode` codespace (v1-S6.1).
///
/// **The declared interim v1-S6.1 chose over silence.** PDF 32000-1 §9.7.5 gives a Type0 font's
/// code width to the CMap named by its `/Encoding`, and nothing in this profile parses those. The
/// width is taken from the font's `/ToUnicode` codespace instead — which agrees with `Identity-H`,
/// what real documents overwhelmingly use, and is unverified for anything else.
///
/// Declared rather than left to be found, because being found is exactly what went wrong the first
/// time: the simple-font half of this same decision was wrong for six slices and no artifact said
/// anything about how a code width was arrived at.
pub fn composite_font_codes_from_tounicode(fonts: u32) -> Limitation {
    Limitation::document(
        ethos_parser_core::codes::COMPOSITE_FONT_CODES_FROM_TOUNICODE,
        format!(
            "{fonts} composite (`/Type0`) font(s) on this document had their character-code WIDTH \
             taken from the `/ToUnicode` CMap's codespace, because this profile does not parse the \
             `/Encoding` CMap that PDF 32000-1 §9.7.5 makes authoritative for it. For `Identity-H` \
             — which is what real documents overwhelmingly use — the two agree, and the codes are \
             right. For a predefined CJK CMap or a mixed-width embedded one they may not, and this \
             profile cannot tell which case it is in. Simple fonts are unaffected: their codes are \
             one byte by the specification and are split that way regardless of what any CMap \
             says. Nothing here is guessed at silently — that is what this declaration is for."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethos_parser_core::LimitationScope;

    /// Every code this module emits, in one place, so a rename is a visible event.
    const PDF_CODES: [&str; 15] = [
        TRAILING_BYTES_TRIMMED,
        CLASSIFY_SAMPLE_BOUND,
        BACKEND_XREF_STRICT_20_BYTE,
        PREDEFINED_CMAPS_NOT_VENDORED,
        FORM_XOBJECT_TEXT_NOT_DESCENDED,
        FONT_WIDTHS_ABSENT,
        SYMBOLIC_FONT_BUILTIN_ENCODING_ASSUMED,
        // Two this module declares that the list did not carry. `every_code_is_stable_kebab_case`
        // said *every code* over five of the seven `pub const` spellings in this file, and the
        // two it omitted are wire spellings a caller matches on exactly like the other five.
        XREF_ENTRY_PADDED,
        // Decision #183's, the thirteenth.
        CONTENT_STREAM_CHECK_FAILED_SHORT,
        BROKEN_FONT_ENCODING,
        UNMAPPED_CODES_READ_FROM_FONT,
        ENCRYPTED_EMPTY_USER_PASSWORD,
        CLASSIFY_READS_NO_STRUCTURE_TREE,
        // Derived rather than declared: `undetected_reason_code` builds these from a reason name,
        // and `the_undetected_reason_codes_are_pinned` below pins both spellings.
        "garbled-reason-not-detected",
        "multi-column-reason-not-detected",
    ];

    #[test]
    fn every_code_is_stable_kebab_case() {
        // **Derived first, so the name can say *every*.** `PDF_CODES` is a hand-list, and a
        // hand-list is exactly as complete as whoever last edited it remembered to be: it
        // carried five of this module's seven `pub const` spellings, and `xref-entry-padded`
        // and `broken-font-encoding` were checked by nothing. Reading them back out of the
        // source is what makes the eighth const someone adds a decision rather than an omission.
        let this_file = include_str!("limitations.rs");
        let declared: Vec<&str> = this_file
            .lines()
            .filter_map(|l| l.strip_prefix("pub const "))
            .filter_map(|l| l.split_once(": &str = \""))
            .filter_map(|(_, v)| v.split_once('"'))
            .map(|(v, _)| v)
            .collect();
        assert_eq!(
            declared.len(),
            13,
            "this module declares {} `pub const` code(s): {declared:?}. Thirteen is the number at \
             decision #183, which added `content-stream-check-failed-short` beside \
             `trailing-bytes-trimmed` — the backend-boundary family, where a fact about what \
             `lopdf` did with this document's bytes belongs; twelve was the number at decision \
             #177, which added `trailing-bytes-trimmed` for the second bounded repair, and eleven \
             at decision #43, which added `unmapped-codes-read-from-font`. A new one belongs in \
             `PDF_CODES` too.",
            declared.len()
        );
        for code in &declared {
            assert!(
                PDF_CODES.contains(code),
                "`{code}` is declared here and absent from `PDF_CODES`, so nothing checks its \
                 spelling — which is the whole job of this test"
            );
        }

        for code in PDF_CODES {
            assert!(
                !code.is_empty()
                    && code
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "`{code}` is not a stable kebab-case code callers can match on"
            );
        }
    }

    /// The derived undetected-reason codes are pinned, because they are wire spellings.
    #[test]
    fn the_undetected_reason_codes_are_pinned() {
        assert_eq!(
            undetected_reason_code("garbled"),
            "garbled-reason-not-detected"
        );
        assert_eq!(
            undetected_reason_code("multi-column"),
            "multi-column-reason-not-detected"
        );
    }

    /// `not_detected` absorbed, entry for entry — nothing M2 declared was dropped in the move.
    #[test]
    fn every_not_detected_entry_became_a_limitation() {
        let declared = classify_limitations(8);
        for (reason, why) in NOT_DETECTED {
            let code = undetected_reason_code(reason);
            let l = declared
                .iter()
                .find(|l| l.code == code)
                .unwrap_or_else(|| panic!("`{reason}` lost its declaration in the M4 migration"));
            assert!(
                l.detail.contains(why),
                "the reason M2 gave for `{reason}` must survive verbatim, not be paraphrased"
            );
            assert_eq!(l.scope, LimitationScope::Profile);
        }
    }

    #[test]
    fn every_limitation_carries_a_real_reason() {
        let mut all = classify_limitations(8);
        all.extend(extract_limitations());
        all.push(font_widths_absent("no /Widths array"));
        all.push(resource_limit_pages(1, 2));
        all.push(line_chart_rule_stopped(&[1, 2]));
        for l in &all {
            assert!(
                l.detail.len() > 60,
                "`{}` needs a real reason, not a placeholder: {}",
                l.code,
                l.detail
            );
        }
    }

    /// The xref limitation is declared even on a document that opened cleanly.
    #[test]
    fn the_backend_refusal_is_declared_on_every_artifact() {
        for set in [classify_limitations(8), extract_limitations()] {
            let l = set
                .iter()
                .find(|l| l.code == BACKEND_XREF_STRICT_20_BYTE)
                .expect("the backend's refusal rate is a property of every run under it");
            assert_eq!(l.scope, LimitationScope::Profile);
            assert!(
                l.detail.contains("exits 2"),
                "a caller must be told the failure mode, not just that one exists"
            );
        }
    }

    #[test]
    fn the_sample_bound_limitation_names_the_configured_count() {
        let l = classify_limitations(3)
            .into_iter()
            .find(|l| l.code == CLASSIFY_SAMPLE_BOUND)
            .expect("declared");
        assert!(l.detail.contains("at most 3 page(s)"), "{}", l.detail);
    }

    /// The refusal names the rule the profile says ran, not the one it replaced.
    ///
    /// It named `ruled-rects-v3` through two bumps of the rule, `-v4` and `-v5`, because the
    /// constant was spelled here a second time and nothing compared the two.
    #[test]
    fn the_ruled_refusal_names_the_profile_rule() {
        let l = ruled_candidate_refused(&[(
            1,
            crate::tables::RuledRefusal::LatticeTooLarge { faces: 5000 },
        )]);
        let ruled = ethos_parser_core::Profile::default().table_detection.ruled;
        assert!(l.detail.contains(&format!("`{ruled}`")), "{}", l.detail);
    }
}
