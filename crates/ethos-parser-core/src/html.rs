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

//! Safe HTML: the second projection, under the same four laws (v1.1-S4).
//!
//! # Why this is a slice and not a stylesheet
//!
//! `ethos.html.v1` would not be worth a second artifact if it were `ethos.markdown.v1` with angle
//! brackets. It is worth one for exactly one reason: **GFM cannot say `rowspan`, and HTML can.**
//!
//! v1.1-S2 had to expand every merged cell into the slots it covered and count what that cost —
//! [`crate::markdown::GFM_SPAN_SLOTS_UNREPRESENTABLE`], because a table that reads as
//! `| North | merged span |  |` has silently become a different table. Here the origin cell comes
//! out as one `<td colspan="2">` and the slot it covers produces **nothing**, which is what the
//! document actually drew.
//!
//! It also never invents a header from what a cell says. GFM's delimiter row makes row 0 a header
//! on every renderer there is, whatever the document said; HTML has no such requirement, so **a
//! cell is a `<td>`** — except where a table's own spans say a header is there (decision #99): a
//! cell spanning columns, divided by the row under it into cells that span no rows, heads a column
//! group, and those two rows are written `<th>` in a `<thead>`; and where the record flags a cell a
//! header (decision #167) — a tagged `/TH`, a DOCX header row, a row a geometric rule read as its
//! table's header — that cell is a `<th>`, and the leading rows of such cells over a row of the
//! table are a `<thead>` (decision #169). No `<th>` is written anywhere else.
//!
//! # Which erasures this artifact declares, and which two it does not
//!
//! The test is not "is the code named `gfm-*`" — it is **does this projection commit that
//! erasure**. Only two of the six are GFM's alone:
//!
//! | code | here | why |
//! | --- | --- | --- |
//! | `gfm-row-zero-separator-v1` | **dropped** | GFM's delimiter row asserts a header on every renderer; HTML asserts one only where a table's own spans head a column group (decision #99) or the record flags its cells (decision #169) |
//! | `gfm-span-slots-unrepresentable-v1` | **recomputed** | GFM pays a slot for every merge; `<td rowspan>` pays nothing — unless the grid could not hold the span, and then it is counted |
//! | `gfm-cell-not-placed-v1` | **kept** | a cell outside the declared grid has nowhere to print in either projection |
//! | `gfm-cell-run-claimed-twice-v1` | **kept** | a run two cells claim is kept by the first in both, or one node's characters would be counted twice |
//! | `gfm-table-not-projected-v1` | **kept** | a table with zero rows or columns has no grid to draw in either |
//! | `gfm-list-item-run-joins-v1` | **kept** | two sibling `/LI`s have identical role paths, so nothing in the representation separates "the rest of this item" from "the next item", and both projections must guess |
//!
//! The three kept table codes describe faults in the **record**, not limits of GFM, so dropping
//! them here would be an artifact quietly committing an erasure its sibling discloses. The list
//! join is the same: HTML guesses the way Markdown does, because two artifacts of one document
//! that disagreed about how many list items it has would both be wrong to cite.
//!
//! The `gfm-` prefix on all six is therefore **historical rather than descriptive** — the codes
//! carry the name of the slice that first met them. Renaming them would change what
//! `ethos.markdown.v1` says under a `markdown_rule` this slice deliberately does not move, and a
//! rule id that stayed put while its output changed is the one dishonesty a version id exists to
//! prevent.
//!
//! **The table above is the six-code table it was written as, and the set has grown past it.**
//! Left as found rather than extended, for the reason the `mcid-` and `baseline-` codes were left
//! out of it: its `here` column can only answer *dropped* or *recomputed*, and a code this
//! projection commits at the same count as its sibling has no row to be. The standing rule is the
//! sentence the table opens with — **does this projection commit that erasure** — and under it
//! everything not listed above is kept unchanged. That is `mcid-run-joins-v1`, the two
//! `baseline-run-joins-*`, and, since v2.4, `heading-level-unresolved-v1` and
//! `heading-level-unrepresentable-v1`: a block the document declared a heading comes out `<p>`
//! here exactly as it comes out body text there, so the two artifacts owe the same number.
//!
//! # The four laws are the same four laws
//!
//! 1. **Never one without the other.** [`HtmlArtifact`] holds `html` and `anchor_map` together,
//!    and there is no `--html-only` on the CLI.
//! 2. **The map total-tiles the bytes.** The same [`crate::AnchorMap::new`] runs, over the HTML.
//! 3. **Two segment kinds for the engine's bytes.** Every tag, attribute, and newline this file
//!    writes is `syntax`. Only node text is `source`; a drafting model's text, where the record
//!    holds it, is `proposed` (decision #147).
//! 4. **Coverage is a census.** The same [`crate::markdown::census`] closes it, so the two
//!    artifacts cannot disagree about how many CHARACTERS a document contains, nor about which
//!    are dropped and why. Their `structural_erasures` do differ, and that difference is the
//!    point — see the table below.
//!
//! # What is reused rather than rewritten
//!
//! Everything that decides *what* to emit: [`crate::markdown::normalize`], `heading_level`,
//! `list_role_at`, `dropped_code`, `hyphen_tail` and `plan_tables`. A second copy of the hyphen
//! predicate would be a second rule that could drift from the first, and only one of them would
//! have the corpus test that found `nonescr`.
//!
//! **Two things here are more than spelling, and both are consequences of using the span rather
//! than expanding it.** [`ListState`] carries nesting state a Markdown line never needs, and the
//! span-resolution pass in [`plan_tables`] has to clamp a merge that collides with another
//! origin — GFM expands every merge, so it never had to resolve the collision at all.
//!
//! # A fragment, deliberately
//!
//! There is no `<html>`, `<head>` or `<body>` wrapper, and no `<!doctype>`. Those are bytes no
//! document drew, they are the consumer's framing rather than this engine's, and a projection
//! whose whole point is that every byte is accounted for should not open with four of them it was
//! not asked for. Embedding the fragment is one concatenation; unwrapping a document is a parse.

use serde::{Deserialize, Serialize};

use crate::markdown::{
    census, dropped_code, heading_level, hyphen_tail, list_role_at, normalize, plan_tables,
    AnchorMap, Coverage, Emit, FontMeasure, ProjectionOptions, SlotRole, TablePlan,
    GFM_ROW_ZERO_SEPARATOR, GFM_SPAN_SLOTS_UNREPRESENTABLE, HYPHENATION_REJOIN_DROPPED,
};
use crate::{sha256_hex_bytes, ArtifactIdentity, DocumentRepresentation, EngineError, Sha256Hex};

/// The artifact type this module emits.
pub const HTML_ARTIFACT_TYPE: &str = "ethos.html.v1";

/// Semantic version of the artifact *shape*, independent of the parser build.
///
/// `1.1.0` at decision #189: the artifact gained `source_losses`, always written.
pub const HTML_SCHEMA_VERSION: &str = "1.1.0";

/// The projection rule v1.1-S4 ships.
///
/// A versioned id for the reason every rule here has one: it decides what comes out. It is
/// **separate from `markdown_rule`** and moves independently — a change to how a `<td>` is spelled
/// is not a change to how a GFM row is, and an artifact whose profile could not tell the two apart
/// would claim a comparability it lacks.
///
/// # Why this is `-v2` when `-v1` was never released
///
/// `html-blocks-v1` existed for one commit and got two tables wrong: a span colliding with another
/// cell's origin widened the row past the grid, and a list whose tree skipped a depth came out
/// unbalanced. The repair changed what a document projects to.
///
/// Nothing was ever published under `-v1` — it was never tagged or pushed — so no consumer holds
/// such an artifact. The id moves anyway, because the alternative is two builds in this
/// repository's own history producing different bytes under one id, and *that* is the state a rule
/// id exists to make impossible. A version that is cheap to move is exactly the one worth moving.
/// `-v3` at v2.2-S0: `heading_level` gained its second source, so an EPUB whose XHTML declares
/// `<h1>` now projects `<h1>` where `-v2` projected `<p>`. Both projection ids move together here
/// and that is not a contradiction of them being separate — separate means they *can* move
/// independently, and this change went through `heading_level`, which both of them call.
/// `-v8` at decision #29's S2: a line the reader read as a heading from the type the page draws
/// projects as `<h1>` where `-v7` projected `<p>`. Both ids move together a fourth time, for the
/// reason `-v3` gives: the change went through `heading_level`, which both projections call.
/// `-v5` at v2.2-S5: two runs the document declared nothing about, drawn as the next ink along
/// one baseline, now project into one `<p>` where `-v4` projected two. Both ids move together
/// again, for the same reason as last time — the clauses live in `crate::markdown` and this
/// projection calls them.
/// `-v10`: the ODF heading source `crate::markdown::MARKDOWN_RULE_BLOCKS_V17` documents — an ODT
/// or ODP `<text:h>` now projects as `<h1>`..`<h6>` at the level it declared, where before it
/// projected `<p>`. Both ids move together for the reason `-v3` gives: the change went through
/// `heading_level`, which both projections call. A level past six projects `<p>`, because
/// `<h300>` is not an element. **The same id also carries the erasure declaration**, folded for
/// the reason `crate::markdown::MARKDOWN_RULE_BLOCKS_V17` gives: a declared heading that comes out
/// `<p>` is counted, at the same value its sibling counts, because both projections commit the
/// same flattening. Not one character of the HTML changes; the census does.
///
/// `-v9`: the block-join repair `crate::markdown::MARKDOWN_RULE_BLOCKS_V17` documents. Both ids
/// move together because both projections call `ink_sequenced`.
///
/// `-v11` at 0.63.0: U+0000 is not written, by the writer the Markdown projection shares and under
/// the same count (review 2026-09-26); an HTML parser drops it from text and reads `&#0;` as
/// U+FFFD. See `crate::markdown::MARKDOWN_RULE_BLOCKS_V17`, whose decision #38 folds — emphasis,
/// heading levels, a layout unit's lines as one element — decision #40's `<sup>` and `<sub>`, and
/// decision #65's label lines in one `<p>` and heading number joined to its title, decision #68's
/// runs of one unit on one line joined across the gap between them, decision #81's bold line its
/// column wrapped joined to the one above it, decision #83's mark set right after a bold run inside
/// its `<strong>`, decision #84's runs of one block element as one `<p>` across the marked-content
/// sequences they cite, decision #85's tagged bold line read on to the one above, decision #94's
/// tagged heading line read on to the one above it, decision #98's section number set beside its
/// title in a size of its own, and decision #99's header — a column group's head and the row that
/// divides it as `<th>` in a `<thead>`, the one header this projection wrote until decision #169
/// — this id carries too.
///
/// `-v13`: decision #109's plain body lines of one layout unit as one `<p>`, keeping their line
/// breaks, decision #110's run painted over a copy of itself written once, and decision #111's run
/// with no reach going on along its line from a space it ends with. Both ids move
/// together, for the reason `-v5` gives.
///
/// `-v14`: decision #126's tagged element's next line on a line of its own inside its `<p>`, with
/// the same exceptions and the same spans closed at the line's end, as
/// `crate::markdown::MARKDOWN_RULE_BLOCKS_V17` documents. Both ids move together, for the reason
/// `-v5` gives. And decision #128's, folded in: two list bodies the file numbers are two `<li>`s,
/// and one body's join counts as the element's, as in Markdown. And decision #130's: a DOCX
/// paragraph's runs are one `<p>`, keeping the tabs and line breaks it holds, as in Markdown. And
/// decision #131's: a raised or lowered mark stays on its line, as in Markdown. And decision
/// #136's: a DOCX heading, list item and table as the file declares them, and a layout table as
/// its blocks, as in Markdown. And decision #142's: a table the next page goes on with is one
/// `<table>`, as in Markdown, and decision #151's: the header row the next page repeats is left
/// out of it, counted, as in Markdown. And decision #169's: a cell the record flags a header
/// (decision #167) is a `<th>`, and the leading rows of such cells over a row of the table a
/// `<thead>` ([`header_rows`]).
pub const HTML_RULE_BLOCKS_V17: &str = "html-blocks-v17";

/// [`HTML_RULE_BLOCKS_V17`] with decision #200's change: a raised or lowered mark stays on its
/// line inside an inferred heading too, as in Markdown. Both ids move together, for the reason
/// `-v5` gives — the two projections call one `script_continues`, so a change to it is a change to
/// both.
pub const HTML_RULE_BLOCKS_V18: &str = "html-blocks-v18";

/// [`HTML_RULE_BLOCKS_V18`] with decision #202's change: a tagged list item is read through a
/// `/Link` too, as in Markdown. Both ids move together, for the reason `-v5` gives — the two
/// projections call one `crate::markdown::list_role`, so a change to it is a change to both.
pub const HTML_RULE_BLOCKS_V19: &str = "html-blocks-v19";

/// [`HTML_RULE_BLOCKS_V19`] **with text drawn with no part of it on its page left out, and a box
/// the page's edge merely cuts kept**, as
/// [`crate::markdown::MARKDOWN_RULE_BLOCKS_V21`] leaves it out and for its reasons. The two
/// projections answer the same question about the same page and must not disagree. Decision
/// #206's count is folded in, as in Markdown.
pub const HTML_RULE_BLOCKS_V21: &str = "html-blocks-v21";

// -------------------------------------------------------------------------------------------
// The artifact
// -------------------------------------------------------------------------------------------

/// HTML and the map that makes it citable — **one artifact, both halves**.
///
/// Deliberately parallel to [`crate::MarkdownArtifact`], field for field, with `markdown` renamed
/// to `html`. A consumer that learned one shape already knows this one, and the `artifact_type`
/// tells the two apart without inspecting the string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HtmlArtifact {
    /// `artifact_type`, `schema_version`, `parser_version`, `profile_sha256`.
    #[serde(flatten, deserialize_with = "pinned_identity")]
    pub identity: ArtifactIdentity,
    /// Digest of the original source bytes, carried through from the representation.
    pub source_sha256: Sha256Hex,
    /// Digest of the representation this is a projection of.
    pub representation_sha256: Sha256Hex,
    /// Which projection rule produced this.
    pub html_rule: String,
    /// The HTML. Never emitted without [`Self::anchor_map`].
    pub html: String,
    /// The map from `html` bytes back to representation nodes.
    pub anchor_map: AnchorMap,
    /// The census of what reached the HTML and what did not.
    pub coverage: Coverage,
    /// What the source lost before the record, as [`crate::MarkdownArtifact::source_losses`].
    pub source_losses: Vec<crate::SourceLoss>,
    /// What of a drafting model's blocks this artifact writes and leaves out, page by page, as
    /// [`crate::MarkdownArtifact::proposed`] (decision #147).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<crate::proposed::ProposedCensus>,
}

impl HtmlArtifact {
    /// The canonical bytes this artifact serializes to.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the artifact will not canonicalize.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, EngineError> {
        crate::c14n::canonical_bytes_of(self).map_err(|e| EngineError::Malformed {
            what: "html artifact".into(),
            detail: e.to_string(),
        })
    }

    /// Re-check both laws on an artifact that came from bytes.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the map does not tile or the census does not balance.
    pub fn validate(&self) -> Result<(), EngineError> {
        AnchorMap::check(&self.anchor_map.segments, &self.html)?;
        if !self.coverage.balances() {
            return Err(EngineError::Malformed {
                what: "html coverage".into(),
                detail: format!(
                    "{} emitted + {} dropped != {} in representation",
                    self.coverage.source_chars_emitted,
                    self.coverage.source_chars_dropped,
                    self.coverage.source_chars_in_representation
                ),
            });
        }
        Ok(())
    }
}

/// [`HtmlArtifact::identity`], read only as this module's type at this module's version.
fn pinned_identity<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ArtifactIdentity, D::Error> {
    ArtifactIdentity::deserialize_pinned(d, HTML_ARTIFACT_TYPE, &[HTML_SCHEMA_VERSION])
}

// -------------------------------------------------------------------------------------------
// Escaping
// -------------------------------------------------------------------------------------------

/// The three characters HTML reads as structure, replaced by their entities.
///
/// `&` first, or the ampersands this function itself introduces would be escaped again.
///
/// # The whole entity is `source`, and that is not the markdown answer
///
/// GFM needs `a|b` written `a\|b`, and v1.1-S2 splits that: the backslash is `syntax` and the pipe
/// stays `source`, because the document really did draw a `|` and the exporter really did add a
/// `\` beside it. Each byte gets the honest label.
///
/// An entity is not an added byte beside a real one — it **replaces** the character. `&lt;`
/// contains no `<` at all, so there is no byte to call `source` and no byte to call the character
/// the page drew. Splitting it would mean labelling `&` as source text the document never wrote.
///
/// So the entity is emitted whole, as `source`, naming the node it came from, and
/// [`Emit::source_encoded`] is told it stands for one character rather than four. Inverting a
/// `source` segment on this artifact means HTML-unescaping it — a total, lossless transform, said
/// out loud here and in the schema, for the same reason [`normalize`] says it: a map that claimed
/// exact bytes and delivered encoded ones would be the subtlest lie available to this module.
pub(crate) fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Emit one node's normalized text as escaped `source`.
fn escaped_source(e: &mut Emit, text: &str, node: &str) {
    e.source_encoded(&escape(text), text.chars().count(), node);
}

// -------------------------------------------------------------------------------------------
// The projection
// -------------------------------------------------------------------------------------------

/// Where the emitter is inside a tagged list.
///
/// A Markdown list item is one line and needs no state; an HTML one is a `<li>` inside a `<ul>`
/// that has to be opened before it and closed after it, and a nested list lives **inside** the
/// open `<li>` of its parent. That is the one structural difference between the two projections,
/// and it is why this file has a walk of its own rather than a vocabulary passed to the other one.
#[derive(Default)]
struct ListState {
    /// One entry per open `<ul>`, innermost last: whether **that level** has an unclosed `<li>`.
    ///
    /// # A vector rather than a count and a flag
    ///
    /// The first version of this tracked `open: usize` and one `item_open: bool`, and assumed that
    /// closing an inner `<ul>` always lands back inside a parent `<li>`. That is false whenever a
    /// level was opened without an item under it, which happens as soon as the tree skips a depth
    /// — a run at `Document/L/L/LI/LBody` is depth 1 with no depth-0 item before it, and the tagged
    /// tree is free to say that. The result was `</li>` emitted for a level that never opened one:
    /// unbalanced HTML, from a representation the engine accepts.
    ///
    /// Per level, the question has an answer that is always right.
    levels: Vec<bool>,
}

impl ListState {
    /// Close nested lists until `levels.len() == down_to`, emitting the tags that requires.
    fn close_to(&mut self, e: &mut Emit, down_to: usize) {
        while self.levels.len() > down_to {
            if self.levels.pop() == Some(true) {
                e.syntax("</li>\n");
            }
            e.syntax("</ul>\n");
        }
    }

    /// Open the `<ul>`s needed to reach `depth`, then start an `<li>` in the innermost one.
    ///
    /// **A skipped depth opens a bare `<ul>` inside a `<ul>`.** That is not valid HTML5 — a `<ul>`
    /// may only contain `<li>` — and it is still the right answer here, because the alternative is
    /// to invent an `<li>` the document never declared so the output validates. This projection
    /// does not synthesize structure to look tidy; it does not synthesize a header row either. The
    /// output is balanced, every byte is `syntax`, and the nesting is exactly what the tree said.
    fn open_item(&mut self, e: &mut Emit, depth: usize) {
        self.close_to(e, depth + 1);
        while self.levels.len() < depth + 1 {
            // Opened INSIDE the parent's still-open `<li>` when there is one, which is what
            // nesting means.
            e.syntax("<ul>\n");
            self.levels.push(false);
        }
        if self.levels.last() == Some(&true) {
            e.syntax("</li>\n");
        }
        e.syntax("<li>");
        if let Some(last) = self.levels.last_mut() {
            *last = true;
        }
    }
}

/// Write the groups of a drafting model's blocks pending at this block boundary (decision #147),
/// any open list closed first, as a block of its own closes it in Markdown.
fn proposals(
    e: &mut Emit,
    list: &mut ListState,
    cursor: &mut Option<crate::proposed::Cursor<'_, '_>>,
) {
    let Some(cursor) = cursor else {
        return;
    };
    let groups = cursor.take();
    if !groups.is_empty() {
        list.close_to(e, 0);
    }
    for group in groups {
        cursor.html(e, group);
    }
}

/// Close the open block, if one is open. **The only place a closing tag is written** (v2.2-S1).
fn flush_block(e: &mut Emit, open: &mut Option<Option<u8>>) {
    match open.take() {
        Some(Some(l)) => e.syntax(&format!("</h{l}>\n")),
        Some(None) => e.syntax("</p>\n"),
        None => {}
    }
}

/// Project a representation into HTML plus its map.
///
/// # The rule, in full — `html-blocks-v17`
///
/// 1. **Text runs only**, with every other node kind dropped into the same named bucket the
///    Markdown projection uses. Page artifacts are **not** dropped (O21/O22), unless the caller
///    asks [`to_html_with`] to, as [`crate::to_markdown_with`] counts it (decision #134).
/// 2. **`<h1>`–`<h6>` when the structure tree says so**, or `<h1>` where the reader read a line as a
///    heading from its type (decision #29, `TextRunAttributes::inferred_heading`); `<p>` otherwise.
///    Inside a paragraph or a list item, `<strong>` and `<em>` where a run's font declares bold or
///    italic (decision #38), as the Markdown projection's rule 9 places `**` and `*`.
///    No font size is read here: the reader measured the type, and this reads its flag.
/// 3. **`<table>`** at the position of the first run one of its cells claims, with the merge
///    carried as `rowspan`/`colspan` and covered slots emitting nothing. A cell is a `<td>`, a
///    column group's head and the row dividing it `<th>` (decision #99), and so is a cell the
///    record flags a header (decision #169).
/// 4. **`<ul>`/`<li>`** for runs the tree places in an `/L`, nested from nested `/L`. The document
///    drew no bullet, so the marker here is a tag rather than a `- `; where it drew its own
///    `/Lbl`, that is source text inside the `<li>`. On request, a unit opening with a marker too,
///    as [`crate::to_markdown_with`] reads it (decision #138).
/// 5. **Every tag, attribute and newline is `syntax`.** There is no indentation — an indent is
///    bytes no document drew, and while the map would tile them honestly, they would be `syntax`
///    inside a quote a consumer is likely to lift.
/// 6. **Node text is normalized** by [`normalize`] and then entity-escaped.
/// 7. **A word broken across a line is closed up**, by the same [`hyphen_tail`] the Markdown
///    projection calls, and [`crate::markdown::lone_hyphen_tail`] where the line's hyphen is a run
///    of its own (decision #160). The joined word is readable here too, and citable on neither artifact.
/// 8. **U+0000 is not written**, by the same writer and under the same count as the Markdown
///    projection: an HTML parser drops it, and reads `&#0;` as U+FFFD. See
///    [`crate::markdown::NULL_CHARACTERS_NOT_PROJECTED`].
/// 9. **A run painted over a copy of itself is written once**, by the same
///    [`crate::markdown::overprinted_runs`] and under the same count as the Markdown projection.
///
/// # Errors
///
/// [`EngineError::Malformed`] if the map this builds does not tile its own output.
pub fn to_html(
    repr: &DocumentRepresentation,
    parser_version: &str,
    profile_sha256: &Sha256Hex,
    html_rule: &str,
) -> Result<HtmlArtifact, EngineError> {
    to_html_with(
        repr,
        parser_version,
        profile_sha256,
        html_rule,
        ProjectionOptions::default(),
    )
}

/// [`to_html`], leaving out what `options` asks to, counted as [`crate::to_markdown_with`] counts
/// it (decision #134); a record holding a drafting model's replies is projected as that function
/// projects it, each group in a `<blockquote class="ethos-proposed">` (decision #147).
///
/// # Errors
///
/// As [`to_html`].
pub fn to_html_with(
    repr: &DocumentRepresentation,
    parser_version: &str,
    profile_sha256: &Sha256Hex,
    html_rule: &str,
    options: ProjectionOptions,
) -> Result<HtmlArtifact, EngineError> {
    let payload = repr.payload();

    let mut e = crate::markdown::emitter(
        &payload.nodes,
        crate::markdown::Markup::Html,
        options.unstyled,
    );
    e.with_drawn_boxes(&payload.pages);
    let mut buckets: std::collections::BTreeMap<&'static str, (usize, usize)> =
        std::collections::BTreeMap::new();
    // **Only the two erasures GFM alone commits are dropped.** See this module's header: the other
    // table codes describe faults in the RECORD, which this projection meets identically.
    let mut erasures: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut in_representation = 0usize;

    // Decision #136, as in `crate::markdown`.
    let office = if options.drop_furniture {
        crate::markdown::office_furniture(payload)
    } else {
        Default::default()
    };
    // Decision #147, as in `crate::markdown`: a page a drafting model's reading replaces.
    let plan = crate::proposed::Plan::of(repr, options)?;
    let replaced = plan.as_ref().map(|p| &p.replaced);
    let tables_left_out = match replaced {
        Some(replaced) => office.union(replaced).copied().collect(),
        None => office.clone(),
    };
    let mut plans = plan_tables(
        repr,
        &mut erasures,
        &tables_left_out,
        !options.keep_repeated_header,
    );
    // Decision #139, as in `crate::markdown`.
    let flagged = if options.drop_flagged {
        crate::markdown::flagged_runs(repr)
    } else {
        Default::default()
    };
    // As in `crate::markdown`: default-on, and only this arm of #139's option.
    let off_page = if options.keep_off_page {
        Default::default()
    } else {
        crate::markdown::off_page_runs(repr)
    };
    crate::markdown::leave_cells(&mut plans, &flagged);
    // And off-page runs, for the same reason: a cell still holding one would emit it
    // while the skip below counts it dropped, and coverage would charge the document
    // twice for one character -- which validation refuses.
    crate::markdown::leave_cells(&mut plans, &off_page);
    // Every merge costs GFM a slot; here a merge costs nothing unless the grid could not hold it,
    // so the blanket count is replaced by what was actually clamped away.
    erasures.remove(GFM_SPAN_SLOTS_UNREPRESENTABLE);
    // HTML has no delimiter row, so it asserts no header the record or the table's spans do not
    // state, and owes no count for one.
    erasures.remove(GFM_ROW_ZERO_SEPARATOR);
    let clamped: usize = plans.iter().map(|p| p.spans_clamped).sum();
    if clamped > 0 {
        *erasures.entry(GFM_SPAN_SLOTS_UNREPRESENTABLE).or_insert(0) += clamped;
    }
    let mut owner: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (t, plan) in plans.iter().enumerate() {
        for slot in &plan.slots {
            for node in slot {
                owner.insert(node.id.as_str(), t);
            }
        }
    }

    let mut emitted_tables = vec![false; plans.len()];
    let mut list = ListState::default();
    // The list item the previous run belonged to: its place in it, its own `/Lbl` or not, and the
    // element holding it (decision #128). Tracked exactly as the Markdown projection tracks it,
    // because the question it answers — "is this run the rest of an item or the start of the next
    // one?" — is about the TREE, and both projections have to give it the same answer or they
    // describe different documents.
    let mut open_item: Option<crate::markdown::ListRole> = None;
    // Decision #136 (review), as in `crate::markdown`.
    let mut docx_levels: Vec<usize> = Vec::new();
    let mut joined_tail = false;

    // v2.2-S1. The open block's closing tag, deferred.
    //
    // **This projection needs a discipline Markdown does not.** `markdown::separate` is lazy — it
    // writes a separator *before* the next block, so a block that is never followed simply has no
    // separator after it and nothing can be left dangling. Here the tag is eager: `<p>` and `</p>`
    // were written around every node in one pass. Joining runs means the close has to wait, and a
    // close that waits can be forgotten — a missed flush emits `</p>` after a `<table>`. So there
    // is exactly ONE place that writes it, and every path out of a block calls it.
    let mut open_block: Option<Option<u8>> = None;
    let mut open_group: Option<crate::markdown::GroupKey> = None;
    let mut open_prev: Option<&crate::Node> = None;
    // Decision #98: where the open block's last run stands in `payload.nodes`, for its measured
    // box — set where a block opens and where a run joins it at the ink. A block a gap join
    // extends holds a space, and is no section number standing alone, so the join leaves it.
    let mut open_at: Option<usize> = None;
    let mut pending_space = false;
    // Decision #65: the open block's text, as `crate::markdown` keeps it.
    let mut block_text = String::new();

    // v2.2-S5. The undeclared fallback, from `crate::markdown` so the two projections cannot
    // drift: a document that reads as one block there must read as one `<p>` here.
    let pitch = crate::markdown::pitch_reference(&payload.nodes);
    let stretches = crate::markdown::read_stretches(&payload.nodes, &pitch);
    let wrapped = crate::markdown::wrapped_labels(repr);
    // As in Markdown: a run left out is no painting, so it is no copy's original either.
    let no_painting: std::collections::BTreeSet<&str> = flagged.union(&off_page).copied().collect();
    let overprinted =
        crate::markdown::overprinted_runs(&payload.nodes, &owner, &no_painting, &pitch);
    let mut furniture = if options.drop_furniture {
        let mut furniture = crate::markdown::repeated_furniture(repr, &owner);
        furniture.extend(office);
        furniture
    } else {
        Default::default()
    };
    // Decision #142: a continuation's header row repeating its table's, left out with them.
    let repeated: std::collections::BTreeSet<&str> = plans
        .iter()
        .flat_map(|p| &p.repeated)
        .map(|n| n.id.as_str())
        .collect();
    furniture.extend(&repeated);
    furniture.extend(replaced.into_iter().flatten());
    // Decision #199, as in `crate::markdown`.
    let read_instead = repr.runs_read_instead();
    furniture.extend(&read_instead);
    let mut cursor = plan.as_ref().map(crate::proposed::Plan::cursor);
    // Decision #138, as in `crate::markdown`.
    let items = if options.infer_lists {
        crate::markdown::marker_items(repr)
    } else {
        Default::default()
    };
    let mut item_unit: Option<(&crate::NodeId, u32)> = None;
    let mut open_line: Option<crate::markdown::LineKey> = None;
    let mut line_ink: Option<(&crate::Node, i64, FontMeasure)> = None;

    let mut last_kept: Option<&crate::Node> = None;
    for (i, node) in payload.nodes.iter().enumerate() {
        in_representation += node.text.chars().count();
        if let Some(cursor) = &mut cursor {
            cursor.at(i, &node.parent);
        }

        if joined_tail {
            joined_tail = false;
            // It WAS emitted, joined onto the run above, so it is still what follows abuts to.
            last_kept = Some(node);
            continue;
        }

        // Decision #134, as in `crate::markdown`.
        let dropped = dropped_code(node.kind).or_else(|| {
            let id = node.id.as_str();
            furniture.contains(id).then_some(if repeated.contains(id) {
                crate::markdown::REPEATED_TABLE_HEADER_NOT_PROJECTED
            } else if replaced.is_some_and(|r| r.contains(id)) {
                crate::proposed::REPLACED_BY_PROPOSED_PAGE
            } else if read_instead.contains(id) {
                crate::markdown::REPLACED_BY_RECOGNIZED_PAGE
            } else {
                crate::markdown::PAGE_FURNITURE_NOT_PROJECTED
            })
        });
        if let Some(code) = dropped {
            let b = buckets.entry(code).or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            flush_block(&mut e, &mut open_block);
            open_group = None;
            open_prev = None;
            pending_space = false;
            open_line = None;
            line_ink = None;
            // Decision #134, as in `crate::markdown`: the list closes, as the furniture's own
            // paragraph closed it.
            if code == crate::markdown::PAGE_FURNITURE_NOT_PROJECTED
                || code == crate::proposed::REPLACED_BY_PROPOSED_PAGE
                || code == crate::markdown::REPLACED_BY_RECOGNIZED_PAGE
            {
                list.close_to(&mut e, 0);
                open_item = None;
            }
            continue;
        }

        // Decision #139, as in `crate::markdown`.
        if flagged.contains(node.id.as_str()) {
            let b = buckets
                .entry(crate::markdown::FLAGGED_TEXT_NOT_PROJECTED)
                .or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // Text with no part of it on its page, as in `crate::markdown`: the record keeps it
        // (D4-S5), this projection answers what the page says.
        if off_page.contains(node.id.as_str()) {
            let b = buckets
                .entry(crate::markdown::OFF_PAGE_TEXT_NOT_PROJECTED)
                .or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // Decision #110, as in `crate::markdown`.
        if overprinted.contains(node.id.as_str()) {
            let b = buckets
                .entry(crate::markdown::OVERPRINTED_RUN_DROPPED)
                .or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // As in `crate::markdown`: the run survived every drop above, so it is the one the next
        // run abuts against. Asking `payload.nodes[i - 1]` let a run this projection left out
        // decide the separator for the run after it (CodeRabbit on PR #89).
        let prev_kept = last_kept;
        last_kept = Some(node);

        if let Some(&t) = owner.get(node.id.as_str()) {
            if !emitted_tables[t] {
                emitted_tables[t] = true;
                flush_block(&mut e, &mut open_block);
                list.close_to(&mut e, 0);
                proposals(&mut e, &mut list, &mut cursor);
                emit_table(&mut e, &plans[t], &pitch, &stretches);
                open_item = None;
            }
            open_group = None;
            open_prev = None;
            pending_space = false;
            open_line = None;
            line_ink = None;
            continue;
        }

        let text = crate::markdown::projected_text(&payload.nodes, i);
        if text.is_empty() {
            // v2.2-S1. The space the page drew, which this `continue` used to destroy. The block
            // stays open: a space inside a marked-content sequence does not end it.
            if !node.text.is_empty() {
                pending_space = true;
                // v2.2-S5. See the twin in `crate::markdown`: a drawn space is ink on the line
                // even though it projects to nothing, so the reach moves past it.
                match (open_line, line_ink) {
                    (Some(line), Some((ink, end, reference)))
                        if Some(line) == crate::markdown::line_key(node)
                            && crate::markdown::ink_sequenced(ink, end, reference, node) =>
                    {
                        line_ink =
                            crate::markdown::ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
                        if line_ink.is_none() {
                            open_line = None;
                        }
                    }
                    _ => {
                        open_line = None;
                        line_ink = None;
                    }
                }
            }
            continue;
        }

        if let Some(role) = list_role_at(&payload.nodes, i, &pitch) {
            // Decision #136, as in `crate::markdown`: a DOCX list paragraph's runs are one item.
            let seam = open_item
                .and(open_prev)
                .and_then(|prev| crate::markdown::paragraph_seam(&payload.nodes, i, prev));
            let role =
                crate::markdown::docx_item(node, role, open_item, &mut docx_levels, seam.is_some());
            let docx = matches!(node.native_locator, crate::NativeLocator::Docx(_));
            flush_block(&mut e, &mut open_block);
            open_group = None;
            open_prev = docx.then_some(node);
            pending_space = false;
            open_line = None;
            line_ink = None;
            if let Some(seam) = seam {
                e.syntax(seam);
                *erasures
                    .entry(crate::markdown::BLOCK_ELEMENT_RUN_JOINS)
                    .or_insert(0) += 1;
            } else if !docx && role.continues(open_item) {
                // A second body run inside an item the tree did not itself close. **This
                // projection commits the same erasure the Markdown one does**, so it declares it
                // under the same code, which `ListRole::join_code` picks for both — see
                // `crate::markdown::GFM_LIST_ITEM_RUN_JOINS`, whose `gfm-` prefix is historical
                // rather than descriptive: two sibling `/LI`s have identical role paths, so where
                // the file leaves a body unnumbered nothing in the representation distinguishes
                // them, and every projection has to guess (decision #128). HTML guessing
                // differently would make the two artifacts disagree about how many items the
                // document has.
                if let Some(code) = open_item.and_then(|open| role.join_code(open)) {
                    *erasures.entry(code).or_insert(0) += 1;
                }
                // `-v12`: no space between two fragments of one word, as in a table cell.
                // Same page first, as in `crate::markdown` and for its reason: the origins
                // `cell_runs_abut` compares are stated in the locator's page frame, so that is
                // the page asked. The hazard predates the predecessor change rather than
                // following from it. Pinned by `two_runs_on_different_pages_do_not_abut_in_html`
                // — without it this guard could be deleted and the suite stay green while the
                // two projections disagreed, which `-v12` exists to prevent.
                let abuts = prev_kept
                    .filter(|prev| {
                        prev.native_locator.run_locator().map(|l| l.page)
                            == node.native_locator.run_locator().map(|l| l.page)
                    })
                    .is_some_and(|prev| {
                        crate::markdown::cell_runs_abut(prev, node, &pitch, &stretches)
                    });
                if !abuts {
                    e.syntax(" ");
                }
            } else {
                proposals(&mut e, &mut list, &mut cursor);
                list.open_item(&mut e, role.depth);
            }
            escaped_source(&mut e, &text, node.id.as_str());
            open_item = Some(role);
            continue;
        }

        open_item = None;

        // v2.2-S1. Join into the open element, or close it and open a new one. The clauses are
        // `crate::markdown`'s, called from there so the two projections cannot drift: a document
        // that reads as one block in Markdown must read as one `<p>` here.
        // v2.2-S5. Computed here so it keeps first refusal over the undeclared join, exactly as
        // in `crate::markdown`.
        let next = payload.nodes.get(i + 1);
        // An item a marker opens (decision #138) is a block of its own, not a word's tail.
        let next = next.filter(|n| {
            let id = n.id.as_str();
            !overprinted.contains(id)
                && !furniture.contains(id)
                && !flagged.contains(id)
                // And off-page: a tail this rule leaves out must not be closed up into the word
                // above, or it is emitted AND counted dropped, and coverage refuses the artifact.
                && !off_page.contains(id)
                && !items.contains_key(id)
        });
        let ht = hyphen_tail(node, &text, next, &owner);
        let key = crate::markdown::group_key(node);
        // Decision #160, as in `crate::markdown`: onto an open paragraph only.
        if let Some((tail, joined)) = crate::markdown::lone_hyphen_tail(
            open_prev.filter(|_| open_block == Some(None)),
            &block_text,
            node,
            &text,
            next,
            &owner,
            pending_space,
            &stretches,
            &pitch,
        ) {
            e.joined_source_encoded(
                &escape(&joined),
                joined.chars().count(),
                node.id.as_str(),
                tail.id.as_str(),
            );
            block_text.push_str(&joined);
            let b = buckets.entry(HYPHENATION_REJOIN_DROPPED).or_insert((0, 0));
            b.0 += 1;
            b.1 += 1;
            open_group = crate::markdown::group_key(tail);
            open_prev = Some(tail);
            open_at = Some(i + 1);
            line_ink = crate::markdown::ink_reach(tail, &pitch).map(|(x, r)| (tail, x, r));
            open_line = line_ink.and(crate::markdown::line_key(tail));
            joined_tail = true;
            continue;
        }
        let mut across: Option<crate::markdown::SequenceJoin> = None;
        let joining = match (open_group, key, open_prev) {
            (Some(open), Some(k), Some(prev)) if open == k => {
                let drew_space = pending_space
                    || prev.reading_text().ends_with(char::is_whitespace)
                    || node.reading_text().starts_with(char::is_whitespace);
                let broke_a_line = crate::markdown::on_different_lines(prev, node);
                if drew_space || broke_a_line {
                    Some(true)
                } else if crate::markdown::read_together(&stretches, prev, node)
                    .unwrap_or_else(|| crate::markdown::ink_contiguous(prev, node, &pitch))
                {
                    Some(false)
                } else {
                    None
                }
            }
            // Decision #84. `crate::markdown`'s join across marked-content sequences, as there.
            (Some(open), Some(k), Some(prev)) => {
                use crate::markdown::SequenceJoin;
                let between = crate::markdown::Between {
                    space: pending_space
                        || prev.reading_text().ends_with(char::is_whitespace)
                        || node.reading_text().starts_with(char::is_whitespace),
                    contiguous: crate::markdown::read_together(&stretches, prev, node)
                        .unwrap_or_else(|| crate::markdown::ink_contiguous(prev, node, &pitch)),
                };
                across =
                    crate::markdown::sequence_join(open, k, prev, node, between, line_ink, &pitch)
                        .or_else(|| {
                            (wrapped.contains(node.id.as_str())
                                && crate::markdown::on_different_lines(prev, node))
                            .then_some(SequenceJoin::Wrapped)
                        })
                        .filter(|j| {
                            !matches!(j, SequenceJoin::Line | SequenceJoin::Wrapped) || ht.is_none()
                        });
                across.map(|j| match j {
                    SequenceJoin::ElementLine { space } => space,
                    SequenceJoin::ElementNextLine | SequenceJoin::Wrapped => true,
                    SequenceJoin::Line => {
                        pending_space
                            || line_ink
                                .is_some_and(|(ink, _, _)| ink.text.ends_with(char::is_whitespace))
                            || node.text.starts_with(char::is_whitespace)
                    }
                })
            }
            // v2.2-S5. Neither run carries a declaration; geometry along one baseline is the
            // whole licence. The clauses are `crate::markdown`'s, called rather than restated.
            // Decision #54: `crate::markdown`'s join for a line read right to left, as there.
            (None, None, Some(prev)) => {
                match crate::markdown::read_together(&stretches, prev, node) {
                    Some(together) => (together && ht.is_none()).then(|| {
                        pending_space
                            || prev.reading_text().ends_with(char::is_whitespace)
                            || node.reading_text().starts_with(char::is_whitespace)
                    }),
                    None => match (open_line, line_ink) {
                        (Some(line), Some((ink, end, reference)))
                            if ht.is_none()
                                && Some(line) == crate::markdown::line_key(node)
                                && crate::markdown::ink_sequenced(ink, end, reference, node) =>
                        {
                            Some(
                                pending_space
                                    || ink.text.ends_with(char::is_whitespace)
                                    || node.text.starts_with(char::is_whitespace),
                            )
                        }
                        _ => None,
                    },
                }
            }
            _ => None,
        };

        // Decision #38. `crate::markdown`'s heading-unit join, from the same predicate, so a heading
        // set on two lines is one element here as it is one line there. Decision #65: its label
        // and heading-number joins too, from the same predicates, so a label's lines are one `<p>`
        // here as they are one block there. Decision #68: its gap join too, so a page's words set
        // apart by position are one `<p>` here as they are one block there.
        // Decision #130, as in `crate::markdown`: one DOCX paragraph's runs are one `<p>`.
        // Decision #141, as in `crate::markdown`: across sequences no tree cites, between two
        // heading runs.
        let sequenced = (key.is_some() || open_group.is_some())
            && !open_prev.is_some_and(|prev| crate::markdown::unbound_heading_pair(prev, node));
        let continues = if joining.is_some() || sequenced {
            None
        } else if let Some(seam) =
            open_prev.and_then(|prev| crate::markdown::paragraph_seam(&payload.nodes, i, prev))
        {
            Some((seam, crate::markdown::BLOCK_ELEMENT_RUN_JOINS))
        } else if open_prev
            .is_some_and(|prev| crate::markdown::unit_continues(prev, node, &wrapped))
        {
            Some((" ", crate::markdown::LAYOUT_UNIT_LINE_JOINS))
        } else if let Some(space) =
            open_prev.and_then(|prev| crate::markdown::script_continues(prev, node, &pitch))
        {
            // Decision #131, as in `crate::markdown`.
            let separator = if space || pending_space { " " } else { "" };
            Some((separator, crate::markdown::LAYOUT_UNIT_LINE_JOINS))
        } else if open_prev.is_some_and(|prev| {
            crate::markdown::label_line_continues(prev, node)
                || crate::markdown::body_line_continues(prev, node)
        }) {
            Some(("\n", crate::markdown::LAYOUT_UNIT_LINE_JOINS))
        } else if ht.is_none()
            && open_prev.is_some_and(|prev| {
                let prev_box = open_at.and_then(|k| crate::markdown::measured_box(repr, k));
                crate::markdown::heading_number_continues(prev, node, &block_text, prev_box)
            })
        {
            Some((" ", crate::markdown::HEADING_NUMBER_JOINS))
        } else if ht.is_none()
            && open_prev.is_some_and(|prev| crate::markdown::unit_gap_continues(prev, node, &pitch))
        {
            Some((" ", crate::markdown::LAYOUT_UNIT_GAP_JOINS))
        } else {
            None
        };
        // Decision #138, as in `crate::markdown`: an inferred item holds the rest of its unit.
        let continues = continues.or_else(|| {
            let space = pending_space
                || open_prev.is_some_and(|p| p.reading_text().ends_with(char::is_whitespace))
                || node.reading_text().starts_with(char::is_whitespace);
            joining
                .is_none()
                .then(|| {
                    open_prev.and_then(|p| {
                        crate::markdown::item_continues(item_unit, p, node, space, &pitch)
                    })
                })
                .flatten()
        });
        if let Some((separator, code)) = continues {
            e.syntax(separator);
            block_text.push_str(separator);
            *erasures.entry(code).or_insert(0) += 1;
            pending_space = false;
            open_group = key;
            // Decision #109, as in `crate::markdown`.
            if let Some((tail, joined)) = ht.filter(|_| {
                open_prev.is_some_and(|prev| crate::markdown::body_line_continues(prev, node))
            }) {
                e.joined_source_encoded(
                    &escape(&joined),
                    joined.chars().count(),
                    node.id.as_str(),
                    tail.id.as_str(),
                );
                block_text.push_str(&joined);
                let b = buckets.entry(HYPHENATION_REJOIN_DROPPED).or_insert((0, 0));
                b.0 += 1;
                b.1 += 1;
                open_prev = Some(tail);
                open_line = None;
                line_ink = None;
                joined_tail = true;
                continue;
            }
            escaped_source(&mut e, &text, node.id.as_str());
            block_text.push_str(&text);
            open_prev = Some(node);
            open_line = crate::markdown::line_key(node);
            line_ink = crate::markdown::ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
            if line_ink.is_none() {
                open_line = None;
            }
            continue;
        }

        if let Some(space) = joining {
            use crate::markdown::SequenceJoin;
            // Decision #126, as in `crate::markdown`: onto its element's next line, on a line of
            // its own, except in a heading, on a line its column wrapped, from bold onto bold but a
            // label, and before a line Markdown would read as a block of its own, so the two
            // projections agree.
            let separator = match (across, open_prev) {
                (Some(SequenceJoin::ElementNextLine), Some(prev)) => {
                    let heading = matches!(open_block, Some(Some(_)));
                    crate::markdown::element_next_line(
                        prev,
                        &payload.nodes,
                        i,
                        &text,
                        heading,
                        &wrapped,
                    )
                }
                _ => " ",
            };
            if space {
                e.syntax(separator);
                block_text.push_str(separator);
            }
            escaped_source(&mut e, &text, node.id.as_str());
            block_text.push_str(&text);
            // Decision #84, as in `crate::markdown`: the block goes on in the new sequence.
            if across.is_some() {
                open_group = key;
            }
            let code = if matches!(
                across,
                Some(SequenceJoin::ElementLine { .. } | SequenceJoin::ElementNextLine)
            ) {
                crate::markdown::BLOCK_ELEMENT_RUN_JOINS
            } else if across == Some(SequenceJoin::Wrapped) {
                crate::markdown::LAYOUT_UNIT_LINE_JOINS
            } else if key.is_some() && across.is_none() {
                crate::markdown::MCID_RUN_JOINS
            } else if space {
                crate::markdown::BASELINE_RUN_JOINS_SPACED
            } else {
                crate::markdown::BASELINE_RUN_JOINS_ABUTTED
            };
            *erasures.entry(code).or_insert(0) += 1;
            pending_space = false;
            open_prev = Some(node);
            open_at = Some(i);
            line_ink = crate::markdown::ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
            if line_ink.is_none() {
                open_line = None;
            } else if key.is_some() && crate::markdown::moved_line(open_line, line_ink, node) {
                open_line = crate::markdown::line_key(node);
            }
            continue;
        }

        flush_block(&mut e, &mut open_block);
        proposals(&mut e, &mut list, &mut cursor);
        // Decision #138, as in `crate::markdown`: an item, no deeper than one under the open one,
        // whose `</li>` the list writes.
        let item = items.get(node.id.as_str()).copied();
        item_unit = item.and_then(|_| crate::markdown::unit_of(node));
        match item {
            Some(depth) => {
                list.open_item(&mut e, depth.min(list.levels.len()));
                *erasures
                    .entry(crate::markdown::LIST_ITEMS_INFERRED_FROM_MARKERS)
                    .or_insert(0) += 1;
            }
            None => list.close_to(&mut e, 0),
        }
        block_text.clear();
        block_text.push_str(&text);
        open_group = key;
        open_prev = Some(node);
        open_at = Some(i);
        pending_space = false;
        open_line = crate::markdown::line_key(node);
        line_ink = crate::markdown::ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
        if line_ink.is_none() {
            open_line = None;
        }

        let level = heading_level(node);
        match level {
            Some(l) => {
                e.syntax(&format!("<h{l}>"));
                e.heading();
            }
            None if item.is_some() => {}
            None => {
                e.syntax("<p>");
                // Kept, not dropped: this projection commits the same flattening at the same
                // count, and `census`'s own rule is whether the projection commits the erasure.
                if let Some(code) = crate::markdown::odf_heading_erasure(node) {
                    *erasures.entry(code).or_insert(0) += 1;
                }
            }
        }
        open_block = item.is_none().then_some(level);

        // The same join, from the same predicate. See `crate::markdown::hyphen_tail`.
        if let Some((tail, joined)) = ht {
            block_text.clear();
            block_text.push_str(&joined);
            e.joined_source_encoded(
                &escape(&joined),
                joined.chars().count(),
                node.id.as_str(),
                tail.id.as_str(),
            );
            let b = buckets.entry(HYPHENATION_REJOIN_DROPPED).or_insert((0, 0));
            b.0 += 1;
            b.1 += 1;
            joined_tail = true;
            // v2.2-S5. The block now holds text from two baselines, so the reach measured for
            // this run no longer describes where its ink ends. The twin of the same reset in
            // `crate::markdown`, as decision #109's is of its next line going on from the tail.
            open_line = None;
            line_ink = None;
            if key.is_none() {
                open_prev = Some(tail);
            }
        } else {
            escaped_source(&mut e, &text, node.id.as_str());
        }
    }

    flush_block(&mut e, &mut open_block);
    list.close_to(&mut e, 0);
    // Decision #147, as in `crate::markdown`.
    if let Some(cursor) = &mut cursor {
        cursor.end();
    }
    proposals(&mut e, &mut list, &mut cursor);

    // A table whose cells enclose no run has no first run to sit behind, so it has no position in
    // reading order at all — emitted here, in document order, for the reason the Markdown
    // projection gives: the alternative is dropping a grid the document drew because nobody
    // wrote in it.
    for (t, plan) in plans.iter().enumerate() {
        if plan.projected && !emitted_tables[t] {
            emit_table(&mut e, plan, &pitch, &stretches);
        }
    }

    e.finish();
    // Decision #158, as in `crate::markdown`.
    if e.unwritten_runs() > 0 {
        erasures.insert(
            crate::markdown::INLINE_STYLES_NOT_WRITTEN,
            e.unwritten_runs(),
        );
    }
    // Decision #168, as in `crate::markdown`.
    if e.boxes_written() > 0 {
        erasures.insert(crate::markdown::DRAWN_BOXES_WRITTEN, e.boxes_written());
    }
    // Decision #206, as in `crate::markdown`.
    if !options.drop_flagged {
        let written = crate::markdown::flagged_written(repr, &e.segments);
        if written > 0 {
            erasures.insert(crate::markdown::FLAGGED_RUNS_WRITTEN, written);
        }
    }
    let emitted_chars = e.emitted_chars;
    let anchor_map = AnchorMap::new(e.segments, &e.markdown)?;
    let html = e.markdown;

    // See the module header: this artifact declares the erasures it actually commits, and no
    // others.
    // Off-page runs too: the projection has already counted every character of theirs as
    // dropped, and a NUL inside one would be counted a second time here.
    let left_out: std::collections::BTreeSet<&str> = furniture
        .union(&flagged)
        .chain(off_page.iter())
        .copied()
        .collect();
    let coverage = census(
        payload,
        &left_out,
        in_representation,
        emitted_chars,
        buckets,
        erasures,
    );

    let artifact = HtmlArtifact {
        identity: ArtifactIdentity {
            artifact_type: HTML_ARTIFACT_TYPE.to_string(),
            schema_version: HTML_SCHEMA_VERSION.to_string(),
            parser_version: parser_version.to_string(),
            profile_sha256: profile_sha256.clone(),
        },
        source_sha256: payload.source.sha256.clone(),
        representation_sha256: repr.fingerprint().clone(),
        html_rule: html_rule.to_string(),
        html,
        anchor_map,
        coverage,
        source_losses: payload.assurance.source_losses(),
        proposed: cursor.map(crate::proposed::Cursor::finish),
    };
    artifact.validate()?;
    Ok(artifact)
}

/// Write one table: `<tr>` per row, one cell per slot that is not covered by a merge — `<th>` in
/// the header [`header_rows`] reads and where the record flags the cell a header (decision #169),
/// `<td>` everywhere else.
///
/// **The merge is carried rather than counted.** An origin cell spanning two columns comes out as
/// one `<td colspan="2">`, and the slot it covers emits nothing at all — emitting an empty `<td>`
/// beside it would put the flattened width back into the row and make the table a different table,
/// which is exactly the erasure v1.1-S2 had to disclose because GFM left it no choice.
///
/// **A hole is still a cell.** A slot no cell originates in and no merge reaches comes out as
/// `<td></td>`: the document drew that position and wrote nothing in it, and truncating it to
/// tidy the row is the competitor erasure A14 names.
fn emit_table(
    e: &mut Emit,
    plan: &TablePlan,
    pitch: &crate::markdown::PitchReference,
    stretches: &crate::markdown::Stretches<'_>,
) {
    // Decision #135: a worksheet's name heads its table, as in the Markdown projection.
    if let Some(name) = plan.caption.map(normalize).filter(|n| !n.is_empty()) {
        e.syntax("<h1>");
        e.syntax(&escape(&name));
        e.syntax("</h1>\n");
    }
    e.table(true);
    let header = header_rows(plan).max(declared_header_rows(plan));
    e.syntax("<table>\n");
    for row in 0..plan.rows {
        if row == 0 && header > 0 {
            e.syntax("<thead>\n");
        }
        e.syntax("<tr>\n");
        for column in 0..plan.columns {
            let index = row * plan.columns + column;
            let (rowspan, colspan) = match plan.roles[index] {
                // The merge already said this slot is taken. Saying it twice makes it two cells.
                SlotRole::Covered => continue,
                SlotRole::Origin { rowspan, colspan } => (rowspan, colspan),
                SlotRole::Empty => (1, 1),
            };

            // **`<td>`, and `<th>` only where the table's own spans or its record say so**: in
            // the header rows [`header_rows`] reads, and where the record flags the cell a header
            // (decision #169) — a row header down a column is one. GFM had no such choice — its
            // delimiter row makes row 0 a header on every renderer — which is why
            // `gfm-row-zero-separator-v1` exists there and no equivalent is needed here.
            let tag = if row < header || plan.headers[index] {
                "th"
            } else {
                "td"
            };
            e.syntax("<");
            e.syntax(tag);
            if rowspan != 1 {
                e.syntax(&format!(" rowspan=\"{rowspan}\""));
            }
            if colspan != 1 {
                e.syntax(&format!(" colspan=\"{colspan}\""));
            }
            e.syntax(">");

            let mut first = true;
            let mut prev: Option<&crate::Node> = None;
            for node in &plan.slots[index] {
                let text = normalize(node.reading_text());
                let abuts = prev.is_some_and(|prev| {
                    crate::markdown::cell_runs_abut(prev, node, pitch, stretches)
                });
                prev = Some(node);
                if text.is_empty() {
                    continue;
                }
                if !first && !abuts {
                    // Two runs in one cell. The detector concatenates their raw text with nothing
                    // between; the space is this exporter's, and saying so is why it is syntax.
                    e.syntax(" ");
                }
                first = false;
                escaped_source(e, &text, node.id.as_str());
            }
            e.syntax("</");
            e.syntax(tag);
            e.syntax(">\n");
        }
        e.syntax("</tr>\n");
        if header > 0 && row + 1 == header {
            e.syntax("</thead>\n<tbody>\n");
        }
    }
    if header > 0 {
        e.syntax("</tbody>\n");
    }
    e.syntax("</table>\n");
    e.table(false);
}

/// How many of a table's first rows are its header (decision #99): two, where its first row holds
/// a cell spanning columns and the row under it divides every such cell — two cells or more
/// starting within its columns, none spanning rows and none reaching past it — a column group's
/// head over the columns it names, with a row of the table under both; none anywhere else. It
/// rests on nothing but the spans the table's own geometry gave it: a span the first data row
/// repeats (`Parameter` over two columns, then a parameter's name over the same two) divides
/// nothing, and a row-group label set down the rows under a span is a row of data. A table takes
/// the more of this and the rows its record declares ([`declared_header_rows`]).
fn header_rows(plan: &crate::markdown::TablePlan<'_>) -> usize {
    let origin = |row: usize, column: usize| match plan.roles.get(row * plan.columns + column) {
        Some(SlotRole::Origin { rowspan, colspan }) => Some((*rowspan, *colspan)),
        _ => None,
    };
    let parents: Vec<(usize, usize)> = (0..plan.columns)
        .filter_map(|c| {
            origin(0, c)
                .filter(|&(_, colspan)| colspan > 1)
                .map(|(_, colspan)| (c, colspan))
        })
        .collect();
    let divided = |&(start, colspan): &(usize, usize)| {
        let children: Vec<(usize, usize)> = (start..start + colspan)
            .filter_map(|c| origin(1, c).map(|(rowspan, span)| (rowspan, c + span)))
            .collect();
        children.len() >= 2
            && children
                .iter()
                .all(|&(rowspan, end)| rowspan == 1 && end <= start + colspan)
    };
    if plan.rows > 2 && !parents.is_empty() && parents.iter().all(divided) {
        2
    } else {
        0
    }
}

/// How many of a table's first rows the record declares its header (decision #169): the leading
/// rows it declares header rows ([`TablePlan::declares_header_row`]), where a row of the table
/// stands under them — a table every row of which is flagged has no body for them to head — cut
/// at the last row no merge reaches down past, since a `<thead>` holds its merges whole.
fn declared_header_rows(plan: &TablePlan<'_>) -> usize {
    let declared = (0..plan.rows)
        .take_while(|&row| plan.declares_header_row(row))
        .count();
    if declared == plan.rows {
        return 0;
    }
    // The row each merge reaches down to, so far, in one pass.
    let (mut reach, mut header) = (0, 0);
    for row in 0..declared {
        for slot in &plan.roles[row * plan.columns..(row + 1) * plan.columns] {
            if let SlotRole::Origin { rowspan, .. } = slot {
                reach = reach.max(row + rowspan);
            }
        }
        if reach <= row + 1 {
            header = row + 1;
        }
    }
    header
}

/// The digest of an artifact's canonical bytes, for callers that want to pin one.
///
/// # Errors
///
/// [`EngineError::Malformed`] if the artifact will not canonicalize.
pub fn fingerprint(artifact: &HtmlArtifact) -> Result<Sha256Hex, EngineError> {
    let bytes = artifact.to_canonical_bytes()?;
    Sha256Hex::parse(format!("sha256:{}", sha256_hex_bytes(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::tests::{
        cell, epub_repr_of, line_of_words, repr_of, repr_of_lines, repr_of_paths, repr_of_placed,
        repr_with_table, simple_repr, spanning, styled_line, tagged_in, tagged_lines_repr,
        with_inferred_headings, with_scripts, with_styles, with_units,
    };
    use crate::{DocumentRepresentation, Profile, SegmentKind};

    fn artifact_of(repr: DocumentRepresentation) -> HtmlArtifact {
        let profile = Profile::default();
        to_html(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.html_rule,
        )
        .expect("projects")
    }

    /// **A line read right to left is one paragraph of its runs' readings** (decision #54) —
    /// `crate::markdown`'s stretches, so the two projections read the line alike.
    #[test]
    fn a_line_read_right_to_left_is_one_paragraph() {
        let html = artifact_of(crate::markdown::tests::line_read_right_to_left(0)).html;
        assert!(
            html.contains("<p>\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD}</p>"),
            "{html}"
        );
    }

    /// **A heading set on two lines is one `<h1>`** (decision #38), **and plain body lines of one
    /// unit are one `<p>`, keeping their line breaks** (decision #109) — `crate::markdown`'s joins
    /// from the same predicates.
    #[test]
    fn a_heading_unit_is_one_element_and_body_lines_one_paragraph() {
        let repr = with_units(
            repr_of_lines(&["First line of", "the paragraph", "Next paragraph"]),
            &[Some(1), Some(1), Some(2)],
        );
        assert_eq!(
            artifact_of(repr).html,
            "<p>First line of\nthe paragraph</p>\n<p>Next paragraph</p>\n"
        );
        let heading = with_inferred_headings(repr_of_lines(&["Annual", "Report", "Body"]), &[0, 1]);
        let heading = with_units(heading, &[Some(1), Some(1), Some(2)]);
        assert_eq!(
            artifact_of(heading).html,
            "<h1>Annual Report</h1>\n<p>Body</p>\n"
        );
    }

    /// **A raised or lowered mark stays on its line** (decision #131), as in Markdown.
    #[test]
    fn a_mark_set_on_a_line_stays_on_it() {
        use crate::Script::Superscript;
        let a = artifact_of(crate::markdown::tests::unit_with_scripts(
            &[
                ("The rate of interest", 7200, 8600),
                ("1", 11200, 8450),
                (" was revised", 11400, 8600),
                ("Next line", 7200, 10000),
            ],
            &[(1, Superscript)],
        ));
        assert_eq!(
            a.html,
            "<p>The rate of interest<sup>1</sup> was revised\nNext line</p>\n"
        );
        assert!(a.coverage.balances());

        // Emphasis stays open where only the script changes, as in Markdown.
        let a = artifact_of(crate::markdown::tests::italic_index());
        assert_eq!(a.html, "<p>The state <em>U<sub>t</sub></em> at time</p>\n");
    }

    /// **A word its line broke closes up inside the `<p>`** (decision #109), as in Markdown.
    #[test]
    fn a_word_a_line_broke_closes_up_inside_the_paragraph() {
        let repr = with_units(
            repr_of_lines(&["The develop-", "ment of a", "long word"]),
            &[Some(1), Some(1), Some(1)],
        );
        let a = artifact_of(repr);
        assert_eq!(a.html, "<p>The development of a\nlong word</p>\n");
        assert!(a.coverage.balances());

        // On a line that does not open the `<p>`, and going on in the tail's unit either way.
        let lines = ["A first line", "the develop-", "ment of a", "long word"];
        let repr = with_units(repr_of_lines(&lines), &[Some(1), Some(1), Some(2), Some(2)]);
        let a = artifact_of(repr);
        assert_eq!(
            a.html,
            "<p>A first line\nthe development of a\nlong word</p>\n"
        );
        assert!(a.coverage.balances());
        let repr = with_units(
            repr_of_lines(&["The develop-", "ment of a", "long word"]),
            &[Some(1), Some(2), Some(2)],
        );
        assert_eq!(
            artifact_of(repr).html,
            "<p>The development of a\nlong word</p>\n"
        );
    }

    /// **A run with no reach goes on along its line from a space it ends with** (decision #111), as
    /// in Markdown.
    #[test]
    fn a_run_with_no_reach_goes_on_from_a_space_it_ends_with() {
        let repr = with_units(
            repr_of_placed(&[
                ("Annual ", None, 7200, 7200, None, None),
                ("Report", None, 9000, 7200, None, None),
            ]),
            &[Some(1), Some(1)],
        );
        assert_eq!(
            artifact_of(repr).html,
            "<p>Annual Report</p>
"
        );
    }

    /// **A run painted over a copy of itself is one run here too** (decision #110), counted under
    /// Markdown's code, and a copy is no tail of the word it copies.
    #[test]
    fn a_run_painted_over_a_copy_of_itself_is_written_once() {
        let placed = |runs: &[(&'static str, i64, i64)]| {
            let specs: Vec<_> = runs
                .iter()
                .map(|&(t, x, y)| (t, None, x, y, Some(3200), None))
                .collect();
            artifact_of(repr_of_placed(&specs))
        };
        let a = placed(&[
            ("Report", 7200, 7200),
            ("Report", 7230, 7230),
            ("Next", 7200, 9600),
        ]);
        assert_eq!(a.html, "<p>Report</p>\n<p>Next</p>\n");
        assert!(a.coverage.balances());
        assert!(a
            .coverage
            .dropped
            .iter()
            .any(|b| b.code == crate::markdown::OVERPRINTED_RUN_DROPPED
                && (b.chars, b.nodes) == (6, 1)));
        let a = placed(&[
            ("develop-", 7200, 7200),
            ("develop-", 7200, 7230),
            ("ment", 7200, 9600),
        ]);
        assert_eq!(a.html, "<p>develop-</p>\n<p>ment</p>\n");
    }

    /// **A struck run is `<s>` and an underlined one `<u>`** (decision #154), as in Markdown.
    #[test]
    fn struck_and_underlined_runs_are_s_and_u() {
        use crate::markdown::tests::with_marks;
        let a = artifact_of(with_marks(styled_line(), &[0, 1, 2], &[6]));
        assert!(
            a.html
                .contains("<p><s>Total revenue</s> rose <u>sharply</u></p>"),
            "{}",
            a.html
        );
    }

    /// **A superscript and a subscript are `<sup>` and `<sub>`** (decision #40), as in Markdown.
    #[test]
    fn superscript_and_subscript_runs_are_sup_and_sub() {
        use crate::Script::{Subscript, Superscript};
        let a = artifact_of(with_scripts(
            styled_line(),
            &[(2, Superscript), (6, Subscript)],
        ));
        assert!(
            a.html
                .contains("<p>Total <sup>revenue</sup> rose <sub>sharply</sub></p>"),
            "{}",
            a.html
        );
    }

    /// **One element's runs are one `<p>` across its marked-content sequences** (decision #84), as
    /// they are one block in Markdown — counted, with each run's seam still addressable — and
    /// two elements are two. The paragraph goes on in the sequence it joined, and takes its line
    /// with it onto the next line.
    #[test]
    fn one_elements_runs_are_one_paragraph() {
        let p = |mcid, element| tagged_in(mcid, &["Document", "P"], Some(element));
        let one = |second: u32| {
            artifact_of(repr_of_placed(&[
                ("Total", p(1, 9), 7200, 7200, Some(1000), None),
                (" ", p(2, 9), 8200, 7200, Some(200), None),
                ("revenue", p(3, 9), 8400, 7200, Some(1400), None),
                ("rose", p(4, second), 7200, 5800, Some(800), None),
            ]))
        };
        let a = one(9);
        assert!(a.html.contains("<p>Total revenue\nrose</p>"), "{}", a.html);
        let joins = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == crate::markdown::BLOCK_ELEMENT_RUN_JOINS)
            .map_or(0, |e| e.count);
        assert_eq!(joins, 2);
        let two = one(10).html;
        assert!(two.contains("<p>Total revenue</p>\n<p>rose</p>"), "{two}");

        let word = artifact_of(repr_of_placed(&[
            ("Tot", p(1, 9), 7200, 7200, Some(600), None),
            ("al", p(2, 9), 7800, 7200, Some(400), None),
        ]));
        assert!(word.html.contains("<p>Total</p>"), "{}", word.html);
        assert!(word
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source)
            .all(|s| s.node_ids.len() == 1));

        let same = artifact_of(repr_of_placed(&[
            ("Total", p(1, 9), 7200, 7200, Some(1000), None),
            (" ", p(2, 9), 8200, 7200, Some(200), None),
            ("perfor-", p(3, 9), 8400, 7200, Some(1400), None),
            ("mance", p(3, 9), 7200, 5800, Some(1000), None),
        ]));
        assert!(
            same.html.contains("<p>Total perfor- mance</p>"),
            "{}",
            same.html
        );

        let at = |mcid| tagged_in(mcid, &["Document", "P"], None);
        let moved = artifact_of(repr_of_placed(&[
            ("Total", at(1), 7200, 7200, Some(1000), None),
            ("rose", at(1), 7200, 5800, Some(800), None),
            (" ", at(2), 8000, 5800, Some(200), None),
            ("sharply", at(3), 8200, 5800, Some(1400), None),
        ]));
        assert!(
            moved.html.contains("<p>Total rose sharply</p>"),
            "{}",
            moved.html
        );
        // One sequence's line break, and a join along the line that no element licenses.
        let count = |code: &str| {
            moved
                .coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map_or(0, |e| e.count)
        };
        assert_eq!(count(crate::markdown::MCID_RUN_JOINS), 1);
        assert_eq!(count(crate::markdown::BASELINE_RUN_JOINS_SPACED), 1);
    }

    /// **An element's next line keeps its line break** (decision #126), as in Markdown: a heading
    /// stays on one line, a bold line its column wrapped stays one span, and a line Markdown would
    /// read as a block of its own stays on the line above, so the two projections agree.
    #[test]
    fn an_elements_next_line_keeps_its_line_break() {
        let p = |mcid| tagged_in(mcid, &["Document", "P"], Some(9));
        let resume = artifact_of(with_styles(
            repr_of_placed(&[
                ("Designation: ", p(12), 7200, 7200, Some(1300), None),
                ("Relationship Manager", p(13), 8500, 7200, Some(2200), None),
                ("Company: ICICI Bank", p(14), 7200, 5800, Some(2000), None),
            ]),
            &[1],
            &[],
        ));
        assert!(
            resume.html.contains(
                "<p>Designation: <strong>Relationship Manager</strong>\nCompany: ICICI Bank</p>"
            ),
            "{}",
            resume.html
        );
        assert!(resume.coverage.balances());

        let h = |mcid| tagged_in(mcid, &["Document", "H1"], Some(9));
        let heading = artifact_of(repr_of_placed(&[
            ("Annual report", h(1), 7200, 7200, Some(2600), None),
            ("for 2025", h(2), 7200, 5800, Some(1600), None),
        ]));
        assert!(
            heading.html.contains("<h1>Annual report for 2025</h1>"),
            "{}",
            heading.html
        );
        let opened = artifact_of(with_inferred_headings(
            repr_of_placed(&[
                ("Annual report", p(1), 7200, 7200, Some(2600), None),
                ("for 2025", p(2), 7200, 5800, Some(1600), None),
                ("and 2026", p(3), 7200, 4400, Some(1600), None),
            ]),
            &[0],
        ));
        assert!(
            opened
                .html
                .contains("<h1>Annual report for 2025 and 2026</h1>"),
            "{}",
            opened.html
        );

        let two = |a: &'static str, b: &'static str, bold: &[usize]| {
            artifact_of(with_styles(
                repr_of_placed(&[
                    (a, p(1), 7200, 7200, Some(2000), None),
                    (b, p(2), 7200, 5800, Some(2000), None),
                ]),
                bold,
                &[],
            ))
            .html
        };
        for (a, b, bold, want) in [
            (
                "Company: ICICI Bank",
                "Relationship Manager",
                &[1][..],
                "<p>Company: ICICI Bank\n<strong>Relationship Manager</strong></p>",
            ),
            (
                "Contact the Funds Service Center at",
                "JPMorgan Funds for a prospectus.",
                &[0, 1][..],
                "<p><strong>Contact the Funds Service Center at JPMorgan Funds for a prospectus.</strong></p>",
            ),
            (
                "Designation:",
                "Duration:",
                &[0, 1][..],
                "<p><strong>Designation:</strong>\n<strong>Duration:</strong></p>",
            ),
            (
                "Building resilience",
                "across markets",
                &[0, 1][..],
                "<p><strong>Building resilience across markets</strong></p>",
            ),
            (
                "Experience",
                "- Led a team",
                &[][..],
                "<p>Experience - Led a team</p>",
            ),
        ] {
            let html = two(a, b, bold);
            assert!(html.contains(want), "{html}");
        }
        // A marker its runs cut along the line is read whole (review of decision #126).
        let split = artifact_of(repr_of_placed(&[
            ("Experience", p(1), 7200, 7200, Some(2000), None),
            ("1", p(2), 7200, 5800, Some(500), None),
            (". Led a team", p(3), 7700, 5800, Some(2000), None),
        ]))
        .html;
        assert!(split.contains("<p>Experience 1. Led a team</p>"), "{split}");
    }

    /// **A tagged title's lines read on into one `<strong>`** (decision #85), as in Markdown, and
    /// the line break is counted as #81's is.
    #[test]
    fn a_tagged_titles_lines_read_on() {
        const P: &[&str] = &["Document", "Sect", "P"];
        let a = artifact_of(tagged_lines_repr(&[
            ("Building resilience", (7200, 6300, 15000, 7300), true, P),
            ("across markets", (7200, 7400, 13000, 8400), true, P),
        ]));
        assert!(
            a.html
                .contains("<p><strong>Building resilience across markets</strong></p>"),
            "{}",
            a.html
        );
        let joins = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == crate::markdown::LAYOUT_UNIT_LINE_JOINS)
            .map_or(0, |e| e.count);
        assert_eq!(joins, 1);
    }

    /// **A mark set right after a bold run stays inside its `<strong>`** (decision #83), and closes
    /// it before a letter that follows directly, as the Markdown projection places `**`.
    #[test]
    fn a_mark_after_a_bold_run_stays_in_its_strong() {
        let html = |words: &[&str]| artifact_of(with_styles(line_of_words(words), &[0], &[])).html;
        assert!(html(&["Total", "?", " ", "rose"]).contains("<p><strong>Total?</strong> rose</p>"));
        assert!(html(&["Total", "-", "rose"]).contains("<p><strong>Total</strong>-rose</p>"));
    }

    /// **The same spans in HTML** (decision #38): `<strong>` and `<em>`, closed before the space
    /// and before the block's own closing tag, and never inside a heading.
    #[test]
    fn bold_and_italic_runs_are_strong_and_em() {
        let a = artifact_of(with_styles(styled_line(), &[0, 2], &[6]));
        assert!(
            a.html
                .contains("<p><strong>Total revenue</strong> rose <em>sharply</em></p>"),
            "{}",
            a.html
        );
        let heading = artifact_of(with_styles(
            with_inferred_headings(repr_of_lines(&["Title", "Body"]), &[0]),
            &[0, 1],
            &[],
        ));
        assert!(
            heading
                .html
                .contains("<h1>Title</h1>\n<p><strong>Body</strong></p>"),
            "{}",
            heading.html
        );
    }

    /// Every byte of the string belongs to exactly one segment, and reconstructing them gives it
    /// back. **Law 2**, on whatever the caller built.
    fn assert_tiles(a: &HtmlArtifact) {
        let mut cursor = 0usize;
        let mut rebuilt = String::new();
        for s in &a.anchor_map.segments {
            assert_eq!(s.start, cursor, "gap or overlap at {}", s.start);
            assert!(s.end > s.start, "empty segment");
            rebuilt.push_str(&a.html[s.start..s.end]);
            cursor = s.end;
        }
        assert_eq!(cursor, a.html.len(), "the map must cover the whole string");
        assert_eq!(rebuilt, a.html);
        assert!(a.coverage.balances(), "law 4: {:?}", a.coverage);
    }

    // ---------------------------------------------------------------------------------------
    // The shape
    // ---------------------------------------------------------------------------------------

    #[test]
    fn one_run_projects_to_one_paragraph_with_the_tags_as_syntax() {
        let a = artifact_of(simple_repr());
        assert_eq!(a.html, "<p>Hello Ethos</p>\n");
        assert_tiles(&a);

        // `<p>` · `Hello Ethos` · `</p>\n` — the text is the only source in it.
        let kinds: Vec<SegmentKind> = a.anchor_map.segments.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SegmentKind::Syntax,
                SegmentKind::Source,
                SegmentKind::Syntax
            ]
        );
        assert_eq!(a.coverage.source_chars_emitted, 11);
        assert!(a.coverage.dropped.is_empty());
        // No `gfm-*` code reaches this artifact — see the module header.
        assert!(a.coverage.structural_erasures.is_empty());
    }

    #[test]
    fn a_heading_role_from_the_tree_projects_as_a_heading_element() {
        let a = artifact_of(repr_of(&[
            ("Chapter One", Some("H1")),
            ("Body text", None),
            ("Sub", Some("H3")),
        ]));
        assert_eq!(
            a.html,
            "<h1>Chapter One</h1>\n<p>Body text</p>\n<h3>Sub</h3>\n"
        );
        assert_tiles(&a);
    }

    /// **A line the reader read as a heading from its type is an `<h1>`** (decision #29) — the
    /// HTML twin of `markdown.rs`'s `a_run_the_reader_read_as_a_heading_projects_as_one`.
    #[test]
    fn an_inferred_heading_projects_as_a_level_one_heading_element() {
        let a = artifact_of(with_inferred_headings(
            repr_of(&[("Chapter One", None), ("Body text", None)]),
            &[0],
        ));
        assert_eq!(a.html, "<h1>Chapter One</h1>\n<p>Body text</p>\n");
        assert_tiles(&a);
    }

    /// **The narrowing is not optional here.** `flush_block` and the opener both write
    /// `<h{l}>` with no guard, so a level this projection accepted past six would emit `<h300>`,
    /// which is not an element — the bound lives in `heading_level` and this is what holds it
    /// there.
    #[test]
    fn every_odf_outline_level_projects_as_its_own_h_element() {
        use crate::OdfBlockKind::{Heading, Paragraph};
        let a = artifact_of(crate::markdown::tests::odf_repr_of(&[
            (Heading, Some(1)),
            (Heading, Some(2)),
            (Heading, Some(3)),
            (Heading, Some(4)),
            (Heading, Some(5)),
            (Heading, Some(6)),
            // The four that have no `<h>` element to go to. `<h300>` is not one, and neither is
            // an element for a heading whose depth the document never stated.
            (Heading, None),
            (Heading, Some(7)),
            (Heading, Some(300)),
            (Paragraph, Some(1)),
        ]));
        assert_eq!(
            a.html,
            "<h1>Text at level 1</h1>\n\
             <h2>Text at level 2</h2>\n\
             <h3>Text at level 3</h3>\n\
             <h4>Text at level 4</h4>\n\
             <h5>Text at level 5</h5>\n\
             <h6>Text at level 6</h6>\n\
             <p>Text with no level</p>\n\
             <p>Text at level 7</p>\n\
             <p>Text at level 300</p>\n\
             <p>Text at level 1</p>\n"
        );
        assert_tiles(&a);

        // **Kept, at the same count as Markdown's.** `census`'s rule is whether THIS projection
        // commits the erasure, and it commits exactly the same one — a declared heading coming out
        // as body text. Two artifacts of one document that disagreed about how many headings it
        // flattened would both be wrong to cite.
        let count = |code: &str| -> usize {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map_or(0, |e| e.count)
        };
        assert_eq!(
            count(crate::markdown::HEADING_LEVEL_UNRESOLVED),
            1,
            "the `<text:h>` that stated no level"
        );
        assert_eq!(
            count(crate::markdown::HEADING_LEVEL_UNREPRESENTABLE),
            2,
            "levels 7 and 300"
        );
        assert_eq!(
            a.coverage.structural_erasures.len(),
            2,
            "and nothing from the six that projected, nor from the paragraph: {:?}",
            a.coverage.structural_erasures
        );
    }

    /// **All six XHTML heading levels reach this projection too** (v2.2-S4).
    ///
    /// The same fact as `markdown.rs`'s `every_xhtml_heading_level_projects_at_its_own_depth`, in
    /// the other syntax, and asserting it in both is the point rather than duplication: the two
    /// rule ids are separate precisely so they *can* move apart, and only a test in each says
    /// they did not. That is the argument `an_epubs_own_heading_element_projects_as_an_h_element`
    /// already makes in `html_cli.rs` — for `h1` alone, which was the whole gap.
    ///
    /// Both projections read one `heading_level`, so before v2.2-S4 a mutation to five of its six
    /// XHTML arms went unnoticed by either. Measured: zero of ~1 300 tests failed.
    #[test]
    fn every_xhtml_heading_level_projects_as_its_own_h_element() {
        let a = artifact_of(epub_repr_of(&["h1", "h2", "h3", "h4", "h5", "h6"]));
        assert_eq!(
            a.html,
            "<h1>Text inside h1</h1>\n\
             <h2>Text inside h2</h2>\n\
             <h3>Text inside h3</h3>\n\
             <h4>Text inside h4</h4>\n\
             <h5>Text inside h5</h5>\n\
             <h6>Text inside h6</h6>\n"
        );
        assert_tiles(&a);
    }

    /// An element that merely looks like a heading is a `<p>`, in this syntax as in the other.
    #[test]
    fn an_element_that_merely_looks_like_a_heading_is_a_paragraph_element() {
        for element in ["hgroup", "h7", "H1", "header", "hr"] {
            let a = artifact_of(epub_repr_of(&[element]));
            assert_eq!(
                a.html,
                format!("<p>Text inside {element}</p>\n"),
                "`{element}` is not one of the six names HTML defines"
            );
        }
    }

    /// **No font size is read here either.** L29 is REFUSE on both projections — amended
    /// 2026-09-18: decision #29 reversed it for headings, in the reader and not here. A run the
    /// reader did not flag `inferred_heading` is a paragraph however it was drawn, which is what
    /// this still holds.
    #[test]
    fn an_untagged_run_is_a_paragraph_however_it_was_drawn() {
        let a = artifact_of(repr_of(&[("Looks like a title", None)]));
        assert_eq!(a.html, "<p>Looks like a title</p>\n");
    }

    // ---------------------------------------------------------------------------------------
    // Escaping — the three characters HTML reads as structure
    // ---------------------------------------------------------------------------------------

    /// `&`, `<` and `>` become entities, and the entity is **source** naming the run that drew it.
    ///
    /// No fixture in either corpus contains one, which is why this is a hand-built representation:
    /// a projection that left a raw `<` in text would produce a document whose structure depends
    /// on what the page happened to say.
    #[test]
    fn the_three_structural_characters_are_escaped_and_still_invert() {
        let a = artifact_of(repr_of(&[("Tom & Jerry <b> 3 > 2", None)]));
        assert_eq!(
            a.html, "<p>Tom &amp; Jerry &lt;b&gt; 3 &gt; 2</p>\n",
            "the document's own characters, encoded rather than dropped and rather than left live"
        );
        assert_tiles(&a);

        // **The census counts CHARACTERS the document drew, not the bytes the entity took.**
        // `Tom & Jerry <b> 3 > 2` is 21 characters; the escaped form is 33 bytes. Counting bytes
        // would make `emitted` exceed what the representation holds and the residue underflow.
        assert_eq!(a.coverage.source_chars_emitted, 21);
        assert_eq!(a.coverage.source_chars_in_representation, 21);
        assert_eq!(a.coverage.source_chars_dropped, 0);

        // The whole entity is inside the source segment: there is no byte of `&lt;` that is the
        // `<` the page drew, so labelling part of it syntax would name bytes no document wrote.
        let source: Vec<&str> = a
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source)
            .map(|s| &a.html[s.start..s.end])
            .collect();
        assert_eq!(source, vec!["Tom &amp; Jerry &lt;b&gt; 3 &gt; 2"]);
    }

    #[test]
    fn an_ampersand_is_escaped_once_and_not_twice() {
        let a = artifact_of(repr_of(&[("a &amp; b", None)]));
        assert_eq!(
            a.html, "<p>a &amp;amp; b</p>\n",
            "the page drew the five characters `&amp;`, so the artifact must say so rather than \
             silently agree with a reader who thinks they were an entity"
        );
        assert_tiles(&a);
    }

    /// **U+0000 is not written, and it is counted**, beside an entity (review 2026-09-26).
    ///
    /// An HTML parser drops it from text, so `<p>a\0b</p>` reads `ab`. The census counts the
    /// document's characters: four in, three written, one removed — not the entity's bytes.
    #[test]
    fn a_null_character_is_not_written_and_is_counted() {
        let a = artifact_of(repr_of(&[("a<\0b", None)]));
        assert_eq!(a.html, "<p>a&lt;b</p>\n");
        assert_tiles(&a);
        assert_eq!(a.coverage.source_chars_emitted, 3);
        let b = &a.coverage.dropped;
        assert_eq!(b.len(), 1, "{b:?}");
        assert_eq!(
            (b[0].code.as_str(), b[0].chars, b[0].nodes),
            (crate::markdown::NULL_CHARACTERS_NOT_PROJECTED, 1, 1)
        );
    }

    // ---------------------------------------------------------------------------------------
    // Tables — the reason this artifact exists
    // ---------------------------------------------------------------------------------------

    /// **The merge is carried, not flattened.** One `<td colspan="2">`, and the covered slot
    /// emits nothing at all.
    ///
    /// This is the whole case for a second projection. The Markdown artifact has to expand the
    /// same cell and count the slot in `gfm-span-slots-unrepresentable-v1`; here the erasure is
    /// not committed, so no such code appears on the coverage.
    #[test]
    fn a_merged_cell_becomes_one_td_with_a_colspan() {
        let a = artifact_of(repr_with_table(
            &["North", "merged span", "Total"],
            2,
            3,
            &[
                cell(0, 0, &[0]),
                spanning(0, 1, 1, 2, &[1]),
                cell(1, 0, &[2]),
            ],
        ));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<td>North</td>\n<td colspan=\"2\">merged span</td>\n</tr>\n\
             <tr>\n<td>Total</td>\n<td></td>\n<td></td>\n</tr>\n</table>\n"
        );
        assert_tiles(&a);
        assert!(
            a.coverage.structural_erasures.is_empty(),
            "HTML says what GFM could not, so it carries none of GFM's erasure codes: {:?}",
            a.coverage.structural_erasures
        );
        assert_eq!(
            a.html.matches("merged span").count(),
            1,
            "the cell's text appears once — in the origin, not again in the slot it covers"
        );
    }

    /// **A column group's head and the row that divides it are the header** (decision #99):
    /// `Sales` spanning two columns over `2024` and `2023`, `Region` beside them down both rows, are
    /// `<th>` in a `<thead>`, the rows below `<td>` in a `<tbody>`. A span the next row repeats, a
    /// row-group label set down the rows under a span, a child reaching past its head, one head of
    /// two left undivided, a table of two rows and a table with no span at all have no header.
    #[test]
    fn a_column_group_s_head_and_the_row_it_divides_are_the_header() {
        let a = artifact_of(repr_with_table(
            &["Region", "Sales", "2024", "2023", "North", "7", "9"],
            3,
            3,
            &[
                spanning(0, 0, 2, 1, &[0]),
                spanning(0, 1, 1, 2, &[1]),
                cell(1, 1, &[2]),
                cell(1, 2, &[3]),
                cell(2, 0, &[4]),
                cell(2, 1, &[5]),
                cell(2, 2, &[6]),
            ],
        ));
        assert_eq!(
            a.html,
            "<table>\n<thead>\n<tr>\n<th rowspan=\"2\">Region</th>\n<th colspan=\"2\">Sales</th>\n\
             </tr>\n<tr>\n<th>2024</th>\n<th>2023</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>North</td>\n\
             <td>7</td>\n<td>9</td>\n</tr>\n</tbody>\n</table>\n"
        );
        assert_tiles(&a);
        let none = |texts: &[&str],
                    rows: u32,
                    columns: u32,
                    cells: &[crate::markdown::tests::Cell],
                    why: &str| {
            let a = artifact_of(repr_with_table(texts, rows, columns, cells));
            assert!(!a.html.contains("<th"), "{why}: {}", a.html);
            assert!(!a.html.contains("<thead>"), "{why}: {}", a.html);
        };
        none(
            &["Parameter", "Unit", "Threshold", "V", "Hysteresis", "mV"],
            3,
            3,
            &[
                spanning(0, 0, 1, 2, &[0]),
                cell(0, 2, &[1]),
                spanning(1, 0, 1, 2, &[2]),
                cell(1, 2, &[3]),
                spanning(2, 0, 1, 2, &[4]),
                cell(2, 2, &[5]),
            ],
            "a span the next row repeats",
        );
        none(
            &["Parameter", "Unit", "Switch", "High", "m", "Low", "m"],
            3,
            3,
            &[
                spanning(0, 0, 1, 2, &[0]),
                cell(0, 2, &[1]),
                spanning(1, 0, 2, 1, &[2]),
                cell(1, 1, &[3]),
                cell(1, 2, &[4]),
                cell(2, 1, &[5]),
                cell(2, 2, &[6]),
            ],
            "a row-group label under a span",
        );
        none(
            &["Sales", "Notes", "2024", "2023 and notes", "7", "9", "x"],
            3,
            3,
            &[
                spanning(0, 0, 1, 2, &[0]),
                cell(0, 2, &[1]),
                cell(1, 0, &[2]),
                spanning(1, 1, 1, 2, &[3]),
                cell(2, 0, &[4]),
                cell(2, 1, &[5]),
                cell(2, 2, &[6]),
            ],
            "a child reaching past its head",
        );
        none(
            &[
                "Sales", "Costs", "2024", "2023", "Total", "1", "2", "3", "4",
            ],
            3,
            4,
            &[
                spanning(0, 0, 1, 2, &[0]),
                spanning(0, 2, 1, 2, &[1]),
                cell(1, 0, &[2]),
                cell(1, 1, &[3]),
                spanning(1, 2, 1, 2, &[4]),
                cell(2, 0, &[5]),
                cell(2, 1, &[6]),
                cell(2, 2, &[7]),
                cell(2, 3, &[8]),
            ],
            "one head of two left undivided",
        );
        none(
            &["Sales", "2024", "2023"],
            2,
            2,
            &[
                spanning(0, 0, 1, 2, &[0]),
                cell(1, 0, &[1]),
                cell(1, 1, &[2]),
            ],
            "two rows",
        );
        none(
            &["Region", "Sales", "North", "7", "South", "9"],
            3,
            2,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[1]),
                cell(1, 0, &[2]),
                cell(1, 1, &[3]),
                cell(2, 0, &[4]),
                cell(2, 1, &[5]),
            ],
            "no span",
        );
    }

    #[test]
    fn a_rowspan_is_carried_too_and_the_covered_slot_below_emits_nothing() {
        let a = artifact_of(repr_with_table(
            &["tall", "b", "c"],
            2,
            2,
            &[
                spanning(0, 0, 2, 1, &[0]),
                cell(0, 1, &[1]),
                cell(1, 1, &[2]),
            ],
        ));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<td rowspan=\"2\">tall</td>\n<td>b</td>\n</tr>\n\
             <tr>\n<td>c</td>\n</tr>\n</table>\n"
        );
        assert_tiles(&a);
    }

    /// **Every row is exactly as wide as the table declares**, whatever the record asked for.
    ///
    /// Found by review, on a shipped fixture. `fixtures/engine/ruled-table-overlap` declares a 2x2
    /// whose row 1 holds BOTH a `colspan: 2` cell at (1,0) and an ordinary cell at (1,1). Before
    /// the span-resolution pass, the later cell promoted the covered slot back to an origin and
    /// the row emitted three cells wide in a two-column table.
    ///
    /// GFM never had to care — it expands every merge, so the arithmetic is the same either way.
    /// A projection that USES the span has to resolve the collision, and clamping is the only
    /// answer that neither drops a cell nor widens the row.
    #[test]
    fn a_span_colliding_with_another_origin_is_clamped_rather_than_widening_the_row() {
        let a = artifact_of(repr_with_table(
            &["A", "B", "C", ""],
            2,
            2,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[1]),
                spanning(1, 0, 1, 2, &[2]),
                cell(1, 1, &[3]),
            ],
        ));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<td>A</td>\n<td>B</td>\n</tr>\n\
             <tr>\n<td>C</td>\n<td></td>\n</tr>\n</table>\n",
            "row 1 is two cells wide, and the colspan the record asked for is gone"
        );
        assert_tiles(&a);
        assert_eq!(
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == "gfm-span-slots-unrepresentable-v1")
                .map(|e| e.count),
            Some(1),
            "and the merge that could not be held is DECLARED, not silently dropped: {:?}",
            a.coverage.structural_erasures
        );
    }

    /// A span running off the grid edge is clamped too, and costs a bounded walk.
    ///
    /// `rowspan` is a `u32` on the wire. Filling the covered slots by iterating the DECLARED span
    /// rather than the part that intersects the grid made a four-byte number into minutes of CPU,
    /// on the shared plan both projections use.
    #[test]
    fn a_span_running_off_the_grid_is_clamped_and_costs_a_bounded_walk() {
        let a = artifact_of(repr_with_table(
            &["huge"],
            1,
            1,
            &[spanning(0, 0, 4_000_000_000, 4_000_000_000, &[0])],
        ));
        assert_eq!(
            a.html, "<table>\n<tr>\n<td>huge</td>\n</tr>\n</table>\n",
            "one slot exists, so the span is one slot"
        );
        assert_tiles(&a);
    }

    /// A hole the document drew is still a cell. Truncating it is the erasure A14 names.
    #[test]
    fn an_empty_trailing_row_is_not_truncated() {
        let a = artifact_of(repr_with_table(&["only"], 2, 2, &[cell(0, 0, &[0])]));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<td>only</td>\n<td></td>\n</tr>\n\
             <tr>\n<td></td>\n<td></td>\n</tr>\n</table>\n"
        );
        assert_tiles(&a);
    }

    /// **No `<th>` from what a cell says.** With no header the record declares, a header row
    /// would be invented — which is exactly what GFM forces and `gfm-row-zero-separator-v1` had to
    /// disclose. Only a column group's head over the row that divides it is one (decision #99),
    /// and a cell the record flags a header (decision #169).
    #[test]
    fn no_header_row_is_synthesized() {
        let a = artifact_of(repr_with_table(
            &["Region", "Total"],
            1,
            2,
            &[cell(0, 0, &[0]), cell(0, 1, &[1])],
        ));
        assert!(!a.html.contains("<th"), "no header claim: {}", a.html);
        assert!(!a.html.contains("<thead"), "and no header section either");
    }

    /// `repr`'s first table with the cells at `cells` (indices into its cell list) flagged a
    /// header, as a tagged `/TH` flags one (decision #167).
    fn with_header_cells(repr: &DocumentRepresentation, cells: &[usize]) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for &k in cells {
            payload.tables[0].cells[k].header = true;
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// **A cell the record flags a header is a `<th>`, and the leading rows of such cells a
    /// `<thead>`** (decision #169): a header row over the body, a row header down a column, a
    /// row of `<th>` beside a `<td>` that is no header row, a table every row of which is
    /// flagged, whose `<th>` head no body, and a header row with a hole in it.
    #[test]
    fn a_cell_the_record_flags_a_header_is_a_th() {
        let grid = repr_with_table(
            &["Name", "Dept", "Ann", "Audit", "Bob", "Tax"],
            3,
            2,
            &(0..6u32)
                .map(|i| cell(i / 2, i % 2, &[i as usize]))
                .collect::<Vec<_>>(),
        );
        let html = |cells: &[usize]| {
            let a = artifact_of(with_header_cells(&grid, cells));
            assert_tiles(&a);
            a.html
        };
        assert_eq!(
            html(&[0, 1]),
            "<table>\n<thead>\n<tr>\n<th>Name</th>\n<th>Dept</th>\n</tr>\n</thead>\n<tbody>\n\
             <tr>\n<td>Ann</td>\n<td>Audit</td>\n</tr>\n<tr>\n<td>Bob</td>\n<td>Tax</td>\n</tr>\n\
             </tbody>\n</table>\n",
            "a header row over the body"
        );
        assert_eq!(
            html(&[0, 1, 2, 4]),
            "<table>\n<thead>\n<tr>\n<th>Name</th>\n<th>Dept</th>\n</tr>\n</thead>\n<tbody>\n\
             <tr>\n<th>Ann</th>\n<td>Audit</td>\n</tr>\n<tr>\n<th>Bob</th>\n<td>Tax</td>\n</tr>\n\
             </tbody>\n</table>\n",
            "and a row header down the first column"
        );
        assert_eq!(
            html(&[0, 2, 4]),
            "<table>\n<tr>\n<th>Name</th>\n<td>Dept</td>\n</tr>\n<tr>\n<th>Ann</th>\n\
             <td>Audit</td>\n</tr>\n<tr>\n<th>Bob</th>\n<td>Tax</td>\n</tr>\n</table>\n",
            "a row with a cell no header is no header row; its flagged cell is still a `<th>`"
        );
        assert_eq!(
            html(&[0, 1, 2, 3, 4, 5]),
            "<table>\n<tr>\n<th>Name</th>\n<th>Dept</th>\n</tr>\n<tr>\n<th>Ann</th>\n\
             <th>Audit</th>\n</tr>\n<tr>\n<th>Bob</th>\n<th>Tax</th>\n</tr>\n</table>\n",
            "every row flagged: no body for a header to head"
        );
        assert!(!html(&[]).contains("<th"));

        // A row 0 holding no cell is no header row, so a flagged cell under it starts no
        // `<thead>`.
        let a = artifact_of(with_header_cells(
            &repr_with_table(&["Ann", "Bob"], 3, 1, &[cell(1, 0, &[0]), cell(2, 0, &[1])]),
            &[0],
        ));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<td></td>\n</tr>\n<tr>\n<th>Ann</th>\n</tr>\n<tr>\n<td>Bob</td>\n\
             </tr>\n</table>\n"
        );

        // A hole beside a flagged cell is no cell of its row, so the row is still a header row.
        let a = artifact_of(with_header_cells(
            &repr_with_table(
                &["Dept", "Ann", "Audit"],
                2,
                2,
                &[cell(0, 1, &[0]), cell(1, 0, &[1]), cell(1, 1, &[2])],
            ),
            &[0],
        ));
        assert_eq!(
            a.html,
            "<table>\n<thead>\n<tr>\n<th></th>\n<th>Dept</th>\n</tr>\n</thead>\n<tbody>\n\
             <tr>\n<td>Ann</td>\n<td>Audit</td>\n</tr>\n</tbody>\n</table>\n"
        );
        assert_tiles(&a);
    }

    /// **A `<thead>` holds its merges whole** (decision #169): where a flagged row's cell spans
    /// down into a row the record does not flag, the header stops above the last row a merge
    /// reaches past, and none is written where the first row's does, a merge carried from row to
    /// row among them.
    #[test]
    fn a_declared_header_stops_above_a_merge_it_would_cut() {
        let a = artifact_of(with_header_cells(
            &repr_with_table(
                &["Name", "Dept", "Audit", "Bob", "Tax"],
                3,
                2,
                &[
                    spanning(0, 0, 2, 1, &[0]),
                    cell(0, 1, &[1]),
                    cell(1, 1, &[2]),
                    cell(2, 0, &[3]),
                    cell(2, 1, &[4]),
                ],
            ),
            &[0, 1],
        ));
        assert_eq!(
            a.html,
            "<table>\n<tr>\n<th rowspan=\"2\">Name</th>\n<th>Dept</th>\n</tr>\n<tr>\n\
             <td>Audit</td>\n</tr>\n<tr>\n<td>Bob</td>\n<td>Tax</td>\n</tr>\n</table>\n"
        );
        let a = artifact_of(with_header_cells(
            &repr_with_table(
                &["Name", "Dept", "Group", "Unit", "Audit", "Bob", "Tax"],
                4,
                2,
                &[
                    cell(0, 0, &[0]),
                    cell(0, 1, &[1]),
                    spanning(1, 0, 2, 1, &[2]),
                    cell(1, 1, &[3]),
                    cell(2, 1, &[4]),
                    cell(3, 0, &[5]),
                    cell(3, 1, &[6]),
                ],
            ),
            &[0, 1, 2, 3],
        ));
        assert_eq!(
            a.html,
            "<table>\n<thead>\n<tr>\n<th>Name</th>\n<th>Dept</th>\n</tr>\n</thead>\n<tbody>\n\
             <tr>\n<th rowspan=\"2\">Group</th>\n<th>Unit</th>\n</tr>\n<tr>\n<td>Audit</td>\n\
             </tr>\n<tr>\n<td>Bob</td>\n<td>Tax</td>\n</tr>\n</tbody>\n</table>\n",
            "two rows flagged, the second's merge reaching the third: one header row"
        );
        assert_tiles(&a);

        // Two rows flagged, with a merge reaching past both: from the first row down three, or
        // from the first down into the second chained to one from the second down past it.
        let texts = ["Name", "Dept", "Unit", "Audit", "Bob", "Tax"];
        for (cells, html) in [
            (
                [
                    spanning(0, 0, 3, 1, &[0]),
                    cell(0, 1, &[1]),
                    cell(1, 1, &[2]),
                    cell(2, 1, &[3]),
                    cell(3, 0, &[4]),
                    cell(3, 1, &[5]),
                ],
                "<table>\n<tr>\n<th rowspan=\"3\">Name</th>\n<th>Dept</th>\n</tr>\n<tr>\n\
                 <th>Unit</th>\n</tr>\n<tr>\n<td>Audit</td>\n</tr>\n<tr>\n<td>Bob</td>\n\
                 <td>Tax</td>\n</tr>\n</table>\n",
            ),
            (
                [
                    spanning(0, 0, 2, 1, &[0]),
                    cell(0, 1, &[1]),
                    spanning(1, 1, 2, 1, &[2]),
                    cell(2, 0, &[3]),
                    cell(3, 0, &[4]),
                    cell(3, 1, &[5]),
                ],
                "<table>\n<tr>\n<th rowspan=\"2\">Name</th>\n<th>Dept</th>\n</tr>\n<tr>\n\
                 <th rowspan=\"2\">Unit</th>\n</tr>\n<tr>\n<td>Audit</td>\n</tr>\n<tr>\n\
                 <td>Bob</td>\n<td>Tax</td>\n</tr>\n</table>\n",
            ),
        ] {
            let a = artifact_of(with_header_cells(
                &repr_with_table(&texts, 4, 2, &cells),
                &[0, 1, 2],
            ));
            assert_eq!(a.html, html);
            assert_tiles(&a);
        }
    }

    /// **A table takes the more of its spans' header and its record's** (decision #169): the
    /// column group decision #99 reads stays two rows where the record flags only the first, and
    /// three flagged rows over a body are three.
    #[test]
    fn a_spanned_header_and_a_declared_one_combine_by_the_more() {
        let texts = [
            "Region", "Sales", "2024", "2023", "North", "7", "9", "South", "8", "6",
        ];
        let cells = [
            spanning(0, 0, 2, 1, &[0]),
            spanning(0, 1, 1, 2, &[1]),
            cell(1, 1, &[2]),
            cell(1, 2, &[3]),
            cell(2, 0, &[4]),
            cell(2, 1, &[5]),
            cell(2, 2, &[6]),
            cell(3, 0, &[7]),
            cell(3, 1, &[8]),
            cell(3, 2, &[9]),
        ];
        let grid = repr_with_table(&texts, 4, 3, &cells);
        let thead = |flagged: &[usize]| {
            let html = artifact_of(with_header_cells(&grid, flagged)).html;
            let head = html
                .split("<thead>")
                .nth(1)
                .and_then(|s| s.split("</thead>").next())
                .unwrap_or("")
                .to_string();
            head.matches("<tr>").count()
        };
        assert_eq!(thead(&[]), 2, "decision #99's alone");
        assert_eq!(thead(&[0, 1]), 2, "the first row flagged: the spans' two");
        assert_eq!(
            thead(&[0, 1, 2, 3, 4, 5, 6]),
            3,
            "three rows flagged: three"
        );
    }

    /// **A table joined across pages keeps each cell's flag** (decision #169): the second page's
    /// rows bring theirs, the repeated header left out with its row or kept as a row of `<th>`.
    #[test]
    fn a_joined_table_keeps_its_cells_flags() {
        use crate::markdown::tests::{paged_tables, staff, FIRST, SECOND};
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        // `Name` and `Dept` on both pages, and `Cy` heading its row on the second.
        let mut payload = repr.payload().clone();
        for (t, k) in [(0, 0), (0, 1), (1, 0), (1, 1), (1, 4)] {
            payload.tables[t].cells[k].header = true;
        }
        let repr = DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap();
        let a = artifact_of(repr.clone());
        assert_eq!(
            a.html,
            "<p>Staff</p>\n<table>\n<thead>\n<tr>\n<th>Name</th>\n<th>Dept</th>\n</tr>\n</thead>\n\
             <tbody>\n<tr>\n<td>Ann</td>\n<td>Audit</td>\n</tr>\n<tr>\n<td>Bob</td>\n<td>Tax</td>\n\
             </tr>\n<tr>\n<th>Cy</th>\n<td>Legal</td>\n</tr>\n</tbody>\n</table>\n\
             <p>Page 1</p>\n<p>Page 2</p>\n"
        );
        let profile = Profile::default();
        let kept = to_html_with(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.html_rule,
            ProjectionOptions {
                keep_repeated_header: true,
                ..ProjectionOptions::default()
            },
        )
        .expect("projects");
        assert!(
            kept.html.contains(
                "<tbody>\n<tr>\n<td>Ann</td>\n<td>Audit</td>\n</tr>\n<tr>\n<th>Name</th>\n\
                 <th>Dept</th>\n</tr>\n<tr>\n<td>Bob</td>\n<td>Tax</td>\n</tr>\n<tr>\n\
                 <th>Cy</th>\n<td>Legal</td>\n</tr>\n</tbody>"
            ),
            "{}",
            kept.html
        );
    }

    // ---------------------------------------------------------------------------------------
    // Lists
    // ---------------------------------------------------------------------------------------

    /// A nested `/L` becomes a `<ul>` **inside the open `<li>`**, and everything closes.
    #[test]
    fn a_nested_tagged_list_nests_and_closes() {
        let a = artifact_of(repr_of_paths(&[
            ("First", Some(&["Document", "L", "LI", "LBody"])),
            ("Second", Some(&["Document", "L", "LI", "LBody"])),
            ("Deep", Some(&["Document", "L", "LI", "L", "LI", "LBody"])),
            ("Third", Some(&["Document", "L", "LI", "LBody"])),
            ("After", None),
        ]));
        // **`First` and `Second` land in ONE item, and that is the shared guess.** Two sibling
        // `/LI`s have identical role paths, so the tree does not distinguish "the rest of this
        // item" from "the next one"; the Markdown projection joins them too, and both count it.
        assert_eq!(
            a.html,
            "<ul>\n<li>First Second<ul>\n<li>Deep</li>\n</ul>\n</li>\n\
             <li>Third</li>\n</ul>\n<p>After</p>\n"
        );
        assert_tiles(&a);
        assert_eq!(
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == "gfm-list-item-run-joins-v1")
                .map(|e| e.count),
            Some(1),
            "the join is DECLARED here, not only in the Markdown artifact — this projection \
             commits the same erasure, so it owes the same count: {:?}",
            a.coverage.structural_erasures
        );
        assert!(
            !a.coverage
                .structural_erasures
                .iter()
                .any(|e| e.code.starts_with("gfm-") && e.code.contains("span")),
            "and no TABLE erasure, because `<td rowspan>` commits none"
        );
    }

    /// **Two bodies the file numbers are two `<li>`s** (decision #128), as they are two items in
    /// Markdown; one body's runs stay one, counted as the element's join.
    #[test]
    fn two_numbered_list_bodies_are_two_items() {
        let body =
            |mcid, element| tagged_in(mcid, &["Document", "L", "LI", "LBody"], Some(element));
        let a = artifact_of(repr_of_placed(&[
            ("• First", body(4, 2795), 7200, 7200, Some(1400), None),
            ("continued", body(5, 2795), 7200, 5800, Some(1600), None),
            ("• Second", body(8, 2796), 7200, 4400, Some(1600), None),
        ]));
        assert_eq!(
            a.html,
            "<ul>\n<li>• First continued</li>\n<li>• Second</li>\n</ul>\n"
        );
        assert_tiles(&a);
        // The join one body holds is the element's, as in Markdown, not the guess.
        let count = |code: &str| {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map_or(0, |e| e.count)
        };
        assert_eq!(count(crate::markdown::GFM_LIST_ITEM_RUN_JOINS), 0);
        assert_eq!(count(crate::markdown::BLOCK_ELEMENT_RUN_JOINS), 1);
    }

    /// **A body that reads on at the top of the next column stays in its `<li>`** (decision #128),
    /// as it does in Markdown.
    #[test]
    fn a_body_that_reads_on_stays_in_its_item() {
        let body =
            |mcid, element| tagged_in(mcid, &["Document", "L", "LI", "LBody"], Some(element));
        let a = artifact_of(repr_of_placed(&[
            (
                "• Observations made from",
                body(4, 95),
                7200,
                7200,
                Some(4000),
                None,
            ),
            (
                "a viewing platform.",
                body(9, 100),
                30000,
                2000,
                Some(3000),
                None,
            ),
        ]));
        assert_eq!(
            a.html,
            "<ul>\n<li>• Observations made from a viewing platform.</li>\n</ul>\n"
        );
        assert_tiles(&a);
    }

    /// **The tags balance and nest, on every depth sequence the tree can produce.**
    ///
    /// Found by review. The first `ListState` tracked one `item_open` flag and assumed closing an
    /// inner `<ul>` always lands inside a parent `<li>`. A tree that SKIPS a depth breaks that —
    /// `Document/L/L/LI/LBody` is depth 1 with no depth-0 item before it — and the projection
    /// emitted `</li>` for a level that never opened one.
    #[test]
    fn the_list_tags_balance_on_every_depth_sequence() {
        /// Every tag this projection writes, matched against its closer in order.
        fn balanced(html: &str) -> bool {
            let mut stack: Vec<&str> = Vec::new();
            let mut rest = html;
            while let Some(at) = rest.find('<') {
                rest = &rest[at + 1..];
                let Some(end) = rest.find('>') else {
                    return false;
                };
                let (tag, after) = (&rest[..end], &rest[end + 1..]);
                rest = after;
                // `td colspan="2"` closes as `td`, so the name is the first word.
                let name = tag.split_whitespace().next().unwrap_or("");
                match name.strip_prefix('/') {
                    Some(close) if stack.pop() != Some(close) => return false,
                    Some(_) => {}
                    None => stack.push(name),
                }
            }
            stack.is_empty()
        }

        // **The checker checks.** A balance assertion that cannot fail would make every case below
        // pass for free, so it is pointed at the exact shape this test exists to catch: the stray
        // `</li>` the old single-flag `ListState` emitted for a level that never opened one.
        assert!(balanced("<ul>\n<li>x</li>\n</ul>\n"));
        assert!(
            !balanced("<ul>\n<ul>\n<li>x</li>\n</ul>\n</li>\n</ul>\n"),
            "the balance checker must reject a stray `</li>`"
        );

        let path_at = |depth: usize| -> Vec<&'static str> {
            let mut p = vec!["Document"];
            for _ in 0..=depth {
                p.push("L");
                p.push("LI");
            }
            p.push("LBody");
            p
        };

        // Includes the sequences that used to fail: a first item below depth 0, a jump of two, and
        // a descent from a skipped level.
        for depths in [
            vec![0usize],
            vec![0, 1, 0],
            vec![0, 0],
            vec![1],
            vec![0, 2],
            vec![2, 0],
            vec![0, 2, 0],
            vec![1, 0],
            vec![0, 1, 1, 0],
            vec![2],
            vec![3, 1],
        ] {
            let owned: Vec<Vec<&str>> = depths.iter().map(|d| path_at(*d)).collect();
            let specs: Vec<(&str, Option<&[&str]>)> =
                owned.iter().map(|p| ("item", Some(p.as_slice()))).collect();
            let a = artifact_of(repr_of_paths(&specs));
            assert!(
                balanced(&a.html),
                "depths {depths:?} produced unbalanced HTML: {}",
                a.html
            );
            assert_eq!(
                a.html.matches("<ul>").count(),
                a.html.matches("</ul>").count(),
                "depths {depths:?}: {}",
                a.html
            );
            assert_eq!(
                a.html.matches("<li>").count(),
                a.html.matches("</li>").count(),
                "depths {depths:?}: {}",
                a.html
            );
            assert_tiles(&a);
        }
    }

    /// An untagged document grows no list, exactly as in Markdown.
    #[test]
    fn an_untagged_bullet_glyph_is_not_a_list() {
        let a = artifact_of(repr_of(&[("- Not a list item", None)]));
        assert_eq!(a.html, "<p>- Not a list item</p>\n");
        assert!(!a.html.contains("<ul>"));
    }

    /// A list left open at the end of the document is closed by the projection, not by the reader.
    #[test]
    fn a_list_at_the_end_of_the_document_is_closed() {
        let a = artifact_of(repr_of_paths(&[(
            "Only",
            Some(&["Document", "L", "LI", "LBody"]),
        )]));
        assert_eq!(a.html, "<ul>\n<li>Only</li>\n</ul>\n");
        assert_tiles(&a);
    }

    // ---------------------------------------------------------------------------------------
    // The hyphen join — the same rule, called rather than copied
    // ---------------------------------------------------------------------------------------

    /// Decision #160, from the same predicate.
    #[test]
    fn a_line_end_hyphen_drawn_as_its_own_run_closes_its_word_up_here_too() {
        use crate::markdown::tests::{lone_hyphen_lines, LONE_HYPHEN, LONE_HYPHEN_MCIDS};
        for mcids in [LONE_HYPHEN_MCIDS, &[]] {
            let a = artifact_of(lone_hyphen_lines(LONE_HYPHEN, mcids));
            assert_eq!(a.html, "<p>the observer models fit the data.</p>\n");
            assert_tiles(&a);
            let b = a
                .coverage
                .dropped
                .iter()
                .find(|b| b.code == HYPHENATION_REJOIN_DROPPED)
                .expect("the removed hyphen is a named bucket");
            assert_eq!((b.chars, b.nodes), (1, 1));
        }
        // Out of a heading, onto an open paragraph only.
        let heading =
            with_inferred_headings(lone_hyphen_lines(LONE_HYPHEN, LONE_HYPHEN_MCIDS), &[0]);
        let a = artifact_of(heading);
        assert!(
            a.coverage
                .dropped
                .iter()
                .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
            "{:?}",
            a.html
        );
        // Nor into a list item it would open.
        use crate::markdown::tests::{unit_lines, INFER_LISTS, LONE_HYPHEN_ITEMS};
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let a = to_html_with(
            &unit_lines(LONE_HYPHEN_ITEMS),
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            INFER_LISTS,
        )
        .expect("projects");
        assert!(a.html.contains("<li>a) first</li>"), "{:?}", a.html);
        assert!(
            a.coverage
                .dropped
                .iter()
                .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
            "{:?}",
            a.html
        );
    }

    #[test]
    fn a_hyphen_at_a_line_end_is_joined_here_too_and_counted_once() {
        let a = artifact_of(repr_of_lines(&["hyphen-", "ated"]));
        assert_eq!(a.html, "<p>hyphenated</p>\n");
        assert_tiles(&a);

        let joined = a
            .anchor_map
            .segments
            .iter()
            .find(|s| s.kind == SegmentKind::Source)
            .expect("a source segment");
        assert_eq!(
            joined.node_ids.len(),
            2,
            "the joined bytes came from two runs, and the map says so on this artifact too"
        );
        let b = a
            .coverage
            .dropped
            .iter()
            .find(|b| b.code == "hyphenation-rejoin-dropped-v1")
            .expect("the removed hyphen is a named bucket here as well");
        assert_eq!((b.chars, b.nodes), (1, 1));
    }

    /// The same refusals, because it is the same predicate — not a second copy of it.
    #[test]
    fn a_hyphen_inside_a_line_is_not_joined_here_either() {
        let a = artifact_of(repr_of(&[("non-", None), ("escr", None)]));
        assert_eq!(a.html, "<p>non-</p>\n<p>escr</p>\n");
        assert!(!a.html.contains("nonescr"));
        assert_tiles(&a);
    }

    // ---------------------------------------------------------------------------------------
    // The artifact
    // ---------------------------------------------------------------------------------------

    #[test]
    fn a_hand_edited_artifact_is_refused_on_validate() {
        let mut a = artifact_of(simple_repr());
        a.coverage.source_chars_emitted += 1;
        assert!(
            a.validate().is_err(),
            "an unbalanced census is the failure this type exists to make visible"
        );
    }

    #[test]
    fn the_two_projections_account_for_the_same_characters() {
        let repr = repr_of_lines(&["hyphen-", "ated"]);
        let html = artifact_of(repr.clone());
        let profile = Profile::default();
        let md = crate::to_markdown(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.markdown_rule,
        )
        .expect("projects");

        // **The same census, from the same function.** Two artifacts of one document that
        // disagreed about how many characters it contains would make both unciteable.
        assert_eq!(
            html.coverage.source_chars_in_representation,
            md.coverage.source_chars_in_representation
        );
        assert_eq!(
            html.coverage.source_chars_emitted,
            md.coverage.source_chars_emitted
        );
        assert_eq!(html.coverage.dropped, md.coverage.dropped);
    }

    /// **Two runs on different pages never abut here either** (CodeRabbit on PR #89).
    ///
    /// `-v12` requires the two projections to move together, and the HTML half of the same-page
    /// guard had no test: deleting it left the whole suite green while HTML emitted
    /// `<li>Firstword</li>` and Markdown emitted `- First word`. Same fixture as
    /// `two_runs_on_different_pages_do_not_abut`, so the two cannot drift apart.
    #[test]
    fn two_runs_on_different_pages_do_not_abut_in_html() {
        let profile = Profile::default();
        let repr = crate::markdown::tests::cross_page_list_repr();
        let html = to_html_with(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.html_rule,
            ProjectionOptions::default(),
        )
        .expect("projects");
        assert_eq!(
            html.html, "<ul>\n<li>First word</li>\n</ul>\n",
            "runs on different pages must not join as one word, and the item must survive"
        );
        assert!(html.coverage.balances());
    }

    /// **The off-page rule is this projection's too, and by default.** `html-blocks-v21` moves
    /// with `markdown-blocks-v21` for it, so review of decision #204 was right that every test of
    /// it lived in `markdown.rs` while the id moved here on trust.
    ///
    /// It also pins the two projections to the same answer: what one leaves out, the other does.
    #[test]
    fn off_page_text_is_left_out_of_the_html_projection_too() {
        use crate::markdown::tests::{off_page_at, tagged_at};
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let repr = off_page_at(
            &repr_of_placed(&[
                ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
                ("ELSEWHERE ", tagged_at(1), 8800, 7200, Some(2800), None),
                ("now", tagged_at(1), 11600, 7200, Some(1200), None),
            ]),
            &[1],
        );
        let html = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            ProjectionOptions::default(),
        )
        .expect("projects");
        assert_eq!(html.html, "<p>Pay now</p>\n");
        assert!(html.coverage.balances());

        let md = crate::to_markdown_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.markdown_rule,
            ProjectionOptions::default(),
        )
        .expect("projects");
        assert_eq!(html.coverage.dropped, md.coverage.dropped);

        let kept = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            ProjectionOptions {
                keep_off_page: true,
                ..ProjectionOptions::default()
            },
        )
        .expect("projects");
        assert!(kept.html.contains("ELSEWHERE"));
    }

    /// **Flagged text goes on request, as in Markdown, under the same count** (decision #139):
    /// out of the paragraph, which goes on, and out of its table cell; the default is `to_html`
    /// byte for byte.
    #[test]
    fn flagged_text_is_left_out_on_request_and_counted() {
        use crate::markdown::tests::{flagged_at, tagged_at};
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let options = ProjectionOptions {
            drop_flagged: true,
            ..ProjectionOptions::default()
        };
        let both = |repr: &DocumentRepresentation| {
            let html = to_html_with(
                repr,
                &profile.parser_version,
                &sha,
                &profile.html_rule,
                options,
            )
            .expect("projects");
            let md = crate::to_markdown_with(
                repr,
                &profile.parser_version,
                &sha,
                &profile.markdown_rule,
                options,
            )
            .expect("projects");
            assert!(html.coverage.balances());
            assert_eq!(html.coverage.dropped, md.coverage.dropped);
            html
        };
        let repr = flagged_at(
            &repr_of_placed(&[
                ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
                ("IGNORE ", tagged_at(1), 8800, 7200, Some(2800), None),
                ("now", tagged_at(1), 11600, 7200, Some(1200), None),
            ]),
            &[1],
        );
        let plain = artifact_of(repr.clone());
        assert_eq!(
            to_html_with(
                &repr,
                &profile.parser_version,
                &sha,
                &profile.html_rule,
                ProjectionOptions::default()
            )
            .expect("projects"),
            plain
        );
        assert!(plain.html.contains("IGNORE"));
        // Decision #206: the default counts the flagged run it wrote, and the option writes none.
        let written = |a: &HtmlArtifact| {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == crate::markdown::FLAGGED_RUNS_WRITTEN)
                .map_or(0, |e| e.count)
        };
        assert_eq!(written(&plain), 1);
        let a = both(&repr);
        assert_eq!(written(&a), 0);
        assert_eq!(a.html, "<p>Pay now</p>\n");
        assert!(a
            .coverage
            .dropped
            .iter()
            .any(|b| b.code == crate::markdown::FLAGGED_TEXT_NOT_PROJECTED
                && (b.chars, b.nodes) == (7, 1)));

        let table = flagged_at(
            &repr_with_table(
                &["Name", "Alpha", "secret"],
                1,
                2,
                &[cell(0, 0, &[0]), cell(0, 1, &[1, 2])],
            ),
            &[2],
        );
        let t = both(&table);
        assert!(
            !t.html.contains("secret") && t.html.contains("Alpha"),
            "{}",
            t.html
        );

        // A visible run painted over a flagged copy of itself is written (review).
        let copy = flagged_at(
            &repr_of_placed(&[
                ("Report", None, 7200, 7200, Some(2400), None),
                ("Report", None, 7200, 7200, Some(2400), None),
            ]),
            &[0],
        );
        assert_eq!(both(&copy).html, "<p>Report</p>\n");
    }

    /// **Repeated furniture goes on request, as in Markdown, under the same count** (decision
    /// #134), and the default is `to_html` byte for byte.
    #[test]
    fn repeated_furniture_is_left_out_on_request_and_counted() {
        use crate::Furniture::{Footer, Header};
        let head = "Acme Ltd - Quarterly Report Q2 FY27";
        let repr = crate::markdown::tests::paged_repr(
            &[
                (head, 1, Some(Header)),
                ("Body one", 1, None),
                ("Page 1 of 2", 1, Some(Footer)),
                (head, 2, Some(Header)),
                ("Body two", 2, None),
                ("Page 2 of 2", 2, Some(Footer)),
            ],
            false,
        );
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let with = |options| {
            to_html_with(
                &repr,
                &profile.parser_version,
                &sha,
                &profile.html_rule,
                options,
            )
            .expect("projects")
        };
        let plain = artifact_of(repr.clone());
        assert_eq!(with(ProjectionOptions::default()), plain);
        assert_eq!(plain.html.matches(head).count(), 2);

        let options = ProjectionOptions {
            drop_furniture: true,
            ..ProjectionOptions::default()
        };
        let a = with(options);
        assert_eq!(a.html, "<p>Body one</p>\n<p>Body two</p>\n");
        assert!(a.coverage.balances());
        let md = crate::to_markdown_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.markdown_rule,
            options,
        )
        .expect("projects");
        assert_eq!(a.coverage.dropped, md.coverage.dropped);
        assert!(a
            .coverage
            .dropped
            .iter()
            .any(|b| b.code == crate::markdown::PAGE_FURNITURE_NOT_PROJECTED
                && (b.chars, b.nodes) == (92, 4)));

        // A word broken before a footer left out is not closed up with it.
        let repr = crate::markdown::tests::paged_repr(
            &[
                ("Rates may be recalcu-", 1, None),
                ("Confidential", 1, Some(Footer)),
                ("Body two", 2, None),
                ("Confidential", 2, Some(Footer)),
            ],
            false,
        );
        let a = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            options,
        )
        .expect("projects");
        assert_eq!(a.html, "<p>Rates may be recalcu-</p>\n<p>Body two</p>\n");

        // A list item does not run on across furniture left out: the list closes where the
        // furniture's paragraph closed it, so the HTML is the default's without that paragraph.
        let body = &["Document", "L", "LI", "LBody"];
        let repr = crate::markdown::tests::resealed(
            &crate::markdown::tests::paged_repr(
                &[
                    ("Acme Ltd", 1, Some(Header)),
                    ("Alpha item", 1, None),
                    ("Acme Ltd", 2, Some(Header)),
                    ("carries on", 2, None),
                ],
                true,
            ),
            |nodes| {
                nodes[1].structural_locator = tagged_in(1, body, None);
                nodes[3].structural_locator = tagged_in(2, body, None);
            },
            &[],
        );
        let plain = artifact_of(repr.clone());
        let a = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            options,
        )
        .expect("projects");
        assert_eq!(a.html, plain.html.replace("<p>Acme Ltd</p>\n", ""));
        assert_eq!(a.html.matches("<ul>").count(), 2);
    }

    /// **A table the next page goes on with is one `<table>`** (decision #142), counted as
    /// Markdown counts it, and a second page's repeat of its header row goes, as in Markdown
    /// (decision #151), unless asked to stay a row of it.
    #[test]
    fn a_table_the_next_page_goes_on_with_is_one_table_element() {
        use crate::markdown::tests::{paged_tables, staff, FIRST, SECOND};
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let with = |keep_repeated_header| {
            let options = ProjectionOptions {
                keep_repeated_header,
                ..ProjectionOptions::default()
            };
            let html = to_html_with(
                &repr,
                &profile.parser_version,
                &sha,
                &profile.html_rule,
                options,
            );
            let md = crate::to_markdown_with(
                &repr,
                &profile.parser_version,
                &sha,
                &profile.markdown_rule,
                options,
            );
            (html.expect("projects"), md.expect("projects"))
        };
        let (a, md) = with(true);
        assert_eq!(
            a.html,
            "<p>Staff</p>\n<table>\n<tr>\n<td>Name</td>\n<td>Dept</td>\n</tr>\n<tr>\n<td>Ann</td>\n\
             <td>Audit</td>\n</tr>\n<tr>\n<td>Name</td>\n<td>Dept</td>\n</tr>\n<tr>\n<td>Bob</td>\n\
             <td>Tax</td>\n</tr>\n<tr>\n<td>Cy</td>\n<td>Legal</td>\n</tr>\n</table>\n\
             <p>Page 1</p>\n<p>Page 2</p>\n"
        );
        let joins = |c: &crate::Coverage| {
            c.structural_erasures
                .iter()
                .find(|e| e.code == crate::markdown::TABLES_JOINED_ACROSS_PAGES)
                .map(|e| e.count)
        };
        assert_eq!(joins(&a.coverage), Some(1));
        assert_eq!(joins(&md.coverage), Some(1));
        assert!(a.coverage.balances());

        let (a, md) = with(false);
        assert_eq!(a.html.matches("<td>Name</td>").count(), 1);
        assert_eq!(a.coverage.dropped, md.coverage.dropped);
        assert!(a.coverage.dropped.iter().any(|b| b.code
            == crate::markdown::REPEATED_TABLE_HEADER_NOT_PROJECTED
            && (b.chars, b.nodes) == (8, 2)));
        assert!(a.coverage.balances());

        // Kept, furniture left out or not.
        let options = ProjectionOptions {
            drop_furniture: true,
            keep_repeated_header: true,
            ..ProjectionOptions::default()
        };
        let both = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            options,
        )
        .expect("projects");
        assert_eq!(both.html.matches("<td>Name</td>").count(), 2);
        assert!(both.coverage.balances());
    }

    /// **A unit opening with a marker is an `<li>`, on request** (decision #138), nested inside
    /// the open `<li>` where it stands further in, as `crate::markdown` nests it, counted alike.
    #[test]
    fn a_unit_opening_with_a_marker_is_an_li_on_request() {
        use crate::markdown::tests::{unit_lines, INFER_LISTS, MARKER_LINES};
        let repr = unit_lines(MARKER_LINES);
        let profile = Profile::default();
        let sha = profile.profile_sha256().unwrap();
        let a = to_html_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            INFER_LISTS,
        )
        .expect("projects");
        assert_eq!(
            a.html,
            "<p>Terms</p>\n<ul>\n<li>1. Payment is due within 15 days.\nLate payments carry \
             interest.<ul>\n<li>a. Notices must be in writing.</li>\n</ul>\n</li>\n<li>2. Goods \
             once sold stay sold.</li>\n</ul>\n<p>Closing words.</p>\n<ul>\n<li>• One year \
             warranty</li>\n<li>• Installation support</li>\n</ul>\n"
        );
        let md = crate::to_markdown_with(
            &repr,
            &profile.parser_version,
            &sha,
            &profile.markdown_rule,
            INFER_LISTS,
        )
        .expect("projects");
        assert_eq!(
            a.coverage.structural_erasures,
            md.coverage.structural_erasures
        );
        assert_eq!(
            artifact_of(repr.clone()).html,
            "<p>Terms</p>\n<p>1. Payment is due within 15 days.\nLate payments carry interest.</p>\n\
             <p>a. Notices must be in writing.</p>\n<p>2. Goods once sold stay sold.</p>\n\
             <p>Closing words.</p>\n<p>• One year warranty</p>\n<p>• Installation support</p>\n",
            "off, no list"
        );

        // No deeper than one under the open `<li>`, and none open after a paragraph.
        let a = to_html_with(
            &crate::markdown::tests::columns_repr(),
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            INFER_LISTS,
        )
        .expect("projects");
        assert_eq!(
            a.html,
            "<ul>\n<li>1. First</li>\n</ul>\n<p>rest</p>\n<ul>\n\
             <li>a. Set in<ul>\n<li>i. Deeper</li>\n</ul>\n</li>\n<li>2. Next column</li>\n</ul>\n"
        );

        // An item holds the rest of its unit, in whatever sequence.
        let a = to_html_with(
            &crate::markdown::tests::sequenced_item_repr(),
            &profile.parser_version,
            &sha,
            &profile.html_rule,
            INFER_LISTS,
        )
        .expect("projects");
        assert_eq!(
            a.html,
            "<ul>\n<li>• Collected via surveys\nand stored.</li>\n<li>• Kept safe.</li>\n</ul>\n\
             <p>82.65</p>\n"
        );
    }
}
