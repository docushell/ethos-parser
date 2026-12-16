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

//! Safe Markdown: a projection of the representation that stays citable (v1.1-S1, S2, S3).
//!
//! # Why a Markdown module exists here at all, after seven slices of refusing one
//!
//! `docs/01-CONTRACT.md` §12 says this contract *does not define a Markdown projection*, and gives
//! the reason — **Workbench rule 8: retrieval operates on the evidence record itself, and any
//! projection between what is ranked and what is cited is where a locator dies silently.** A
//! pipeline chunks Markdown, embeds it, ranks it, and hands the winner to a model; the model
//! quotes it; the citation then has to bind back to a run or a cell, and the Markdown threw that
//! away. Nobody notices, because the quote is real text and the answer looks right.
//!
//! The parity checklist calls that **O8 — Markdown only with the Anchor Map** — and records the
//! fallback plainly: *rule 8 prefers no projection at all.*
//!
//! v1.1 does not lift the objection. It pays it. The map is not a companion file somebody can
//! forget; it is a **field of the same artifact**, and the type will not construct without it.
//!
//! # The four laws, and where each one is enforced
//!
//! 1. **Never one without the other.** [`MarkdownArtifact`] holds `markdown` and `anchor_map`
//!    together. There is no constructor for one alone and no `--md-only` on the CLI.
//! 2. **The map total-tiles the bytes.** [`AnchorMap::new`] refuses anything that does not cover
//!    `0..markdown.len()` exactly — unsorted, overlapping, gapped, out of range, or empty against
//!    non-empty Markdown. The same check re-runs on parse, so a hand-edited file cannot smuggle a
//!    hole past the type.
//! 3. **Two segment kinds for the engine's bytes, and only two.** [`SegmentKind::Source`] inverts
//!    to node text — as read ([`crate::Node::reading_text`], decision #54);
//!    [`SegmentKind::Syntax`] is markup this exporter invented and says so. There is no
//!    "probably source" — that is a confidence field wearing a different hat (§9). A record holding
//!    a drafting model's replies adds a third, [`SegmentKind::Proposed`]: the model's text, never
//!    the engine's reading and never citable (decision #147).
//! 4. **Coverage is a census.** `emitted + dropped == in_representation`, in *characters*, with
//!    every dropped character in a named bucket carrying a count. Checklist **A14**: if something
//!    is removed, the artifact says so and says how much.
//!
//! # What v1.1-S2 added, and what it had to admit to
//!
//! S1 emitted every table character as linear text and declared the lost grid as
//! `markdown-table-structure-not-projected`. S2 projects the grid as a **GFM table** — and that
//! limitation is gone, deleted rather than reworded, because a stale limitation is acted on.
//!
//! GFM is not a table model. It has no `rowspan`, no `colspan`, and its `---` row always reads as
//! a header. So the flattening costs something on every real document, and A14 obliges the
//! artifact to say *how much* rather than footnote it. That is [`Coverage::structural_erasures`]:
//! named codes with integer counts, in the same artifact, next to the character census.
//!
//! **A separate census from the character one, deliberately.** The characters are all still there
//! — a cell's text is a concatenation of runs that are already nodes, so nothing is dropped and a
//! `tables-flattened` character bucket would read `0` and disclose nothing (S1 decision 5). What a
//! merge costs is *slots*, and what the separator row costs is a *header claim the document never
//! made*. Neither is a number of characters, so neither is counted as one.
//!
//! # What v1.1-S3 added, and the thing it costs
//!
//! One cosmetic: a word the document broke across a line comes out closed up. `hyphen-` and
//! `ated` are two runs on the page and read as one word in the export.
//!
//! **The export joins; the evidence record does not.** `extract` still emits two `Extracted` runs
//! with the hyphen verbatim — `hyphenated_line_breaks_are_not_rejoined_and_that_is_the_policy` is
//! the standing test — because a rule that tells a soft break-hyphen from a real compound one
//! ("well-known" split across lines) needs a dictionary, and this project does not guess in the
//! record. `docs/history/10-V11-SCOPE.md` §5 puts cosmetics in the export or nowhere.
//!
//! So there is a quote that reads perfectly and does not ground: **`hyphenated`**, which no
//! element of `ethos.grounding.v1` contains. That is the correct answer and not a verifier defect
//! — the page drew two words. The artifact does not leave it to be inferred: the joined bytes are
//! **one `source` segment naming both runs**, and the hyphen that is no longer in the string is a
//! named character bucket, `hyphenation-rejoin-dropped-v1`, with a count. Law 4 still balances,
//! and a consumer that wants the citable strings has them in the map.
//!
//! # The consumer's rule, in one line
//!
//! **A quote that touches a `syntax` byte is not invertible.** It may be a fine thing to show a
//! human; it is not a citation. That is mechanical, which is the whole point — on a two-node
//! document the Markdown contains `First line\n\nSecond line`, and `line\n\nSecond` is real text
//! in the Markdown that the document never drew. From the `.md` alone nothing distinguishes it
//! from a sentence the page contains.
//!
//! # What this module is not
//!
//! - **Not a second IR.** Input is [`crate::DocumentRepresentation`]. No node id is minted here; a
//!   `source` segment names ids that already exist.
//! - **Not a layout engine.** A heading is a heading because the structure tree said so. No font
//!   size is consulted anywhere in this file — checklist L29 is REFUSE.
//!   **Amended 2026-09-18 by decision #29, which reversed row 29 for headings:** a heading is also
//!   one because the PDF reader measured the type an untagged page draws, and the artifact says
//!   which (`inferred_heading`, `headings-inferred-from-type`). This file still consults no font
//!   size — it reads the reader's flag, and the reader does the measuring.
//! - **Not a verifier.** Nothing here produces a verdict (`docs/07-VERIFY-BOUNDARY.md`).

use serde::{Deserialize, Serialize};

use crate::{
    sha256_hex_bytes, ArtifactIdentity, DocumentRepresentation, EngineError, NodeKind, Sha256Hex,
};

/// The artifact type this module emits.
pub const MARKDOWN_ARTIFACT_TYPE: &str = "ethos.markdown.v1";

/// Semantic version of the artifact *shape*, independent of the parser build.
///
/// `1.1.0` at v1.1-S2: `coverage` gained `structural_erasures`. Additive, so a `1.0.0` reader
/// that ignores unknown keys still reads every field it knew — but a reader that *needs* to know
/// whether a merge was flattened can tell the two shapes apart, which is the only reason a shape
/// version exists.
///
/// `1.2.0` at decision #189: the artifact gained `source_losses`, always written.
pub const MARKDOWN_SCHEMA_VERSION: &str = "1.2.0";

/// The projection rule in force: block structure — GFM tables and tagged lists — with headings
/// from what the document declares **or, since decision #29, from the type an untagged page
/// draws**, and a word broken across a line closed up.
///
/// A versioned id for the same reason every detector has one: it decides what comes out. A run
/// that projected headings from font sizes and a run that refused to would disagree about the
/// same document, and an artifact whose hash could not tell them apart would claim a
/// comparability it lacks. **That sentence was written as the argument against inferring a
/// heading; it is now the argument for moving this id when one is inferred** — `-v8` is the id
/// under which a `#` may be the engine's reading of type rather than the author's word, and it is
/// the whole of the disclosure a Markdown artifact can carry (`docs/28-HEADINGS-SCOPE.md` §5.3).
///
/// **One value per slice that changed what comes out**, and this string is the only
/// place the current one is spelled:
///
/// | slice | value | what it did that the one before did not |
/// | --- | --- | --- |
/// | v1.1-S1 | `markdown-linear-v1` | a table's cell runs as consecutive paragraphs, no grid |
/// | v1.1-S2 | `markdown-blocks-v1` | a GFM table, and a list item from a tagged `/L` |
/// | v1.1-S3 | `markdown-blocks-v4` | a word broken across a line closed up in the export |
/// | v2.2-S0 | `markdown-blocks-v3` | an EPUB's own `<h1>`..`<h6>` projects as a heading |
/// | v2.2-S1 | `markdown-blocks-v4` | runs in one marked-content sequence become one block |
/// | v2.2-S5 | `markdown-blocks-v7` | runs the document declared nothing about join along a baseline |
/// | decision #29 S2 | `markdown-blocks-v8` | a line the reader read as a heading from its type projects as `#` |
/// | v2.4 | `markdown-blocks-v10` | an ODT or ODP `<text:h>` projects at the level it declared, and one that cannot is counted |
/// | 0.63.0 | `markdown-blocks-v11` | U+0000 is not written into a `source` segment, and is counted |
/// | 0.64.0 | `markdown-blocks-v12` | four joins that broke a word mid-line: declared pairs, the reach cap, fonts with no lone space, cells and list items |
/// | 0.65.0 | `markdown-blocks-v13` | plain body lines of one layout unit are one block, keeping their line breaks (decision #109); a run painted over a copy of itself is written once (decision #110) |
/// | decision #126 | `markdown-blocks-v14` | a tagged element's next line keeps its line break, except in a heading, on a line its column wrapped, from bold onto bold but a label, and before a line CommonMark reads as a block; two list bodies the file numbers are two items, and one body's join is no guess (decision #128); a DOCX paragraph's runs are one block, keeping its tabs and line breaks (decision #130); a raised or lowered mark stays on its line (decision #131); a DOCX heading, list item and table as the file declares them, a heading's line break one space and a list paragraph's runs one item, and a layout table — a cell of two paragraphs or more, or a nested table — written as its blocks in document order, counted as `layout-table-as-blocks-v1` (decision #136); a line's last hyphen drawn as a run of its own closes its word up (decision #160); a whole line in bold and underlined alone is `**<u>X</u>**` (decision #171) |
/// | decision #184 | `markdown-blocks-v15` | a list item is read outward from the innermost role, past a `/NonStruct`, `/Span` or `/P` that states no structure of its own: before this a tagged list projected as a list only where the producer put text in the `/Lbl`, `/LBody` or `/LI` itself, so Chrome's lists and PDF 32000-1's own `/LBody` holding a `/P` projected as paragraphs |
/// | decision #185 | `markdown-blocks-v16` | a raised or lowered mark holds its line inside a tagged element, for the two reasons it did not: a mark set in a cut of the face the document draws **once** had no measure, so the branch refused before reading any geometry and stranded the rest of the line; and where the cut was measured, the mark's rise fell between `same_line`'s tenth of a glyph and `stepped`'s whole glyph, so the clause after it was read as a new line inside the element |
/// | decision #186 | `markdown-blocks-v17` | a raised or lowered mark holds its line on a page that declares no structure too, where a run is **bold**: `script_continues` asked `body_line_continues`, whose unit filter excludes bold so that a bold line keeps its own block, and a mark off a bold line's baseline is no second line; and its own `glyph` read 0 where `pitch_reference` has no entry, collapsing the two-glyph bound, so an unmeasured run's glyph is measured from its own advance |
/// | decision #200 | `markdown-blocks-v18` | a raised or lowered mark holds its line inside an **inferred heading** too: `mark_pair_shares_a_unit` excluded a heading run, so a footnote caller inside a heading left it written as two headings, `# Results` over `# and Discussion`, where the ground truth joins the caller to the heading's own text |
/// | decision #202 | `markdown-blocks-v19` | a tagged list item is read through a `/Link` too: decision #184's wrapper set stopped at it, so a hyperlinked item was shredded — a reference whose author names each sit in a `/Link` came out as eight blocks, and a link list ejected each item's URL into a paragraph and made its description a second bullet. A census over 4,970 public documents chose the role: `/Link` stops the walk on 969 runs in 9 documents and `/Div`, which `OPEN-WORK.md` named the obvious absentee, on none |
/// | decisions #203, #204 | `markdown-blocks-v21` | text the document draws with no part of it on its page is left out and counted under `off-page-text-not-projected-v1`, while a box the page's edge merely cuts keeps its text, since a reader sees part of it. `ProjectionOptions::keep_off_page` reads the file as drawn. There is no `v20`: the rule's first form was written and superseded inside the one branch, so no published release carries that id |
///
/// **The `slice` column above disagrees with the `value` column on two rows and did so before
/// this slice** — `v1.1-S3` is listed against `-v4` and `v2.2-S0` against `-v3`. Left as found
/// rather than silently corrected, because which id shipped in which release is a fact about
/// published artifacts and belongs to `CHANGELOG.md`, not to a guess made while editing.
///
/// A document with a table comes out differently under the first two; a document with a hyphenated
/// line break comes out differently under the last two — `hyphen-\n\nated` against `hyphenated`. A
/// reader holding two artifacts must be able to see which rule produced each, and bumping the
/// parser version alone would not have said it: the projection rule is what changed.
/// `-v9` at the block-join repair: `ink_sequenced` gained a third way to accept a gap — narrower
/// than the space the font itself draws on this page. A document set with tracking drew every
/// glyph as its own run with a few centipoints between the boxes, and every letter became its own
/// block: `01030000000103` projected 944 blocks of 1.2 characters. It now projects 48. Nothing
/// else moved, and a document whose fonts draw no space at all projects byte for byte what `-v8`
/// projected. Both projection ids move together, as they did at `-v8`, because the join lives in
/// `markdown` and `html` calls it.
///
/// `-v10` at the ODF heading slice: `heading_level` gained a **fourth** source, and a declared one
/// — the `text:outline-level` an ODT or ODP `<text:h>` states. A bump rather than a new name,
/// under the test this repository applies: a new name means different evidence, and a bump means
/// the same evidence, more of it. The evidence is unchanged — the document saying *heading, level
/// two* in as many words, which is what `/H2` and `<h2>` already said — and what moved is how many
/// formats can say it. It is the same move `-v3` made when EPUB's XHTML element name became a
/// source, made now for a third vocabulary.
///
/// A document with an ODT heading comes out differently: `# Evidence, not extraction.` where it
/// projected a bare paragraph before. Everything else projects byte for byte what `-v9` projected
/// — no PDF document projects a different byte, and a `<text:h>` that stated no level still
/// projects as a paragraph, because an absent `text:outline-level` is not level one.
///
/// **`-v10` covers two slices, folded deliberately.** The second added no source and changed no
/// emitted character: a block the document called a heading that comes out as body text now
/// carries a count — [`HEADING_LEVEL_UNRESOLVED`] or [`HEADING_LEVEL_UNREPRESENTABLE`] — in
/// `coverage.structural_erasures`. The census is output, so that *is* an artifact change, and it
/// went under this id rather than a `-v11` because no release carries either half: the two are
/// one slice as far as any consumer will ever see, and an id that moves twice between tags tells
/// a reader there were two comparability boundaries when there is one.
///
/// **What that costs, recorded rather than hidden.** Between `d963edf` and the fold, `main`
/// carried a `-v10` that projected ODF headings without counting the ones it flattened, so two
/// commits in this repository's own history emit different `ethos.markdown.v1` bytes under this
/// string. That is the state `crate::html`'s header calls the one dishonesty a version id exists
/// to prevent, and it is accepted here on one fact only: **no artifact was ever published under
/// the intermediate** — no tag, no release, no distributed binary, only source. A reader
/// comparing two artifacts in the wild cannot meet both. Anyone who built `main` in that window
/// and kept the output should re-run it.
///
/// `-v11` at 0.63.0 (review 2026-09-26): U+0000 is not written. CommonMark replaces it with
/// U+FFFD and an HTML parser drops it, so a `source` segment holding one rendered as a string its
/// node does not hold; the writers drop it and the census counts it, as
/// `null-characters-not-projected-v1`. A document whose text holds no U+0000 projects byte for
/// byte what `-v10` projected, and none of the 2,163 documents measured holds one. Both ids move,
/// because `crate::html` writes through the same writer.
///
/// `-v12` (ParseBench, 2026-10-03): four joins that broke a word mid-line. A declared pair joins
/// across a gap narrower than a word gap in its font ([`ink_contiguous`]); the reach cap is twice
/// the median glyph ([`ink_reach`]); a font that draws no space alone takes a quarter of its
/// median glyph for a word gap ([`FontMeasure::word_gap`]); and two abutting runs of one table
/// cell or one list item join with no space ([`cell_runs_abut`]). Content faithfulness on that
/// corpus's 506 text documents 0.5833 -> 0.6447, and opendataloader-bench NID 0.8810 -> 0.8849.
/// Both ids move.
///
/// `-v12` also writes bold and italic where a run's font declares them (decision #38, rule 9 of
/// [`to_markdown`]), on ParseBench semantic formatting 0.0970 -> 0.3487. Folded into `-v12` rather
/// than moved to `-v13` on `-v11`'s precedent: no release, tag or binary carries `-v12` yet. So
/// are the inferred heading's level (`##` past level 1) and the join of a layout unit's lines
/// ([`LAYOUT_UNIT_LINE_JOINS`]), both decision #38, and `<sup>`/`<sub>` around a run set as a
/// superscript or a subscript (decision #40), for the same reason. And so is reading a line set
/// skewed as one line ([`same_line`]): a baseline that moves less than a tenth of the font's median
/// glyph from the run before it — ParseBench content faithfulness 0.6613 -> 0.6627, its
/// `text_simple__parish` from one block per run to its sentences. And so is measuring a font that
/// draws only spaces by the spaces it draws ([`pitch_reference`]), so a space Word sets in a font
/// of its own carries the line — ParseBench semantic formatting 0.4296 -> 0.4310 with no document
/// down, content faithfulness unchanged at 0.6633, opendataloader-bench byte-identical. And so is
/// joining a label's next line where its column wrapped it ([`wrapped_labels`], decision #48) —
/// semantic formatting 0.4310 -> 0.4347 with no document down, opendataloader-bench byte-identical.
/// And so are decision #65's two joins: a label's lines in one block ([`label_line_continues`])
/// and a heading's section number joined to the title it opens across the gap between them
/// ([`heading_number_continues`], [`HEADING_NUMBER_JOINS`]) — semantic formatting 0.4402 -> 0.4512
/// and content faithfulness 0.6695 -> 0.6700 with no page down, opendataloader-bench MHS 0.5854 ->
/// 0.5872. And so is decision #68's: the runs of one layout unit on one line take the gap between
/// them as one space ([`unit_gap_continues`], [`LAYOUT_UNIT_GAP_JOINS`]), where a page placed its
/// words by moving its pen — semantic formatting 0.4512 -> 0.4572 with no page down, content
/// faithfulness 0.6700 -> 0.6696, opendataloader-bench MHS 0.5872 -> 0.5895. And so is decision
/// #81's: a bold line of body text continues the bold line above it in its layout unit where its
/// column wrapped it ([`wrapped_labels`], [`unit_continues`]), one span a reader keyed by the
/// phrase finds — semantic formatting 0.4603 -> 0.4646 with no page down, content faithfulness
/// unchanged at 0.6716 with thirteen pages down by at most 0.0023, a trade the owner took,
/// opendataloader-bench NID one document up. And so is decision #83's: a mark — a run of
/// punctuation alone, in no style of its own — set right after a bold run stays inside the span
/// unless a letter or a digit follows it directly ([`Emphasis`]) — semantic formatting 0.4732 ->
/// 0.4771 with no page down, content faithfulness unchanged on every page. And so is decision
/// #84's: on a tagged page the runs one block element holds — a paragraph, a heading, a list item,
/// a cell, which the reader names since `struct-tree-v3` — are one block across the
/// marked-content sequences they cite, and the children of one kind of element join along one line
/// as an untagged page's runs do ([`sequence_join`], [`BLOCK_ELEMENT_RUN_JOINS`]); Word's export,
/// which opens a sequence at every change of style and at every line, projected a block per change
/// — semantic formatting 0.4771 -> 0.4819 with one page down, content faithfulness 0.6716 ->
/// 0.6737 with thirty-one pages down by at most 0.018, a trade the owner took. And so is decision
/// #85's: on a tagged page, which carries no layout units, a bold line continues the bold line above
/// it where both are children of one kind of element and it opens lowercase, or #81's test says
/// the column wrapped it, measured by the body lines straight below ([`wrapped_labels`]) —
/// semantic formatting 0.4819 -> 0.4848 with no page down, content faithfulness unchanged at 0.6737
/// with ten pages down by at most 0.006, a trade the owner took, opendataloader-bench NID six
/// documents up. And so is decision #94's: on a tagged page the heading rule reads, a heading's
/// next line of its level under one parent element, set straight below it within its height and
/// over it, continues it, as a layout unit's heading lines are one heading, and labels there join
/// under one parent element only ([`wrapped_labels`]). And so is decision #98's: a section number
/// set beside its title in a size or a weight of its own — a bold `5` before a heading `Fund
/// Type`, a display `2.1` before a smaller heading — takes it as decision #65's number takes a
/// title on its own line, where it stands out and the title opens just after it
/// ([`heading_number_continues`], [`NUMBER_TITLE_GAP_HEIGHTS`]) — semantic formatting 0.5100 ->
/// 0.5127 and content faithfulness 0.6738 -> 0.6739 with no page down, opendataloader-bench
/// byte-identical.
///
/// `-v13` (decision #109, 2026-11-04): plain body lines of one layout unit are one
/// block, keeping their line breaks ([`body_line_continues`]), and a word a line broke closes up
/// inside it. ParseBench content faithfulness 0.6746 -> 0.6747, 5 pages up and 29 down by at most
/// 0.0085, each on the scorer's rule against unexpected sentences with no rule on words moving;
/// semantic formatting, tables and charts unchanged on every page; opendataloader-bench four
/// documents up and none down. And so is decision #110's: a run painted over what the page already
/// painted is written once ([`overprinted_runs`]), and the census counts it. And so is decision
/// #111's: a run with no reach goes on along its baseline from a space it ends with
/// ([`unit_gap_continues`]).
///
/// `-v14` (decision #126): on a tagged page a run that opens its block element's next line keeps
/// the line break ([`element_next_line`]), where `-v13` wrote one space, so a resume Chromium
/// tagged a line at a time reads a field a line. One space still in a heading, on a line its column
/// wrapped ([`wrapped_labels`]), from a bold run onto a bold run unless the second is a label
/// ending in `:`, so a bold paragraph its column wrapped stays one span, and before a line
/// CommonMark reads as a block of its own ([`opens_block_syntax`]). Any other span — italic, a
/// script — now closes at the line's end and opens again on the next: `*a*` and `*b*` on two
/// lines where `-v13` wrote `*a b*`. An untagged page projects byte for byte what `-v13`
/// projected. Both ids move. And so is decision #128's, folded in: a list body run whose element
/// the file numbers, after a body another number holds, opens the next item ([`ListRole`]), where
/// `-v13` joined every body run at one depth into one item. A body set no lower than the open
/// run's line goes on from a marker drawn in the `/LI` itself, as from its `/Lbl`, and where it
/// reads on — opening lowercase with no label of its own ([`list_role_at`]) — as a column break
/// carries a bullet into a new `/LBody`. A join inside one numbered element counts as
/// [`BLOCK_ELEMENT_RUN_JOINS`], no longer as [`GFM_LIST_ITEM_RUN_JOINS`]' guess. And so is decision
/// #130's: a DOCX paragraph's runs are one block, joined with the tab, line break or space the
/// paragraph holds between them or with nothing ([`paragraph_seam`]), and a tab or a line break
/// inside a run is kept ([`projected_text`]), where `-v13` wrote each run as a block and either as
/// a space. A PDF projects byte for byte as before. And so is decision #131's: on an untagged page a
/// run set as a superscript or a subscript, and the run after one, goes on along the line of the
/// run before it with nothing between them, or one space where the page drew one
/// ([`script_continues`]), where `-v13` wrote a line break either side of a mark inside a line,
/// and emphasis stays open where only the script changes between two runs with nothing between.
/// And so is decision #142's: a table the next page goes on with is one table
/// ([`continued_tables`]), where `-v13` wrote one a page; and decision #151's: the header row
/// the next page repeats is left out of it, counted. And so is decision #169's:
/// [`GFM_ROW_ZERO_SEPARATOR`] is not counted on a table whose record declares row 0 its header,
/// not a byte of the Markdown changing. And so is decision #171's: a whole line in
/// bold and underlined alone, nothing else on it, is written `**<u>X</u>**`, the bold outside,
/// where decision #154 wrote `<u>**X**</u>`; a span on part of a line, struck, whose bold stops
/// short of its underline or whose emphasis changes inside it, or whose text holds a `*` or closes
/// with `\` keeps the underline outside.
pub const MARKDOWN_RULE_BLOCKS_V17: &str = "markdown-blocks-v17";

/// [`MARKDOWN_RULE_BLOCKS_V17`] **with a mark holding its line inside an inferred heading too**
/// (decision #200).
///
/// `mark_pair_shares_a_unit` read a heading run as no part of a mark pair, on decision #131's
/// clause that a mark set beside a heading is no line of it. The effect was not that the mark
/// stayed off the heading: the heading was **cut in two**. A bold heading carrying a footnote
/// caller after its first word projected as `# Results` and then `# and Discussion`, and a lone
/// caller became a heading of its own. The ground truth joins the caller to the heading's text, so
/// the exclusion was wrong about the documents and not only about the shape.
///
/// Nothing else moves. One parent, one layout unit, different lines and
/// [`script_continues`]'s own geometry all still hold, so a mark cannot join two different lines;
/// and `body_line_continues` — which decides whether two *lines* are one block, and which keeps a
/// bold line's own block — is untouched.
pub const MARKDOWN_RULE_BLOCKS_V18: &str = "markdown-blocks-v18";

/// [`MARKDOWN_RULE_BLOCKS_V18`] **with a tagged list item read through a `/Link` too**
/// (decision #202).
///
/// Decision #184 let [`list_role`] walk outward past `/NonStruct`, `/Span` and `/P` — a wrapper
/// that states no structure of its own — and stop at anything else, because a table cell or a
/// figure inside a list item is not the item. `/Link` was among the roles that stopped it, and a
/// hyperlinked list item is still the item: its text is the item's, not a structure beside it.
///
/// **The effect was not a missing bullet but a shredded item.** A reference list whose author
/// names each sit in their own `/Link` projected `12. Robinson, S` as a paragraph, `- .,` as a
/// bullet, `Turner, C` as a paragraph, and so on through eight blocks for one reference; a link
/// list projected each item's label as a bullet, ejected its URL into a paragraph, and made the
/// trailing description a second bullet. Both read as one item now.
///
/// **A census chose this role and refused `/Div`**, which `OPEN-WORK.md` had named the obvious
/// absentee: over 4,970 distinct public documents, `/Div` stops the walk on **no** list item,
/// while `/Link` stops it on 969 runs in 9 documents, `/L` on 265 in 4 and `/Sect` on 26 in 1.
/// The two that remain are left out deliberately — an inner `/L` is a sub-list whose own items
/// are the items, and `/Sect` is a section, which states structure of its own.
pub const MARKDOWN_RULE_BLOCKS_V19: &str = "markdown-blocks-v19";

/// [`MARKDOWN_RULE_BLOCKS_V19`] **with text the document drew with NO PART of it on its page left
/// out**, counted as [`OFF_PAGE_TEXT_NOT_PROJECTED`] and kept on request with
/// [`ProjectionOptions::keep_off_page`].
///
/// **A box the page's edge merely cuts keeps its text** (decision #204): part of it is on the
/// page, so a reader sees that part, and the geometry says which case it is —
/// [`crate::GeometryAbsence::MeasuredOffPage`] for a box with no part on the page,
/// [`crate::GeometryAbsence::MeasuredAcrossPageEdge`] for one the edge cuts. The predicate keys on
/// that absence ALONE: the `off-page-text` finding tests a run's ORIGIN, and a run whose origin
/// sits on the page can still draw every glyph it has off the page.
///
/// No run leaves the record: D4-S5 reads such a run faithfully and keeps its text and its origin,
/// so this rule answers a different question — a projection says what the PAGE says. `extract`'s
/// bytes are NOT identical, though, and an earlier draft of this comment said they were: #204's
/// new absence renames what two of the 85 pinned fixtures report, and `profile_sha256` moves with
/// the rule ids.
///
/// **Measured** on `opendataloader-bench`, for #203's form, which #204 then narrowed without
/// moving a single one of the 200 documents: 5 of them draw text off the page at all, and
/// on every one of them the projection's reading order improves — `01030000000027` 91% of its
/// characters off-page, `...028` 52%, `...031` 55%, `...029` 48%, `...030` 42%. Those five are
/// pages extracted from a wider original, which `Tm` places at a negative x against a media box
/// starting at 0, so each carries its neighbour's column; projecting it made the document say
/// roughly twice what it shows. No other document on that corpus holds an off-page run, so no
/// other document's bytes move.
///
/// **`-v21` carries decision #206 too, folded in**: [`FLAGGED_RUNS_WRITTEN`] joins
/// `coverage.structural_erasures`, and no byte of the Markdown changes. Folded on `-v10`'s
/// precedent and at its cost: no release carries `-v21`, so two commits on `main` write different
/// artifact JSON under it on a document whose count is not zero.
pub const MARKDOWN_RULE_BLOCKS_V21: &str = "markdown-blocks-v21";

// -------------------------------------------------------------------------------------------
// The structural erasures GFM causes, as codes
// -------------------------------------------------------------------------------------------

/// Slots that lost a merge, because GFM has no `rowspan` or `colspan`.
///
/// A cell spanning two columns is expanded to [`crate::CellSlot`]s: the text lives in the origin
/// slot and every other slot it covered comes out **empty**. The count is the number of those
/// other slots — `rowspan × colspan - 1`, summed over the table's cells.
///
/// **Not zero, and not a character lie.** The gold declares no spans on the v1 corpus, but real
/// documents merge constantly, and the shipped Ethos ODL adapter's defect (memo §16) is exactly
/// this erasure performed silently. Here it has a number.
pub const GFM_SPAN_SLOTS_UNREPRESENTABLE: &str = "gfm-span-slots-unrepresentable-v1";

/// A GFM table's `---` row reads as a header row, and the document did not say it was one.
///
/// GFM has no headerless table: the delimiter row after row 0 is required by the grammar, and
/// every renderer draws row 0 as a header because of it. So projecting *any* table asserts
/// something about row 0.
///
/// **Not where the record declares row 0 its header** (decision #169): where a cell originates in
/// row 0 and every cell originating there carries the record's `header` flag (decision #167) —
/// a tagged `/TH`, a DOCX header row, a row a geometric rule read as its table's header — the
/// delimiter row says what the document said, and nothing is erased. The Markdown is the same
/// either way; only this count reads the flag.
///
/// **Counted once per table, not once per cell in row 0.** The erasure is one claim — *this
/// table has a header* — made once about one table. Counting its cells would make a wide table
/// look like a worse lie than a narrow one, when both told exactly one.
pub const GFM_ROW_ZERO_SEPARATOR: &str = "gfm-row-zero-separator-v1";

/// A run two cells both claimed, emitted under the first and not the second.
///
/// Reachable, not theoretical: overlapping painted rectangles produce lattice faces claimed
/// twice, which is what `fixtures/engine/ruled-table-overlap` exists to hold. A run emitted in
/// both cells would appear **twice** in the Markdown, and the census would then count one node's
/// characters two times — the projection's one arithmetical promise, broken to make a table look
/// tidy. So the first cell in row-major order keeps it and this counts the rest.
pub const GFM_CELL_RUN_CLAIMED_TWICE: &str = "gfm-cell-run-claimed-twice-v1";

/// A cell with no slot in the GFM grid: outside the declared dimensions, or on a slot another
/// cell already originates in.
///
/// **Its runs are not erased** — they fall through to the linear pass and project as paragraphs,
/// so every character still reaches the Markdown and the census still balances. What is lost is
/// the cell's place in the grid, which is why this is counted here and not as characters.
pub const GFM_CELL_NOT_PLACED: &str = "gfm-cell-not-placed-v1";

/// A table with no grid to project — zero rows or zero columns.
///
/// Should not occur on a sealed artifact; both detectors build a lattice before they build a
/// table. Counted rather than asserted because the alternative to a count here is a panic on a
/// record this engine did not write.
pub const GFM_TABLE_NOT_PROJECTED: &str = "gfm-table-not-projected-v1";

/// A DOCX table written as the blocks it holds rather than as a grid (decision #136): a layout
/// table, which [`layout_tables`] names. Its runs project in document order, a paragraph a block,
/// a heading or a list item as outside a table, a table nested in it where it stands; the
/// representation keeps its `tables[]` record, since the file states a table. Counted once per
/// table, as [`GFM_TABLE_NOT_PROJECTED`] is.
pub(crate) const LAYOUT_TABLE_AS_BLOCKS: &str = "layout-table-as-blocks-v1";

/// Decision #136. The DOCX tables, by index in `tables[]`, that are **layout tables**: a cell holds
/// two paragraphs or more with text, or the table holds another — a DOCX table whose first run
/// lies between this one's first and last, in the same part. A Word resume laid out as a table
/// holds a name, a contact line, its headings and its jobs as paragraphs of a few cells, and a
/// grid cell is one line; a table nested in a cell, written as a grid of its own after the outer
/// one, left its heading behind. **Known limit**: a table nested in the last cell, after every run
/// of the outer table, is not seen to be nested. `at` places in `payload.nodes` each node id a
/// table's cell names.
pub(crate) fn layout_tables(
    payload: &crate::representation::RepresentationPayload,
    at: &std::collections::HashMap<&str, usize>,
) -> std::collections::BTreeSet<usize> {
    // Each DOCX table's runs, as indices in reading order: first and last.
    let spans: Vec<(usize, usize, usize)> = payload
        .tables
        .iter()
        .enumerate()
        .filter(|(_, t)| t.detection_rule == crate::TABLE_DETECTION_DOCX_V1)
        .filter_map(|(t, table)| {
            let runs = table
                .cells
                .iter()
                .flat_map(|c| &c.node_ids)
                .filter_map(|id| at.get(id.as_str()).copied());
            let first = runs.clone().min()?;
            Some((first, runs.max()?, t))
        })
        .collect();
    let mut firsts: Vec<usize> = spans.iter().map(|&(first, ..)| first).collect();
    firsts.sort_unstable();
    spans
        .iter()
        .filter(|&&(first, last, t)| {
            let holds = firsts
                .get(firsts.partition_point(|&f| f <= first))
                .is_some_and(|&f| f < last);
            holds
                || payload.tables[t].cells.iter().any(|c| {
                    let mut paragraphs = c
                        .node_ids
                        .iter()
                        .filter_map(|id| at.get(id.as_str()).map(|&i| &payload.nodes[i]))
                        .filter(|n| !n.text.trim().is_empty())
                        .filter_map(docx_paragraph);
                    paragraphs
                        .next()
                        .is_some_and(|first| paragraphs.any(|p| p != first))
                })
        })
        .map(|&(.., t)| t)
        .collect()
}

/// A table written as the rest of the one before it, where the document continues a table across
/// a page (decision #142), counted once per join. The record keeps both tables as read.
pub(crate) const TABLES_JOINED_ACROSS_PAGES: &str = "tables-joined-across-pages-v1";

/// The runs of a continuation's first row where it repeats its table's header cell for cell
/// (decision #142), left out by default (decision #151); kept, as a row of the table, on request
/// ([`ProjectionOptions::keep_repeated_header`]).
pub(crate) const REPEATED_TABLE_HEADER_NOT_PROJECTED: &str =
    "repeated-table-header-not-projected-v1";

/// The detectors whose tables may be joined across a page: those that read a grid off the page's
/// ink or its text. A tagged table is the tree's own, a chart's is read off its marks, and an
/// office table's part has no pages.
const JOINABLE_RULES: [&str; 4] = [
    "ruled-rects-",
    "stroke-ruled-",
    "unruled-align-",
    "whitespace-tracks-",
];

/// Decision #142. For each table of `tables[]`, the one it goes on from, and whether its first
/// row repeats that one's header — `None` for every table that is no continuation. **A false join is the worse failure, so every clause must hold**, and a
/// continuation that does not repeat its header stays a table of its own: nothing else on an
/// untagged page tells a table running on from a new table drawn on the same grid.
///
/// - Both are read off the page by a [`JOINABLE_RULES`] detector, each with rows and columns, the
///   second after the first in `tables[]` as in reading order, on the very next page, of the
///   same size and turn, with as many columns.
/// - Nothing lies between their runs in reading order but a running head or foot that
///   [`repeated_furniture`] reads as one — its text repeated on another page at the same side
///   and place, a folio's number read as any number — or an `/Artifact`, a run of whitespace, an
///   annotation or a form field; never an inferred heading. The running head over both pages is
///   one: the repeated furniture in the top half of each page reads the same, digits and all, and
///   so does the bottom half's but for folios, numbers one greater on the second page, as a page
///   number is — so an account, a schedule, a section or a month named in either ends the table,
///   and heads that alternate between odd and even pages keep it two. No picture, painted image
///   or figure region, stands below the first table on its page or above the second on its, but one placed at the
///   same place on another page, as a logo is.
/// - The first reaches the foot of the document's body: its bottom lies within the height of the
///   second's first row under its header — the row that did not fit — of the lowest edge any text
///   not furniture, or any table, reaches on a page of its height.
/// - On a page no author tagged, the second's first row repeats the first table's header cell for
///   cell, spans and all. Where an author's tree cites either table, only the tree may say so:
///   the second's first row is cited by the very elements, within a table row (`/TR`), that cite
///   the first table's header, as Chrome cites a header it repeats on each page.
///
/// A table of three pages goes on twice. `at` places in `payload.nodes` each node id a table's cell
/// names.
pub(crate) fn continued_tables(
    repr: &crate::DocumentRepresentation,
    at: &std::collections::HashMap<&str, usize>,
) -> Vec<Option<(usize, bool)>> {
    let payload = repr.payload();
    let tables = &payload.tables;
    let runs = |t: &crate::TableRecord| -> Vec<usize> {
        t.cells
            .iter()
            .flat_map(|c| &c.node_ids)
            .filter_map(|id| at.get(id.as_str()).copied())
            .collect()
    };
    // Each table's first and last run in reading order, and the tables in the order they open.
    let reach: Vec<Option<(usize, usize)>> = tables
        .iter()
        .map(|t| Some((runs(t).into_iter().min()?, runs(t).into_iter().max()?)))
        .collect();
    let mut order: Vec<usize> = (0..tables.len()).filter(|&t| reach[t].is_some()).collect();
    order.sort_by_key(|&t| reach[t]);
    let joinable = |t: &crate::TableRecord| {
        JOINABLE_RULES
            .iter()
            .any(|rule| t.detection_rule.starts_with(rule))
    };
    // No pair the loop below could join: everything else read here serves that loop alone.
    if !order
        .windows(2)
        .any(|p| p[0] < p[1] && joinable(&tables[p[0]]) && joinable(&tables[p[1]]))
    {
        return vec![None; tables.len()];
    }
    let pages: std::collections::BTreeMap<&crate::NodeId, &crate::representation::PageRecord> =
        payload.pages.iter().map(|p| (&p.id, p)).collect();
    let page = |id: &crate::NodeId| pages.get(id).copied();

    // What may lie between: furniture another page repeats, read as `--drop-furniture` reads it,
    // with each table's runs left to it; an `/Artifact`; whatever no projection writes as text.
    let owner: std::collections::HashMap<&str, usize> = tables
        .iter()
        .enumerate()
        .flat_map(|(t, r)| {
            r.cells
                .iter()
                .flat_map(|c| &c.node_ids)
                .map(move |id| (id.as_str(), t))
        })
        .collect();
    let repeated = repeated_furniture(repr, &owner);
    let furniture = |n: &crate::Node| {
        dropped_code(n.kind).is_some()
            || n.text.trim().is_empty()
            || (!text_run_attributes(n).is_some_and(|a| a.inferred_heading)
                && (is_page_artifact(n) || repeated.contains(n.id.as_str())))
    };
    // How low the body reaches on a page of each height: its text that is no furniture, and its
    // tables.
    let mut floor: std::collections::BTreeMap<i64, i64> = std::collections::BTreeMap::new();
    let mut lower = |height: i64, y: i64| {
        let f = floor.entry(height).or_insert(y);
        *f = (*f).max(y);
    };
    for (i, n) in payload.nodes.iter().enumerate() {
        let flagged = text_run_attributes(n).is_some_and(|a| a.furniture.is_some());
        if n.kind != NodeKind::TextRun || n.text.trim().is_empty() || flagged || is_page_artifact(n)
        {
            continue;
        }
        if let (Some((.., y1)), Some(p)) = (measured_box(repr, i), page(&n.parent)) {
            lower(p.height, y1);
        }
    }
    for t in tables {
        if let (Some(r), Some(p)) = (t.geometry.measured(), page(&t.page)) {
            lower(p.height, r.y1());
        }
    }
    // Every picture's page and box: a painted image, or a figure region.
    let mut pictures: Vec<(&crate::NodeId, crate::QRect)> = payload
        .figures
        .iter()
        .filter_map(|f| Some((&f.page, f.geometry.measured()?)))
        .collect();
    for n in &payload.nodes {
        if let crate::NativeLocator::PdfImage(image) = &n.native_locator {
            if let Some(r) = image.rect.painted() {
                pictures.push((&n.parent, r));
            }
        }
    }
    let middle = |a: i64, b: i64| a + (b - a) / 2;
    // A picture placed at the same place on another page is furniture, as a logo is.
    let mut placed: std::collections::BTreeMap<
        (i64, i64, i64, i64),
        std::collections::BTreeSet<&crate::NodeId>,
    > = std::collections::BTreeMap::new();
    for (p, r) in &pictures {
        placed
            .entry((r.x0(), r.y0(), r.x1(), r.y1()))
            .or_default()
            .insert(*p);
    }
    pictures.retain(|(_, r)| placed[&(r.x0(), r.y0(), r.x1(), r.y1())].len() < 2);
    // Each page's running head and foot: its repeated furniture in the top half and in the bottom
    // half, whitespace aside.
    let mut sides: std::collections::BTreeMap<(&crate::NodeId, bool), String> =
        std::collections::BTreeMap::new();
    for (i, n) in payload.nodes.iter().enumerate() {
        let (Some((_, y0, _, y1)), Some(p)) = (measured_box(repr, i), page(&n.parent)) else {
            continue;
        };
        if repeated.contains(n.id.as_str()) {
            let top = 2 * middle(y0, y1) < p.height;
            sides
                .entry((&n.parent, top))
                .or_default()
                .extend(n.text.chars().filter(|c| !c.is_whitespace()));
        }
    }
    // Two pages' running feet are one where they read the same but for folios: numbers that grow
    // from the first page to the next by one, as `Page 7` does to `Page 8`. A head is one only read
    // the same, digits and all, so `Schedule 1` and `Schedule 2` stay two.
    let runs_of = |s: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in s.chars() {
            match out.last_mut() {
                Some(r) if r.starts_with(|d: char| d.is_ascii_digit()) == c.is_ascii_digit() => {
                    r.push(c)
                }
                _ => out.push(c.to_string()),
            }
        }
        out
    };
    let feet_one = |a: &str, b: &str| {
        let (a, b) = (runs_of(a), runs_of(b));
        a.len() == b.len()
            && a.iter().zip(&b).all(|(x, y)| {
                x == y
                    || matches!(
                        (x.parse::<i64>(), y.parse::<i64>()),
                        (Ok(x), Ok(y)) if x.checked_add(1) == Some(y)
                    )
            })
    };
    let sides_one = |a: &crate::NodeId, b: &crate::NodeId| {
        sides.get(&(a, true)) == sides.get(&(b, true))
            && match (sides.get(&(a, false)), sides.get(&(b, false))) {
                (Some(x), Some(y)) => feet_one(x, y),
                (x, y) => x == y,
            }
    };

    // A table's first row, by column: where each cell stands and how far it reaches, its text, and
    // the author's element citing it within a table row.
    struct HeadCell {
        at: (u32, u32, u32),
        text: String,
        element: Option<crate::PdfObjectNumber>,
    }
    let head = |t: &crate::TableRecord| -> Vec<HeadCell> {
        let mut row: Vec<HeadCell> = t
            .cells
            .iter()
            .filter(|c| c.position.row == 0)
            .map(|c| HeadCell {
                at: (c.position.column, c.position.colspan, c.position.rowspan),
                text: normalize(&c.text),
                element: c
                    .node_ids
                    .first()
                    .and_then(|id| at.get(id.as_str()))
                    .and_then(|&i| row_element(&payload.nodes[i])),
            })
            .collect();
        row.sort_by_key(|c| c.at);
        row
    };
    // The height of a table's first row under its repeated header, the row that did not fit on the
    // page before: the row its header's cells reach down to, measured by its cells that span one.
    let body_row = |t: &crate::TableRecord| {
        let row = t
            .cells
            .iter()
            .filter(|c| c.position.row == 0)
            .map(|c| c.position.rowspan)
            .max()
            .unwrap_or(1);
        t.cells
            .iter()
            .filter(|c| c.position.row == row && c.position.rowspan == 1)
            .filter_map(|c| c.geometry.measured())
            .map(|r| r.y1() - r.y0())
            .max()
            .unwrap_or(0)
    };
    let tagged = |t: &crate::TableRecord| {
        runs(t)
            .into_iter()
            .any(|i| author_element(&payload.nodes[i]).is_some())
    };

    let mut out = vec![None; tables.len()];
    for pair in order.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        let (a, b) = (&tables[i], &tables[j]);
        let (Some((_, last)), Some((next, _)), Some(pa), Some(pb), Some(ra), Some(rb)) = (
            reach[i],
            reach[j],
            page(&a.page),
            page(&b.page),
            a.geometry.measured(),
            b.geometry.measured(),
        ) else {
            continue;
        };
        if !(i < j
            && joinable(a)
            && joinable(b)
            && a.rows > 0
            && b.rows > 0
            && a.columns > 0
            && a.columns == b.columns
            && pa.index.checked_add(1) == Some(pb.index)
            && (pa.width, pa.height, (pa.rotation + pa.turn) % 360)
                == (pb.width, pb.height, (pb.rotation + pb.turn) % 360)
            && last < next
            && payload.nodes[last + 1..next].iter().all(furniture)
            && sides_one(&a.page, &b.page)
            && !pictures.iter().any(|(p, r)| {
                (*p == &a.page && middle(r.y0(), r.y1()) > ra.y1())
                    || (*p == &b.page && middle(r.y0(), r.y1()) < rb.y0())
            })
            && floor
                .get(&pa.height)
                .is_some_and(|&f| ra.y1() + body_row(b) >= f))
        {
            continue;
        }
        // The first's own header, which its own first page repeated if it went on from one.
        let (first, own) = (head(a), head(b));
        let same = first.len() == own.len()
            && own.iter().any(|c| !c.text.is_empty())
            && first
                .iter()
                .zip(&own)
                .all(|(x, y)| (x.at, &x.text) == (y.at, &y.text));
        // A row to leave out only where no cell of it reaches into the row below.
        let repeated = same && own.iter().all(|c| c.at.2 == 1);
        let one = if tagged(a) || tagged(b) {
            // The tree's word alone: the header's own cells, cited again on this page.
            !own.is_empty()
                && own.iter().all(|c| c.element.is_some())
                && first
                    .iter()
                    .map(|c| (c.at, c.element))
                    .eq(own.iter().map(|c| (c.at, c.element)))
        } else {
            same
        };
        if one {
            out[j] = Some((i, repeated));
        }
    }
    out
}

/// The numbered element an author's tree cites `node` under where its role path, after the
/// `/RoleMap`, holds a table row (`/TR`): a header cell, or a paragraph in one. A `/P` citing a
/// whole page is in no row.
fn row_element(node: &crate::Node) -> Option<crate::PdfObjectNumber> {
    match node.structural_locator.as_ref()? {
        crate::StructuralLocator::PdfTagged(t)
            if t.derivation == crate::DerivationClass::Extracted
                && t.standard_role_path
                    .as_ref()
                    .unwrap_or(&t.role_path)
                    .iter()
                    .any(|r| r == "TR") =>
        {
            t.block_element
        }
        _ => None,
    }
}

/// The block element an author's tree cites `node` under — `Some(None)` where that element is a
/// direct object, which the file does not number — or `None` for a run no author's tree cites. A
/// tree this engine wrote is no author's.
fn author_element(node: &crate::Node) -> Option<Option<crate::PdfObjectNumber>> {
    match node.structural_locator.as_ref()? {
        crate::StructuralLocator::PdfTagged(t)
            if t.derivation == crate::DerivationClass::Extracted =>
        {
            Some(t.block_element)
        }
        _ => None,
    }
}

/// Runs appended to a list item that was already open, joined on a guess the tree did not make.
///
/// PDF 32000 pairs one `/Lbl` with one `/LBody`, so a body run directly after its label is the
/// **same item** by the standard and is not counted. A second body run is different: the role
/// path of two sibling `/LI`s is identical. Where the file numbers both runs' elements, one
/// number is one item, counted under [`BLOCK_ELEMENT_RUN_JOINS`], and two are two items
/// (decision #128); where it leaves either unnumbered, nothing in the representation distinguishes
/// "the rest of this item" from "the next item". This projection joins those, and two numbered
/// elements where a body set no lower than the open run's line follows a marker drawn in the
/// `/LI` itself or reads on ([`ListRole::continues`]), and says how often.
pub const GFM_LIST_ITEM_RUN_JOINS: &str = "gfm-list-item-run-joins-v1";

/// Runs joined into one block because the document put them in one marked-content sequence
/// (v2.2-S1).
///
/// **Symmetric with [`GFM_LIST_ITEM_RUN_JOINS`], and the reason it is not optional.** That code
/// exists because joining two runs loses the boundary between them; this projection was already
/// declaring 14 863 such joins on one document while committing 78 233 more of the same kind
/// without a word. Counting one and not the other is the asymmetry, not the disclosure.
///
/// It is **not** a `GFM_*` code: GFM is not what causes it. The join is caused by the document
/// declaring a group and this exporter honouring it, which would be true of any output format.
pub const MCID_RUN_JOINS: &str = "mcid-run-joins-v1";

/// Runs joined into one block because they abut on one baseline, with no declaration to license
/// it — this engine's geometry, not the producer's (v2.2-S5). **No space anywhere**: the join
/// asserts the two runs are one word.
///
/// This is the fabrication-capable half and it is counted separately for that reason, following
/// [`dropped_code`]'s precedent of one code per kind rather than one catch-all. A reader
/// comparing this against [`MCID_RUN_JOINS`] is reading a per-document derivation profile: on a
/// tagged document the producer's declaration dominates; on an untagged one every boundary this
/// projection removed, it removed on geometry alone. An absent code means zero.
pub const BASELINE_RUN_JOINS_ABUTTED: &str = "baseline-run-joins-abutted-v1";

/// The same join where **the page itself drew the space** — in either run's bytes or as a
/// whitespace run of its own (v2.2-S5). The projection inserts one space and invents no word,
/// which is a materially weaker claim than [`BASELINE_RUN_JOINS_ABUTTED`] and so is not pooled
/// with it.
pub const BASELINE_RUN_JOINS_SPACED: &str = "baseline-run-joins-spaced-v1";

/// Runs on two lines joined into one heading because the PDF reader set the lines in one layout unit
/// of inferred headings (decision #38, [`crate::TextRunAttributes::layout_unit`]): a heading set on
/// two lines, no more than half a line apart. The line break is rendered as one space, and the unit
/// is this engine's measure, not the producer's word, so it is counted apart from both baseline
/// joins. Decision #109 counts a plain body line's next line here too, keeping its line break
/// inside the block ([`body_line_continues`]). Decision #65 counts a label's next
/// line here too, where it keeps its line break but joins the label's block
/// ([`label_line_continues`]): the block boundary is what the unit erased. So are decision #81's
/// bold line its column wrapped and decision #85's tagged bold line read on to the one above
/// ([`wrapped_labels`]): the same reading of the wrap, on a page whose tree leaves no units. And
/// decision #131's mark kept on its line, with no break or one space ([`script_continues`]), where
/// decision #109 wrote a line break.
pub const LAYOUT_UNIT_LINE_JOINS: &str = "layout-unit-line-joins-v1";

/// A heading's section number or marker joined to the title it opens, across the gap the page set
/// between them on one line (decision #65, [`heading_number_continues`]): `2.1.2` and `Open Source
/// Software Tools`, a tab apart, were two headings. One space is written for the gap. The licence
/// is the heading rule's own line and the number's shape, neither the producer's word nor the ink
/// geometry the baseline joins read, so it is counted apart from all three.
pub const HEADING_NUMBER_JOINS: &str = "heading-number-joins-v1";

/// A section number's title opens within this many of the number's heights past its right edge to
/// be set beside it (decision #98, [`heading_number_continues`]): a tab stop past a number set in
/// its text's size — `1.` and `CONTEXT OF THE PROPOSAL` stand two and a half apart. Measured
/// against two: one ParseBench formatting page more, none fewer.
pub const NUMBER_TITLE_GAP_HEIGHTS: i64 = 3;

/// Runs of one line joined into one block across the gap between them, because the PDF reader set
/// them in one layout unit (decision #68, [`unit_gap_continues`]): a page that places its words by
/// moving its pen draws no space between them, and every word was a block of its own. One space is
/// written for the gap. The unit is this engine's measure, not the producer's word nor ink the page
/// drew next, so it is counted apart from the baseline joins.
pub const LAYOUT_UNIT_GAP_JOINS: &str = "layout-unit-gap-joins-v1";

/// The empty boxes a page draws beside its runs (decision #168, [`crate::DrawnBox`]), each written
/// `☐` before its run or after it as `syntax`: the page drew an outline there, not a character, so
/// no byte of it inverts to a node.
pub const DRAWN_BOXES_WRITTEN: &str = "drawn-boxes-written-v1";

/// Runs joined into one block across a change of marked-content sequence, because one element the
/// document's structure tree declares holds them both — a paragraph, a heading, a list item, a
/// cell (decision #84, [`sequence_join`]): a producer that changes sequence at every change of
/// style and at every line, as Word's export does, wrote each piece as a block of its own. Along a
/// line a space goes in only where the page drew one; onto the element's next line, a line break,
/// or one space where [`element_next_line`] says (decision #126). The licence is the element, not
/// the sequence, so it is counted apart from [`MCID_RUN_JOINS`]. A list item's runs one numbered
/// element holds count here too, in a sequence or across them, where they would have counted as
/// [`GFM_LIST_ITEM_RUN_JOINS`]' guess (decision #128); the list path joins them as it did. So do a
/// DOCX paragraph's runs, which its `<w:p>` holds (decision #130, [`paragraph_seam`]).
pub const BLOCK_ELEMENT_RUN_JOINS: &str = "block-element-run-joins-v1";

/// A block the document declared a **heading** whose depth this engine did not resolve, projected
/// as a paragraph (v2.4).
///
/// One per block, counted where the block opens. ODF makes `text:outline-level` optional, and a
/// `<text:h>` that omits it takes its depth from an outline style in `styles.xml` — a part the ODF
/// readers declare unread on the same artifact. So `heading_level` returns `None`, the block comes
/// out as body text, and the fact that the document called it a heading survives only on the
/// representation. This is the number that says how often.
///
/// **Distinct from [`HEADING_LEVEL_UNREPRESENTABLE`], and the axis is the one
/// `crate::assurance::codes::NON_TEXT_NODES_NOT_PROJECTED` names:** that one means the node was
/// read perfectly well and the target schema has nowhere to put it; this one is a gap in what was
/// *read*. The practical difference is a date. A slice that opens `styles.xml` drives this count
/// toward zero on the same documents; nothing will ever make `<h300>` an element. One integer over
/// both would tell a consumer deciding whether to wait for a better build of this engine exactly
/// the wrong thing.
///
/// **Not a character bucket.** Every character of the heading is emitted — only the `#` that was
/// never written is missing, and a `dropped` entry reading `0` is the disclosure-shaped noise
/// [`DroppedBucket`]'s own doc refuses. **Not counted on a block that opened none**: a `<text:h>`
/// whose text normalizes empty emits nothing at all, so there is no paragraph it was flattened
/// into and no erasure to declare.
///
/// Reachable today, on a committed fixture: `fixtures/office/presentation-pages/presentation.odp`
/// writes two bare `<text:h>` and trips this twice. Format-neutral by intent — `heading_level`'s
/// own documentation names DOCX as the next reader slice, and a `<w:pStyle>` whose built-in name
/// lives in `word/styles.xml` reaches this code with the same meaning and no rename.
pub const HEADING_LEVEL_UNRESOLVED: &str = "heading-level-unresolved-v1";

/// A block the document declared a heading **at a depth neither projection can write**, projected
/// as a paragraph (v2.4).
///
/// One per block, counted where the block opens. ODF types `text:outline-level` as a positive
/// integer and names no ceiling, and the reader carries what it finds rather than clamping a
/// document that is not broken — so `text:outline-level="300"` reaches the projection intact.
/// Markdown has six `#` depths and HTML six `<h>` elements. Emitting `#######` or `<h300>` would
/// be this exporter inventing a depth neither format has, so the block drops to body text and the
/// loss is counted here.
///
/// The complement of `1..=6` rather than "past six", which is why the name does not say so: a
/// record hand-built with level `0` lands here too. The ODF readers refuse a zero at read time, so
/// that path arrives only from a representation this engine did not write — which is
/// [`GFM_TABLE_NOT_PROJECTED`]'s situation and gets [`GFM_TABLE_NOT_PROJECTED`]'s answer, a count
/// rather than a panic.
///
/// `unrepresentable` is deliberately the word [`GFM_SPAN_SLOTS_UNREPRESENTABLE`] uses: both are
/// this census's target-format ceilings, and a reader who has read one should read the other
/// correctly. **Distinct from [`HEADING_LEVEL_UNRESOLVED`]** — see that code for the axis.
///
/// **No committed fixture trips it**, and it ships anyway for the reason
/// [`GFM_SPAN_SLOTS_UNREPRESENTABLE`] shipped at corpus zero: real documents are not the corpus.
/// An absent code means zero.
pub const HEADING_LEVEL_UNREPRESENTABLE: &str = "heading-level-unrepresentable-v1";

// -------------------------------------------------------------------------------------------
// The map
// -------------------------------------------------------------------------------------------

/// What one stretch of the Markdown string is.
///
/// **Two values for the engine's own bytes, deliberately.** A third — "probably source",
/// "source-ish", a score — would be the confidence field `docs/01-CONTRACT.md` §9 forbids, and it
/// would put the consumer back in the position this whole version exists to remove: guessing
/// whether a quote is citable. [`SegmentKind::Proposed`] is no such third: it is not the engine's
/// reading at all, but a drafting model's text, written only where the record holds an `assist`
/// key (decision #147), and a quote touching it is as plainly not citable as one touching syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentKind {
    /// Bytes that invert to canonical node text — a run's reading where its line is read right to
    /// left (decision #54), its text everywhere else.
    ///
    /// The segment names the representation node id(s) these bytes came from, so a quote falling
    /// wholly inside one is traceable to evidence without re-parsing anything.
    Source,
    /// Markup this exporter invented — `#`, blank lines, list bullets, fences.
    ///
    /// The document did not draw these bytes. A quote touching one is **not** invertible, and the
    /// artifact says so here rather than leaving a consumer to infer it from the text's shape.
    Syntax,
    /// A drafting model's text (decision #147): never evidence, never invertible. The segment
    /// names the `m`-numbered block of the record's `assist` key it came from, which is no node.
    Proposed,
}

/// One stretch of the Markdown string, as `[start, end)` **UTF-8 byte offsets**.
///
/// # Bytes, not characters, and the field names say so
///
/// The consumer's job is to slice the string it was given. Every language's slice takes bytes or
/// takes chars, and saying which — here, in the artifact, and in `docs/history/11-V11-MILESTONES.md` — is
/// the difference between a map and a hint. Integers, like every other number this project emits
/// (§4: no float appears in canonical output).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// What these bytes are.
    pub kind: SegmentKind,
    /// First byte, inclusive.
    pub start: usize,
    /// Last byte, exclusive.
    pub end: usize,
    /// The representation nodes these bytes came from, in emission order.
    ///
    /// Present on [`SegmentKind::Source`] and absent on [`SegmentKind::Syntax`], because syntax
    /// came from no node. On [`SegmentKind::Proposed`], the one proposed block's `m` id. **Never a
    /// newly minted id** — every value here already exists in the representation this artifact
    /// projects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub node_ids: Vec<String>,
}

/// The map from Markdown bytes back to evidence.
///
/// Constructed only through [`AnchorMap::new`], which is what makes law 2 structural rather than
/// procedural: there is no way to hold an `AnchorMap` whose segments do not tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorMap {
    /// Sorted, contiguous, non-overlapping, covering the whole string.
    pub segments: Vec<Segment>,
}

impl AnchorMap {
    /// The map for `markdown`, or a named reason these segments do not describe it.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] when the segments do not **total-tile** `markdown`: a gap, an
    /// overlap, an out-of-order pair, an empty segment, an offset past the end, or an offset that
    /// is not a UTF-8 character boundary.
    ///
    /// **A hole is worse than no map**, because the hole is exactly where an unquotable byte
    /// hides, so every one of those is a hard error rather than a repair.
    pub fn new(segments: Vec<Segment>, markdown: &str) -> Result<Self, EngineError> {
        Self::check(&segments, markdown)?;
        Ok(Self { segments })
    }

    /// [`AnchorMap::new`]'s checks, on segments it does not take: an artifact re-checks its own
    /// map without copying it.
    pub(crate) fn check(segments: &[Segment], markdown: &str) -> Result<(), EngineError> {
        let len = markdown.len();
        let bad = |detail: String| EngineError::Malformed {
            what: "anchor map".into(),
            detail,
        };

        if segments.is_empty() {
            if len == 0 {
                return Ok(());
            }
            return bad(format!(
                "no segments for {len} byte(s) of markdown; the map must tile the whole string"
            ))
            .pipe_err();
        }

        let mut cursor = 0usize;
        for (i, s) in segments.iter().enumerate() {
            if s.end <= s.start {
                return bad(format!(
                    "segment {i} is [{}, {}), which is empty or inverted",
                    s.start, s.end
                ))
                .pipe_err();
            }
            if s.start != cursor {
                return bad(format!(
                    "segment {i} starts at {} but the previous segment ended at {cursor} — the \
                     map must be contiguous, with no gap and no overlap",
                    s.start
                ))
                .pipe_err();
            }
            if s.end > len {
                return bad(format!(
                    "segment {i} ends at {} but the markdown is {len} byte(s)",
                    s.end
                ))
                .pipe_err();
            }
            if !markdown.is_char_boundary(s.start) || !markdown.is_char_boundary(s.end) {
                return bad(format!(
                    "segment {i} is [{}, {}), which splits a UTF-8 character; a segment that \
                     cannot be sliced cannot be quoted",
                    s.start, s.end
                ))
                .pipe_err();
            }
            if matches!(s.kind, SegmentKind::Syntax) && !s.node_ids.is_empty() {
                return bad(format!(
                    "segment {i} is syntax and names {} node id(s); syntax came from no node",
                    s.node_ids.len()
                ))
                .pipe_err();
            }
            if matches!(s.kind, SegmentKind::Source) && s.node_ids.is_empty() {
                return bad(format!(
                    "segment {i} is source and names no node; a source segment that cannot say \
                     where it came from is not invertible and must be syntax"
                ))
                .pipe_err();
            }
            if matches!(s.kind, SegmentKind::Proposed) && s.node_ids.len() != 1 {
                return bad(format!(
                    "segment {i} is proposed and names {} id(s); a proposed segment names the one \
                     block it came from",
                    s.node_ids.len()
                ))
                .pipe_err();
            }
            cursor = s.end;
        }

        if cursor != len {
            return bad(format!(
                "the segments cover {cursor} of {len} byte(s); the map must tile the whole string"
            ))
            .pipe_err();
        }

        Ok(())
    }

    /// The segments a byte range touches, in order.
    ///
    /// The consumer-side primitive behind law 3: a quote is invertible when every segment this
    /// returns is [`SegmentKind::Source`].
    pub fn segments_touching(&self, start: usize, end: usize) -> Vec<&Segment> {
        self.segments
            .iter()
            .filter(|s| s.start < end && start < s.end)
            .collect()
    }

    /// Whether a byte range inverts to evidence — every byte of it is `source`.
    ///
    /// An empty or inverted range is **not** invertible: a citation that selects nothing is not a
    /// citation, and answering `true` would be the one wrong answer a caller cannot detect.
    pub fn is_invertible(&self, start: usize, end: usize) -> bool {
        if end <= start {
            return false;
        }
        let touched = self.segments_touching(start, end);
        !touched.is_empty()
            && touched
                .iter()
                .all(|s| matches!(s.kind, SegmentKind::Source))
    }
}

/// A tiny helper so the tiling checks read as one expression each.
trait PipeErr {
    fn pipe_err<T>(self) -> Result<T, EngineError>;
}

impl PipeErr for EngineError {
    fn pipe_err<T>(self) -> Result<T, EngineError> {
        Err(self)
    }
}

// -------------------------------------------------------------------------------------------
// Coverage
// -------------------------------------------------------------------------------------------

/// One named class of source characters that did not reach the Markdown.
///
/// **A count, not an adjective.** Checklist A14: if something is removed, the artifact says so and
/// says how much. `"some content was omitted"` is not a disclosure;
/// `annotation-text-not-projected-v1: 37` is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DroppedBucket {
    /// Stable machine-readable reason.
    pub code: String,
    /// How many characters of node text this class accounts for.
    pub chars: usize,
    /// How many nodes.
    pub nodes: usize,
}

/// One named class of **structure** the projection could not carry, with a count.
///
/// # Why this is not a [`DroppedBucket`]
///
/// A dropped bucket counts *characters*, and the erasures GFM causes are not characters. A merged
/// cell's text is emitted in full; what the projection cannot represent is that the cell covered
/// four slots rather than one. Putting that in the character census would require inventing a
/// number of characters for it, and the honest number is `0` — which is how A14's own example of
/// a bad disclosure reads.
///
/// So: a second census, same artifact, integers only, each code documented at its constant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuralErasure {
    /// Stable machine-readable reason. One of this module's erasure constants — the `GFM_*` set,
    /// the join codes, or the heading-level pair.
    ///
    /// **Not only the `GFM_*` ones**, and it has not been since v2.2-S1: `MCID_RUN_JOINS` says so
    /// in its own words, *"It is **not** a `GFM_*` code: GFM is not what causes it."* The prefix
    /// on the six that carry it is the name of the slice that first met them, not a claim about
    /// what a code may be.
    pub code: String,
    /// How many of them. **Never a severity and never a ratio** (`docs/01-CONTRACT.md` §9).
    pub count: usize,
}

/// The census: every source character the representation offered, accounted for.
///
/// # Characters, not bytes and not glyphs
///
/// The thing being conserved is *the text the representation offered*, so the unit is
/// `text.chars().count()` over node text. Bytes would make the number depend on the encoding of
/// the script rather than on the projection, and glyphs are not a thing this engine counts
/// anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// Sum of `text.chars().count()` over **every** node in the representation.
    pub source_chars_in_representation: usize,
    /// Characters that landed in a [`SegmentKind::Source`] segment.
    pub source_chars_emitted: usize,
    /// Characters that did not, summed over [`Coverage::dropped`].
    pub source_chars_dropped: usize,
    /// Where the dropped characters went, by named class, sorted by code.
    pub dropped: Vec<DroppedBucket>,
    /// Structure the projection flattened, by named class, sorted by code (v1.1-S2).
    ///
    /// Empty on a document this projection flattened nothing in — an **empty array rather than an
    /// absent key**, so "nothing was flattened" and "this artifact does not track flattening" are
    /// distinguishable without reading the schema version. (It read "no tables and no tagged
    /// lists" until v2.4, which was already stale for the three join codes and is stale again for
    /// the heading pair. What empties it is the whole set being zero, not one kind of structure
    /// being absent.)
    pub structural_erasures: Vec<StructuralErasure>,
}

impl Coverage {
    /// Whether the census balances.
    ///
    /// Asserted in CI on real fixtures rather than trusted: an unbalanced census is the failure
    /// this type exists to make visible, and a type that could hold one silently would be the
    /// footnote law 4 refuses.
    pub fn balances(&self) -> bool {
        self.source_chars_emitted + self.source_chars_dropped == self.source_chars_in_representation
            && self.dropped.iter().map(|b| b.chars).sum::<usize>() == self.source_chars_dropped
    }
}

// -------------------------------------------------------------------------------------------
// The artifact
// -------------------------------------------------------------------------------------------

/// Markdown and the map that makes it citable — **one artifact, both halves**.
///
/// There is no constructor for the Markdown alone, and no accessor that hands out the string
/// without the map beside it. That is law 1 made structural: a companion file is a thing a
/// pipeline strips, and a field is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkdownArtifact {
    /// `artifact_type`, `schema_version`, `parser_version`, `profile_sha256`.
    #[serde(flatten, deserialize_with = "pinned_identity")]
    pub identity: ArtifactIdentity,
    /// Digest of the original source bytes, carried through from the representation.
    pub source_sha256: Sha256Hex,
    /// Digest of the representation this is a projection of.
    ///
    /// **The binding that makes the map checkable.** A consumer holding this artifact and the
    /// representation can confirm they are the same record; without it, a map could name node ids
    /// from a different parse of a different file and read exactly the same.
    pub representation_sha256: Sha256Hex,
    /// Which projection rule produced this.
    pub markdown_rule: String,
    /// The Markdown. Never emitted without [`Self::anchor_map`].
    pub markdown: String,
    /// The map from `markdown` bytes back to representation nodes.
    pub anchor_map: AnchorMap,
    /// The census of what reached the Markdown and what did not.
    pub coverage: Coverage,
    /// What the source lost before the record, by page (decision #189):
    /// [`crate::Assurance::source_losses`]. **An empty array rather than an absent key**, as
    /// [`Coverage::structural_erasures`] is.
    pub source_losses: Vec<crate::SourceLoss>,
    /// What of a drafting model's blocks this artifact writes and leaves out, page by page
    /// (decision #147). Present exactly where the record holds an `assist` key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<crate::proposed::ProposedCensus>,
}

impl MarkdownArtifact {
    /// The canonical bytes this artifact serializes to.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the artifact will not canonicalize.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, EngineError> {
        crate::c14n::canonical_bytes_of(self).map_err(|e| EngineError::Malformed {
            what: "markdown artifact".into(),
            detail: e.to_string(),
        })
    }

    /// Re-check both laws on an artifact that came from bytes.
    ///
    /// Parsing runs the same tiling check construction does, so a hand-edited file cannot smuggle
    /// a hole past the type, and the census is re-balanced for the same reason.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`] if the map does not tile or the census does not balance.
    pub fn validate(&self) -> Result<(), EngineError> {
        AnchorMap::check(&self.anchor_map.segments, &self.markdown)?;
        if !self.coverage.balances() {
            return Err(EngineError::Malformed {
                what: "markdown coverage".into(),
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

/// [`MarkdownArtifact::identity`], read only as this module's type at this module's version.
fn pinned_identity<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ArtifactIdentity, D::Error> {
    ArtifactIdentity::deserialize_pinned(d, MARKDOWN_ARTIFACT_TYPE, &[MARKDOWN_SCHEMA_VERSION])
}

// -------------------------------------------------------------------------------------------
// The projection
// -------------------------------------------------------------------------------------------

/// The whitespace rule the projection runs, which is the table gate's rule.
///
/// NFC, then trim, then collapse every internal run of Unicode whitespace to a single `U+0020`.
/// The same three clauses `docs/table-gate-v1.md` publishes, for the same reason: a quote that has
/// to match must be produced by a rule the consumer can reproduce.
///
/// **This means a `source` segment's bytes are the normalization of `node.text`, not always
/// `node.text` verbatim.** Said out loud here and in the artifact's own documentation, because a
/// map that claimed exact bytes and delivered normalized ones would be the subtlest lie available
/// to this module.
///
/// Since v1.1-S3 there is one more departure, and it is the reason [`Segment::node_ids`] is a list:
/// a segment naming **two** nodes is a hyphenated line break closed up, so its bytes are the two
/// normalizations concatenated with the trailing `-` of the first removed. The removed character
/// is counted, in `hyphenation-rejoin-dropped-v1`. Inverting such a segment still lands on real
/// node text — both runs of it — which is what the page drew.
///
/// And a segment never holds U+0000, which neither format can carry. That is not this function's
/// doing — the writer drops it — and it is counted, in `null-characters-not-projected-v1`.
///
/// **One exception, for a DOCX run alone** (decision #130): a run of whitespace inside it projects
/// as one line break where it holds one and one tab where it holds one, so `Designation:<TAB>Senior
/// Accountant` keeps its tab and an address its lines. Word states both as elements, `<w:tab/>` and
/// `<w:br/>`, which the reader reads into the run's text. A stretch holding a space, in a run whose
/// `<w:t>` do not preserve their whitespace, is one space: the XML's own indentation. A line break
/// before a line CommonMark would read as a block of its own, read across the runs that make it,
/// is one space. It writes as many characters as this function does, so the census counts the
/// same. [`projected_text`] applies it; every other run is normalized here.
pub fn normalize(s: &str) -> String {
    let trimmed = s.trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut in_ws = false;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

/// Whether [`normalize`] gives fewer characters than `s` holds, asked without building it: it trims
/// whitespace and makes each run of it one space, so it removes a character exactly where `s`
/// starts or ends with whitespace or holds two whitespace characters together.
fn normalize_shortens(s: &str) -> bool {
    s.starts_with(char::is_whitespace)
        || s.ends_with(char::is_whitespace)
        || s.chars()
            .zip(s.chars().skip(1))
            .any(|(a, b)| a.is_whitespace() && b.is_whitespace())
}

/// Heading level from what the **document declared**, or from what the reader **measured of its
/// type** where the document declared nothing — or `None` for anything that is not a heading.
///
/// Three sources, in this order. A PDF's own `/S` types — `H`, `H1` … `H6` — after its `/RoleMap`
/// has been applied, which `crate::representation::PdfTaggedLocator` already carries as
/// `standard_role_path`; an EPUB's own XHTML element name, which `crate::EpubBlockAttributes::element`
/// carries verbatim (missing until v2.2-S0); and, since decision #29, a run the PDF reader read as
/// a heading from its type, `crate::TextRunAttributes::inferred_heading`, at the level
/// `crate::TextRunAttributes::inferred_heading_level` gives it — level 1 where it gives none.
///
/// **No font size is consulted here.** The first two sources are the document saying *heading,
/// level one* in as many words — `<h1>` exactly as `/H1` — and both are `Extracted`. The third is an
/// inference, and it is made where the type is measurable: in the reader, from the rendered em,
/// declared on the artifact as `headings-inferred-from-type`. This function reads the reader's
/// flag and never a size. The sentence it kept until decision #29 — *"a heading is a heading
/// because the document said so"* — narrows to **"or because this engine measured its type, and
/// the artifact says which"**.
///
/// **The declared sources win, structurally rather than by convention.** They return first, and
/// the reader never sets the flag on a document whose author structure tags a heading (its gate;
/// since decision #94 a tree that tags none is read), so the two can never both be present; a later
/// edit reordering this function would still find the flag absent wherever a declaration exists.
///
/// **ODT and ODP**, since v2.4, are a fourth source and a declared one: the `text:outline-level`
/// a `<text:h>` states, which `crate::OfficeParagraphAttributes::outline_level` and
/// `crate::OfficeOdfShapeAttributes::outline_level` carry. The slice that added them settled the
/// question this comment used to leave open — **an absent `text:outline-level` is not level one**,
/// because the level a bare `<text:h>` displays at comes from an outline style in `styles.xml`,
/// which the reader declares it did not open. So a heading that stated no level projects as a
/// paragraph rather than as `#`.
///
/// # What this does NOT reach, and why each is a different job
///
/// **ODS.** `crate::OdfBlockKind` reaches the wire for ODT and ODP and not for a spreadsheet: the
/// reader reads `heading` off the block and discards it when the block closes, and
/// `crate::OfficeOdfCellAttributes` has nowhere to put it. A level there would be a qualifier
/// outliving the thing it qualifies, so ODS carries neither.
///
/// **DOCX**, since decision #136, is a fifth source and a declared one: the level
/// `crate::OfficeRunAttributes::heading_level` carries, which the reader read off the paragraph's
/// own `<w:outlineLvl>` or its style's in `word/styles.xml` — `w:val="Heading1"` is a **styleId**,
/// an author-chosen token, and is never read as a level without the style that defines it. A level
/// past six projects as a paragraph, counted as an ODF one is.
pub(crate) fn heading_level(node: &crate::Node) -> Option<u8> {
    if let crate::NodeAttributes::EpubBlock(e) = &node.attributes {
        return xhtml_heading_level(&e.element);
    }
    if let crate::NodeAttributes::OfficeRun(a) = &node.attributes {
        return a
            .heading_level
            .filter(|l| (1..=6).contains(l))
            .and_then(|l| u8::try_from(l).ok());
    }
    if let Some((block, level)) = odf_block(node) {
        return odf_heading_level(block, level);
    }
    if let Some(crate::StructuralLocator::PdfTagged(t)) = node.structural_locator.as_ref() {
        let path = t.standard_role_path.as_ref().unwrap_or(&t.role_path);
        let declared = match path.last().map(String::as_str) {
            Some("H" | "H1") => Some(1),
            Some("H2") => Some(2),
            Some("H3") => Some(3),
            Some("H4") => Some(4),
            Some("H5") => Some(5),
            Some("H6") => Some(6),
            _ => None,
        };
        if declared.is_some() {
            return declared;
        }
    }
    // Decision #29: the reader's measurement of type, last. A run under this engine's own `/Div`
    // reaches here too — its role path names no heading — which is what keeps an engine-tagged
    // document's projections equal to its untagged original's (docs/23 §4.3).
    // Decision #38: at the level the rule ranked it, 1 where it states none. Decision #47: a
    // level past six — `type-size-v5`'s label, a bold line at the head of its text — is no
    // heading either projection writes, and projects as the paragraph it is, its bold its own, as
    // an ODF level past six does. No projection rule id moves: no record before `type-size-v5`
    // carried a level past six, so none projects differently.
    text_run_attributes(node)
        .filter(|a| a.inferred_heading)
        .and_then(|a| {
            let level = a.inferred_heading_level.unwrap_or(1).max(1);
            (level <= 6).then_some(level)
        })
}

/// An ODF block's level: the one its own `<text:h>` stated, where that is a depth these two
/// formats have somewhere to put it.
///
/// **Two ways to be `None`, and neither is a guess.** A `<text:p>` is not a heading, which the
/// element name settles. And a `<text:h>` that stated no `text:outline-level` is a heading whose
/// depth this record does not know: ODF lets the attribute be omitted and resolves the level
/// through an outline style in `styles.xml`, a part the reader declares it did not open, so `#`
/// here would be level one on no evidence at all. It projects as a paragraph instead — the honest
/// output for an exporter that has the fact of a heading and not its depth.
///
/// **A level past six also projects as a paragraph.** ODF names no ceiling and the reader clamps
/// nothing, so `text:outline-level="300"` arrives here intact; Markdown has six `#` depths and
/// HTML six `<h>` elements, and emitting `#######` or `<h300>` would be this exporter inventing a
/// depth neither format has. Dropping to a paragraph loses the depth and states nothing false,
/// which is the trade every other clause here makes.
fn odf_heading_level(block: crate::OdfBlockKind, level: Option<u32>) -> Option<u8> {
    if !matches!(block, crate::OdfBlockKind::Heading) {
        return None;
    }
    match level {
        Some(l @ 1..=6) => u8::try_from(l).ok(),
        _ => None,
    }
}

/// The two facts an ODF block states about itself, from whichever attribute variant carries it.
///
/// One accessor rather than two `if let` arms, because `heading_level` and
/// [`odf_heading_erasure`] must agree about what an ODF block is or the census would count a
/// flattening the projection did not commit. `None` for every other node, which is what keeps the
/// PDF and EPUB paths out of both.
fn odf_block(node: &crate::Node) -> Option<(crate::OdfBlockKind, Option<u32>)> {
    match &node.attributes {
        crate::NodeAttributes::OfficeParagraph(a) => Some((a.block, a.outline_level)),
        crate::NodeAttributes::OfficeOdfShape(a) => Some((a.block, a.outline_level)),
        _ => None,
    }
}

/// The erasure a block commits by projecting as a paragraph the document called a heading, or
/// `None` where nothing was flattened (v2.4).
///
/// **The complement of [`odf_heading_level`], and the reason it is a second function rather than a
/// wider return type on `heading_level`:** that signature is `Option<u8>` and three callers read
/// it as a boolean — `hyphen_tail` twice, to refuse welding a word across a heading. Widening it
/// would put a census decision inside a predicate about hyphens.
///
/// Both projections call this at block open, each into its own `erasures` map, because `to_html`
/// builds its own and the two are not the same set. The *predicate* is here once so the two counts
/// are equal by construction.
///
/// Three ways to return `None`, and only the first is a non-event: the block is not a heading; the
/// block is a heading that projected at its own depth; the node is not ODF at all.
pub(crate) fn odf_heading_erasure(node: &crate::Node) -> Option<&'static str> {
    // Decision #136: a DOCX paragraph declares a level or none, so only a level past six is one.
    if let crate::NodeAttributes::OfficeRun(a) = &node.attributes {
        return a
            .heading_level
            .is_some_and(|l| l > 6)
            .then_some(HEADING_LEVEL_UNREPRESENTABLE);
    }
    let (block, level) = odf_block(node)?;
    if !matches!(block, crate::OdfBlockKind::Heading) || odf_heading_level(block, level).is_some() {
        return None;
    }
    Some(match level {
        None => HEADING_LEVEL_UNRESOLVED,
        Some(_) => HEADING_LEVEL_UNREPRESENTABLE,
    })
}

/// `h1` … `h6` to a level, and `None` for every other XHTML element name.
///
/// Exact match on the six names HTML defines, and exact is right rather than lenient: XHTML is XML,
/// which is case-sensitive, and the EPUB reader's own `BLOCK_ELEMENTS` test is a byte comparison
/// against lowercase — so an element that reaches the wire as a block was spelled `h1` in the file.
/// **Not a prefix test**: `hgroup` starts with `h` and is not a heading, and an element this does
/// not recognise projects as a paragraph rather than as a guess.
fn xhtml_heading_level(element: &str) -> Option<u8> {
    match element {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

/// Whether `text` opens with a list marker: a bullet, or a number of up to three digits or a
/// single letter, perhaps opened by `(` and closed by `.` or `)`, and then whitespace.
///
/// One pattern for two rules: the PDF reader's layout units start a unit at a line opening with
/// one (`line-units-v1` onwards), and [`ProjectionOptions::infer_lists`] reads a unit opening with
/// one as a list item (decision #138). Public for that reader alone, and no supported API
/// (`docs/PUBLIC-API.md`). **A change here changes both**: it moves where `line-units-v7` cuts a
/// unit, so it must move that rule id, and `profile_sha256` with it, as well as this projection's.
#[doc(hidden)]
pub fn opens_with_marker(text: &str) -> bool {
    let text = text.trim_start();
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if "•·▪◦‣–—-*".contains(first) {
        return chars.next().is_some_and(char::is_whitespace);
    }
    let text = text.strip_prefix('(').unwrap_or(text);
    let label: String = text
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let numbered = (1..=3).contains(&label.len()) && label.bytes().all(|b| b.is_ascii_digit());
    let lettered = label.len() == 1 && label.bytes().all(|b| b.is_ascii_alphabetic());
    let mut rest = text[label.len()..].chars();
    (numbered || lettered)
        && matches!(rest.next(), Some('.' | ')'))
        && rest.next().is_some_and(char::is_whitespace)
}

/// Whether `text` is a list marker alone ([`opens_with_marker`]'s), with no text after it. Shared
/// as [`opens_with_marker`] is, and as unsupported: `line-units-v7` reads its hanging indent and
/// its lead-in from it, so a change here must move that rule id too.
#[doc(hidden)]
pub fn lone_marker(text: &str) -> bool {
    let text = text.trim();
    !text.contains(char::is_whitespace) && opens_with_marker(&format!("{text} "))
}

/// List items read from markers on request (decision #138, [`ProjectionOptions::infer_lists`]),
/// counted once per item both projections write. The code names the rule: `-v1`.
pub(crate) const LIST_ITEMS_INFERRED_FROM_MARKERS: &str = "list-items-inferred-from-markers-v1";

/// The runs that open a list item where [`ProjectionOptions::infer_lists`] asks for them
/// (decision #138), each with its depth, zero-based.
///
/// **A layout unit opening with a list marker**: the first run of a unit, its text opening with
/// one ([`opens_with_marker`]) or a marker alone ([`lone_marker`]) that more of its unit follows
/// set apart from it, as `line-units-v7` keeps a marker with its text. The item holds the rest of
/// its unit ([`item_continues`]). A unit exists only where the document declares
/// no author structure, so a tagged document, an office document and a table's runs grow no item.
/// An inferred heading's unit (`1. Introduction` read from its type) stays a heading, and a run
/// the reader flagged as furniture (a folio `- 3 -`) is no item. The marker stays the page's text:
/// the projections write `- ` before it, as before a tagged `/Lbl`.
///
/// **A list is two items or more**: only a run of two marker units or more, with no other unit
/// between them, opens items. A marker line standing alone — an initial (`K. For the first time`),
/// a numbered line at body size, `(x) in time` — stays a paragraph. The run goes on across a page
/// or a region; another unit, or a run with no unit, ends it.
///
/// **Depth from where the marker stands**: against the items open before it in its page's column
/// region — deeper by one where its measured box starts more than half its height right of the
/// innermost one's, the depth of the one it starts within half its height of, and one deeper than
/// the nearest that starts further left otherwise. A new page or region, and an item set more
/// than half its height above the one before it — a list going on at the top of the next column —
/// start the open items afresh. Each projection clamps a depth to one under its open item.
pub(crate) fn marker_items(
    repr: &crate::DocumentRepresentation,
) -> std::collections::BTreeMap<&str, usize> {
    let nodes = &repr.payload().nodes;
    let unit = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| a.furniture.is_none())
            .and_then(|a| a.layout_unit.map(|u| (u, a.inferred_heading)))
    };
    // Runs of consecutive marker units, each item with its depth: a list is two items or more.
    let mut runs: Vec<Vec<(&str, usize)>> = vec![Vec::new()];
    let mut seen = std::collections::BTreeSet::new();
    // The open items, innermost last: each marker's left edge, top and depth, under its page and
    // region.
    let mut open: Vec<(i64, i64, usize)> = Vec::new();
    let mut place = None;
    for (i, n) in nodes.iter().enumerate() {
        if dropped_code(n.kind).is_some() || projected_text(nodes, i).is_empty() {
            continue;
        }
        let Some((u, heading)) = unit(n) else {
            open.clear();
            runs.push(Vec::new());
            continue;
        };
        if !seen.insert((&n.parent, u)) {
            continue;
        }
        // A marker alone leads into the next run of its unit where the two stand apart, as
        // `line-units-v5` reads a space: one drawn between them, or a gap of a tenth of the
        // marker's height. `82.` set against `65` is a number.
        let next = (i + 1..nodes.len()).find(|&j| !nodes[j].text.trim().is_empty());
        let more = next.is_some_and(|j| {
            let m = &nodes[j];
            let apart = j > i + 1
                || n.text.ends_with(char::is_whitespace)
                || m.text.starts_with(char::is_whitespace)
                || measured_box(repr, i)
                    .zip(measured_box(repr, j))
                    .is_some_and(|(a, b)| 10 * (b.0 - a.2) >= a.3 - a.1);
            m.parent == n.parent && unit(m).map(|(u, _)| u) == Some(u) && apart
        });
        let marker = !heading && (opens_with_marker(&n.text) || (more && lone_marker(&n.text)));
        let here = (&n.parent, text_run_attributes(n).and_then(|a| a.region));
        let Some((x0, y0, _, y1)) = marker.then(|| measured_box(repr, i)).flatten() else {
            open.clear();
            runs.push(Vec::new());
            continue;
        };
        let half = (y1 - y0) / 2;
        // A new page or region, or an item set above the last one — a list going on at the top
        // of the next column the reading order did not divide — starts the open items afresh.
        if place != Some(here) || open.last().is_some_and(|&(_, top, _)| y0 + half < top) {
            open.clear();
            place = Some(here);
        }
        while open.last().is_some_and(|&(x, _, _)| x > x0 + half) {
            open.pop();
        }
        let depth = match open.last() {
            Some(&(x, _, depth)) if x0 - x <= half => {
                open.pop();
                depth
            }
            Some(&(_, _, depth)) => depth + 1,
            None => 0,
        };
        open.push((x0, y0, depth));
        runs.last_mut()
            .expect("a run is open")
            .push((n.id.as_str(), depth));
    }
    runs.into_iter()
        .filter(|run| run.len() >= 2)
        .flatten()
        .collect()
}

/// The page and layout unit of a run, where it has one: the unit an item [`marker_items`] opens
/// holds (decision #138).
pub(crate) fn unit_of(node: &crate::Node) -> Option<(&crate::NodeId, u32)> {
    text_run_attributes(node)
        .and_then(|a| a.layout_unit)
        .map(|u| (&node.parent, u))
}

/// How `node` goes on in the inferred list item holding `unit` (decision #138), whose last run is
/// `prev`, where no other join took it: a run of that unit is the item's, since the units rule
/// read it as one piece of text with the marker. A word processor draws its bullet in a
/// marked-content sequence of its own, so the item's text was otherwise a block apart and the item
/// held its marker alone. On a line of its own where it opens one, and along the line with one
/// space where the page drew one (`space`) or its ink does not run on; counted as the units rule's
/// joins are. Called by both projections.
pub(crate) fn item_continues(
    unit: Option<(&crate::NodeId, u32)>,
    prev: &crate::Node,
    node: &crate::Node,
    space: bool,
    pitch: &PitchReference,
) -> Option<(&'static str, &'static str)> {
    if unit.is_none() || unit_of(node) != unit {
        None
    } else if on_different_lines(prev, node) {
        Some(("\n", LAYOUT_UNIT_LINE_JOINS))
    } else if !space && ink_contiguous(prev, node, pitch) {
        Some(("", LAYOUT_UNIT_GAP_JOINS))
    } else {
        Some((" ", LAYOUT_UNIT_GAP_JOINS))
    }
}

/// Where a run sits in a tagged list, or `None` for anything that is not in one.
///
/// Reads the document's own `/S` types — `L`, `LI`, `Lbl`, `LBody` (PDF 32000 §14.8.4.3) — after
/// its `/RoleMap` has been applied.
///
/// **An `L` ancestor is required, not just an `Lbl` leaf.** `/Lbl` is also the label of a table of
/// contents item and of a note, and a projection that turned those into bullets would be
/// inventing a list the document did not draw. **Still refused, where headings no longer are**:
/// decision #29 lets the reader infer a heading from measured type, declared on the artifact,
/// and nothing comparable measures a list — a bullet glyph is a character, not a type size, and
/// reading structure off it would be the inference with neither the measurement nor the
/// declaration.
///
/// **No bullet glyph, no hanging indent, no font name.** An untagged document grows no list here;
/// its bullet characters are runs like any other and project as the text they are — unless the
/// caller asks [`marker_items`] for them, a rule of its own (decision #138).
///
/// **A DOCX `<w:numPr>`** (decision #136) is the second declared source: the paragraph names a
/// numbering, at a level, and Word renders its marker from `word/numbering.xml` — so the marker is
/// no byte of the record, and the item projects `- ` as every item here does.
pub(crate) fn list_role(node: &crate::Node) -> Option<ListRole> {
    // Decision #136: a DOCX paragraph's declared numbering, at its `<w:ilvl>`, unless it is a
    // heading too; a heading's numbering is the heading's. Its runs join as one paragraph's do,
    // `paragraph_seam`'s rule, so the role names no element.
    if let crate::NodeAttributes::OfficeRun(a) = &node.attributes {
        return a
            .list_level
            .filter(|_| a.heading_level.is_none())
            .map(|level| ListRole {
                depth: level as usize,
                label: false,
                item: false,
                reads_on: false,
                at: None,
                pitch: None,
                element: None,
            });
    }
    let Some(crate::StructuralLocator::PdfTagged(t)) = node.structural_locator.as_ref() else {
        return None;
    };
    let path = t.standard_role_path.as_ref().unwrap_or(&t.role_path);
    // Decision #184: the list role is read **outward** from the innermost role, past a wrapper
    // that states no structure of its own. Reading only the innermost role found a list item
    // solely where the producer put text in the `/Lbl`, `/LBody` or `/LI` itself, which is the
    // minority shape: Chrome wraps every block's content in a `/NonStruct`, and PDF 32000-1's own
    // list example puts a `/P` inside the `/LBody`. Any other role stops the walk, because the run
    // belongs to that structure and not to the item — a table cell or a figure inside a list item
    // is not the item.
    let mut found = None;
    for role in path.iter().rev() {
        match role.as_str() {
            "Lbl" => {
                found = Some((true, false));
                break;
            }
            "LBody" => {
                found = Some((false, false));
                break;
            }
            "LI" => {
                found = Some((false, true));
                break;
            }
            "NonStruct" | "Span" | "P" | "Link" => {}
            _ => return None,
        }
    }
    let (label, item) = found?;
    // Nesting comes from nested `/L`, which is how PDF spells a sub-list. Depth 0 is the
    // outermost list, and an `Lbl` with no `/L` above it is not a list item at all.
    let lists = path.iter().filter(|s| s.as_str() == "L").count();
    Some(ListRole {
        depth: lists.checked_sub(1)?,
        label,
        item,
        reads_on: false,
        at: node
            .native_locator
            .run_locator()
            .map(|l| (l.page, l.origin_y)),
        pitch: None,
        element: t.block_element,
    })
}

/// [`list_role`] for `nodes[i]`, with its font's glyph pitch and whether its element's text reads on
/// ([`reads_on`]), read across the runs the element holds from here up to the first space: a
/// producer that draws a glyph at a time writes `ii.` as `i`, `i`, `.` (decision #128).
pub(crate) fn list_role_at(
    nodes: &[crate::Node],
    i: usize,
    pitch: &PitchReference,
) -> Option<ListRole> {
    let node = nodes.get(i)?;
    let role = list_role(node)?;
    let mut text = String::new();
    for node in nodes[i..].iter().take(8) {
        if list_role(node).map(|r| r.element) != Some(role.element) {
            break;
        }
        text.push_str(node.reading_text());
        if text.trim_start().contains(char::is_whitespace) {
            break;
        }
    }
    Some(ListRole {
        reads_on: reads_on(&text),
        pitch: text_run_attributes(node)
            .and_then(|t| pitch.get(&(t.font_id.as_str(), t.font_size)))
            .map(|m| m.pitch),
        ..role
    })
}

/// Decision #136 (review). A DOCX list run's role as both projections write it: the open item's,
/// where the run goes on in it (`seam`); at the top with no item open; with one open, at the depth
/// its `<w:ilvl>` was set at where an open item set it, one level under the deepest open item set
/// shallower otherwise. `levels` holds the `<w:ilvl>` each depth of the open list was set at, the
/// caller's to keep between runs. A list starting at level two, or jumping from level one to four,
/// read `    - item` — an indented code block — or lazy text, and in HTML a `<ul>` holding only
/// `<ul>`s; and levels 2, 3, 2 set the third item under the second, not beside the first. Every
/// other run's role is its own.
pub(crate) fn docx_item(
    node: &crate::Node,
    role: ListRole,
    open: Option<ListRole>,
    levels: &mut Vec<usize>,
    seam: bool,
) -> ListRole {
    if docx_paragraph(node).is_none() {
        return role;
    }
    match open {
        Some(open) if seam => return open,
        Some(_) => {}
        None => levels.clear(),
    }
    while levels.last().is_some_and(|&level| level > role.depth) {
        levels.pop();
    }
    if levels.last() != Some(&role.depth) {
        levels.push(role.depth);
    }
    ListRole {
        depth: levels.len() - 1,
        ..role
    }
}

/// Whether a list run's `text` reads on from the item before (decision #128): it opens lowercase,
/// as a tagged line its column wrapped does ([`opens_lowercase`]), with no label of its own — a
/// letter or a roman numeral closed by `.` or `)` as [`is_label_head`] reads one, spaced or not,
/// or Word's second-level bullet `o`.
fn reads_on(text: &str) -> bool {
    let head = text.split_whitespace().next().unwrap_or_default();
    let label = head.find(['.', ')']).map(|end| &head[..=end]);
    opens_lowercase(text) && head != "o" && !label.is_some_and(is_label_head)
}

/// Whether `text` opens lowercase: the rest of a sentence, not the start of one.
fn opens_lowercase(text: &str) -> bool {
    text.trim_start().starts_with(char::is_lowercase)
}

/// A run's position in a tagged list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListRole {
    /// Nesting depth, zero-based: one `/L` deep is `0`.
    pub(crate) depth: usize,
    /// Whether this run is the item's `/Lbl` — the marker the document itself drew.
    pub(crate) label: bool,
    /// Whether the innermost list role holding this run is the `/LI` itself, with no `/Lbl` or
    /// `/LBody` between — a marker a producer drew in the `/LI`, or (decision #184) the item's own
    /// text under a wrapper that states no structure, as Chrome's `/NonStruct` does.
    pub(crate) item: bool,
    /// Whether the run's element reads on from the item before, where [`list_role_at`] read it.
    pub(crate) reads_on: bool,
    /// The run's page and baseline, where its locator has them.
    pub(crate) at: Option<(u32, i64)>,
    /// The glyph pitch of the run's font, where [`list_role_at`] measured it.
    pub(crate) pitch: Option<i64>,
    /// The `/Lbl`, `/LBody` or `/LI` holding the run, where the file numbers it (decision #84).
    pub(crate) element: Option<crate::PdfObjectNumber>,
}

impl ListRole {
    /// Whether this run goes on in `open`, the item the previous run was in: a run at its depth
    /// that is no `/Lbl`, after that item's `/Lbl`, in the same element, or where the file leaves
    /// either unnumbered; or a body set nowhere below the open run, after a marker drawn in the
    /// `/LI` itself or reading on ([`reads_on`]) where a column break carried a bullet into a new
    /// `/LBody`. Two numbered bodies are otherwise two items (decision #128).
    pub(crate) fn continues(self, open: Option<ListRole>) -> bool {
        open.is_some_and(|open| {
            !self.label
                && open.depth == self.depth
                && (open.label
                    || self.element.is_none()
                    || open.element.is_none()
                    || self.element == open.element
                    || (!self.item && !self.below(open) && (open.item || self.reads_on)))
        })
    }

    /// Whether this run sits on a lower line than `open`'s on one page: its baseline further down
    /// the top-left system than [`same_line`]'s tolerance of the open run's font allows.
    fn below(self, open: ListRole) -> bool {
        matches!((self.at, open.at), (Some((page, y)), Some((open_page, open_y)))
            if page == open_page
                && y > open_y
                && !open.pitch.is_some_and(|pitch| on_one_baseline(y, open_y, pitch)))
    }

    /// The census code a join into `open` counts under, where [`Self::continues`] says it joins:
    /// none after the item's own `/Lbl`, which PDF 32000 pairs with its body;
    /// [`BLOCK_ELEMENT_RUN_JOINS`] inside one numbered element; and otherwise
    /// [`GFM_LIST_ITEM_RUN_JOINS`], the guess.
    pub(crate) fn join_code(self, open: ListRole) -> Option<&'static str> {
        if open.label {
            None
        } else if self.element.is_some() && self.element == open.element {
            Some(BLOCK_ELEMENT_RUN_JOINS)
        } else {
            Some(GFM_LIST_ITEM_RUN_JOINS)
        }
    }
}

/// The next run, when this one ends in a line-break hyphen and that run finishes the word.
///
/// Returns the run to consume and the joined text: the head's emitted text without its trailing
/// `-`, followed by the tail's.
///
/// # The rule, and why each clause is in it
///
/// The head's **emitted** text — after [`normalize`], the same bytes the map would have covered —
/// ends in an ASCII `-` with a letter in front of it; the very next node in reading order is a
/// plain paragraph run on the same page **and on a different baseline**; and its emitted text
/// starts with a letter.
///
/// - **A different baseline**, so only a hyphen at the end of a *line* is a candidate. See
///   [`on_different_lines`] — without this the rule welds two fragments of one line together and
///   deletes a compound hyphen the author wrote, which is measured and not hypothetical.
/// - **A letter in front of the hyphen**, so a run ending `foo -` is left alone. A dash standing
///   as its own word is punctuation the page drew, and closing it up would delete a character the
///   document meant.
/// - **The immediately next node**, so an annotation, a form field or a run of another table
///   between the halves stops the join. A rule that reached past intervening nodes would be
///   reordering the document to make a word.
/// - **The same page**, by parent page record.
/// - **Neither half is a heading, a list item or a cell.** Joining across a block boundary would
///   pull source text through syntax this exporter wrote — and by the time this is asked, a
///   heading's `#` marker is already on the string. The head is known to be neither a cell run nor
///   a list item because the projection has already routed those elsewhere; the tail is checked
///   here because nothing else has looked at it.
/// - **Both halves are page furniture, or neither is.** See [`is_page_artifact`]: a running head
///   is the one block boundary no other clause here can see, and welding one onto body text
///   fabricates a word and destroys the addressability rule 1 promises. A header or footer the
///   reader found on an untagged page is furniture too ([`is_furniture`]).
///
/// **Pairwise, once.** Three runs breaking one word twice join the first pair and leave the second
/// hyphen where it is. A bound rather than an oversight: the census still balances, the segment
/// still names exactly the runs it came from, and no fixture or corpus document does it.
///
/// # This rejoins nothing in the representation
///
/// `docs/history/10-V11-SCOPE.md` §5: a cosmetic is export-only. `extract` still emits `hyphen-` and
/// `ated` as two `Extracted` runs with the hyphen verbatim, and
/// `hyphenated_line_breaks_are_not_rejoined_and_that_is_the_policy` is the test that keeps it that
/// way. **A quote of the joined word therefore does not ground** — no element contains it — which
/// is the right answer for a word the page drew in two pieces, not a defect in the verifier.
pub(crate) fn hyphen_tail<'a>(
    head: &crate::Node,
    head_text: &str,
    next: Option<&'a crate::Node>,
    owner: &std::collections::HashMap<&str, usize>,
) -> Option<(&'a crate::Node, String)> {
    let stem = head_text.strip_suffix('-')?;
    if !stem.chars().next_back().is_some_and(char::is_alphabetic) || heading_level(head).is_some() {
        return None;
    }
    let (next, tail) = line_tail(head, next, owner)?;
    Some((next, format!("{stem}{tail}")))
}

/// The run after `head` that finishes a word broken at the end of `head`'s line, and its emitted
/// text: [`hyphen_tail`]'s clauses on the tail, which [`lone_hyphen_tail`] shares.
fn line_tail<'a>(
    head: &crate::Node,
    next: Option<&'a crate::Node>,
    owner: &std::collections::HashMap<&str, usize>,
) -> Option<(&'a crate::Node, String)> {
    let next = next?;
    if next.parent != head.parent
        || dropped_code(next.kind).is_some()
        || owner.contains_key(next.id.as_str())
        || heading_level(next).is_some()
        || list_role(next).is_some()
        || is_furniture(head) != is_furniture(next)
        || region_of(head) != region_of(next)
        || !on_different_lines(head, next)
    {
        return None;
    }
    let tail = normalize(next.reading_text());
    tail.starts_with(char::is_alphabetic)
        .then_some((next, tail))
}

/// The next run, when this one is a line's last hyphen drawn as a run of its own (decision #160):
/// the run the open block ended on ends in a letter and its ink meets the hyphen's on one line,
/// with no space drawn between, [`hyphen_tail`]'s clauses hold for the run after, and that run
/// opens in lower case. Returns that run and its emitted text, which goes onto the open block with
/// no separator, the hyphen counted in [`HYPHENATION_REJOIN_DROPPED`] as [`hyphen_tail`]'s is.
///
/// **Lower case**, because a word the line broke goes on in its own case, and a capital after a
/// line's last hyphen is a compound's next word: `Dupont-` / `Steilacoom` (decision #81's case),
/// `Eco-` / `Circle`, `ex-` / `For example`. A compound whose next word is in lower case
/// (`cost-` / `effective`) closes up as [`hyphen_tail`] closes one drawn in one run: telling the
/// two apart needs a dictionary, the policy this module's header states.
///
/// A producer that sets each line in a marked-content sequence of its own can put the break's
/// hyphen in one of its own too, so the hyphen was a block and both halves of the word were
/// blocks: opendataloader-bench `01030000000001` read `mod` / `-` / `el`. Where nothing declared
/// sequences, the hyphen joined its line and the next line never closed the word up, since
/// [`hyphen_tail`] reads a run's own text and `-` has no letter in front of it.
///
/// **Not in an address**: where the word the hyphen ends — the open block's text after its last
/// space — holds a `/`, an `@` or `www.`, the hyphen is the URL's or the email's own, since a line
/// breaks an address at its characters and no typesetter hyphenates one. ParseBench-2's text pages
/// break links that way (`…esa-supply-use-input-` / `tables/…`), and without this clause wrote
/// `inputtables`.
///
/// **Not after a word typesetting does not break**: one that holds a hyphen already, which is a
/// compound or a slug broken at its own hyphen (`state-of-the-` / `art`; a link's last line,
/// `…-pelo-temporal-` / `cjmg9….html`, whose `/` is lines back), or one with no lower-case letter,
/// which is an acronym or a capital in front of a compound's next word (`HWCVD-` / `deposited`,
/// `X-` / `ray`).
///
/// **Not onto a tail marked otherwise than the hyphen**, since the joined text is written in the
/// hyphen's marks and the tail's would be lost: `per-` / `~~sonal~~` wrote `personal` with no
/// strikeout.
///
/// `prev` is the open block's last run, `None` where no block is open or the open block is a
/// heading, a list item or a cell, and `block` the open block's text. The run before the hyphen
/// must end in a letter **in its own text**, and the hyphen's run may not open with a space, so
/// `foo ` + `-` and `foo` + ` -` are a dash standing as its own word, as [`hyphen_tail`] has it; a
/// hyphen inside a line is the author's, as there, since the run after must be on another line.
/// **Drawn after the word**: where no stretch read right to left holds both, the hyphen abuts the
/// word by [`ink_contiguous`] and its advance ends past the word's, which refuses a hyphen drawn
/// back over the word, since no producer's own sequence declares the order of two runs it set
/// apart. Not [`ink_sequenced`]: its reach needs a glyph measured twice in the word's face and
/// bounds overlap at one glyph, and ParseBench-2 breaks both — `manu` in a face drawn once
/// (`deloitte-2025-global-automotive-consumer-study-january-2025_p17`), and a hyphen set 475
/// centipoints inside a justified letter's advance (`text_multicolumns__simple2col2`).
///
/// **The tail opens the next line**, not the hyphen's line going on: a run within [`same_line`]'s
/// tolerance of the hyphen's baseline, measured in the hyphen's face or else the word's, is a
/// line set skewed, as the paragraph reads it, where `non` / `-` / `escrowed` three centipoints
/// lower closed up `nonescrowed`. Where neither face is measured the tolerance is unknown and the
/// hyphen stays: a missed join reads as the page drew it. Kept here: [`line_tail`]'s exact test is
/// the same-run rule's too.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lone_hyphen_tail<'a>(
    prev: Option<&crate::Node>,
    block: &str,
    node: &crate::Node,
    text: &str,
    next: Option<&'a crate::Node>,
    owner: &std::collections::HashMap<&str, usize>,
    pending_space: bool,
    stretches: &Stretches<'_>,
    pitch: &PitchReference,
) -> Option<(&'a crate::Node, String)> {
    let prev = prev.filter(|_| {
        text == "-" && !pending_space && !node.reading_text().starts_with(char::is_whitespace)
    })?;
    let end = |n: &crate::Node| {
        let l = n.native_locator.run_locator()?;
        Some(l.origin_x + l.advance?)
    };
    if prev.parent != node.parent
        || is_furniture(prev) != is_furniture(node)
        || region_of(prev) != region_of(node)
        || on_different_lines(prev, node)
        || !prev.reading_text().ends_with(char::is_alphabetic)
        || !read_together(stretches, prev, node).unwrap_or_else(|| {
            ink_contiguous(prev, node, pitch)
                && end(prev)
                    .zip(end(node))
                    .is_some_and(|(word, hyphen)| hyphen > word)
        })
    {
        return None;
    }
    let word = block.rsplit(char::is_whitespace).next().unwrap_or_default();
    if word.contains(&['/', '@', '-'][..])
        || word.contains("www.")
        || !word.chars().any(char::is_lowercase)
    {
        return None;
    }
    let face = |n: &crate::Node| {
        let a = text_run_attributes(n)?;
        pitch.get(&(a.font_id.as_str(), a.font_size)).copied()
    };
    let along = |tail: &crate::Node| {
        line_key(node)
            .zip(face(node).or_else(|| face(prev)))
            .is_none_or(|(line, measure)| same_line(line, tail, measure))
    };
    line_tail(node, next, owner).filter(|(tail, text)| {
        text.starts_with(char::is_lowercase) && Style::of(tail) == Style::of(node) && !along(tail)
    })
}

/// How many characters already painted [`overprinted_runs`] reads under one run, so a page printing
/// thousands of characters over one place costs no more than this a run.
const OVERPRINT_CHARS_READ: usize = 1024;

/// The runs a page painted over what it had already painted (decision #110), which both projections
/// write once: the characters already painted across a run's own extent, in the same font at the
/// same size, within an eighth of a glyph of its baseline and short of its end by no more, are the
/// run's own characters in order, wherever the run boundaries of the two paintings fall. The sequence
/// is what is compared, never a character's place, and a run's extent ends where the next run on its
/// baseline starts: a font's stated advance can run past the next glyph, as `celle`'s two `l`s stand
/// 240 apart under an advance of 490. A step under a third of the advance is not the next glyph, it
/// is a copy. A glyph is the run's own width per character, no wider than the document's measure of
/// the font ([`FontMeasure`]), so a run stretched across a table's row reaches no further than its
/// font. A lone character counts only beside another copy, since a letter of unrelated text set over
/// this text can land on its twin by chance. The first painting stands, and a later one is read
/// against it alone. A run with no width has no extent to read, a table's runs are its cells' to
/// place, and a run in `left_out` is no painting (decision #139, review: flagged text left out on
/// request is no copy's original, or the copy a reader sees would go with it). ParseBench content
/// faithfulness 0.6747 -> 0.6751, 10 pages up and none down; semantic formatting 0.5127 -> 0.5131,
/// one up and one down; tables, charts and visual grounding unchanged on every page;
/// opendataloader-bench unchanged on every document.
pub(crate) fn overprinted_runs<'a>(
    nodes: &'a [crate::Node],
    owner: &std::collections::HashMap<&str, usize>,
    left_out: &std::collections::BTreeSet<&str>,
    pitch: &PitchReference,
) -> std::collections::BTreeSet<&'a str> {
    // By baseline, then by where a character starts.
    let mut rows: std::collections::BTreeMap<
        i64,
        std::collections::BTreeSet<(i64, char, i64, &str)>,
    > = Default::default();
    // Each run read, with whether it is a copy and whether it draws one character.
    let mut read: Vec<(&str, bool, bool)> = Vec::new();
    let mut page = None;
    for (k, node) in nodes.iter().enumerate() {
        let (Some(a), Some(at)) = (text_run_attributes(node), node.native_locator.run_locator())
        else {
            continue;
        };
        let Some(stated) = at.advance else {
            continue;
        };
        let (font, size, x, y) = (a.font_id.as_str(), a.font_size, at.origin_x, at.origin_y);
        let step = match nodes
            .get(k + 1)
            .and_then(|n| n.native_locator.run_locator())
        {
            Some(next) if next.origin_y == y => next.origin_x.saturating_sub(x),
            _ => stated,
        };
        let advance = if step.saturating_mul(3) >= stated {
            stated.min(step)
        } else {
            stated
        };
        let chars = i64::try_from(node.text.chars().count()).unwrap_or(i64::MAX);
        let width = advance.checked_div(chars).unwrap_or(0);
        let measure = pitch.get(&(font, size));
        let glyph = measure.map_or(0, |m| width.min(m.pitch));
        let drawn = || node.text.chars().filter(|c| !c.is_whitespace());
        let id = node.id.as_str();
        if glyph <= 0 || owner.contains_key(id) || left_out.contains(id) || drawn().next().is_none()
        {
            continue;
        }
        if page.replace(at.page) != Some(at.page) {
            rows.clear();
        }
        let reach = glyph / 8;
        let from = (x.saturating_sub(reach), '\0', i64::MIN, "");
        let to = (
            x.saturating_add(advance).saturating_sub(reach),
            '\0',
            i64::MIN,
            "",
        );
        let mut under: Vec<(i64, char)> = rows
            .range(y.saturating_sub(reach)..=y.saturating_add(reach))
            .flat_map(|(_, row)| row.range(from..to))
            .filter(|p| p.2 == size && p.3 == font)
            .take(OVERPRINT_CHARS_READ)
            .map(|p| (p.0, p.1))
            .collect();
        under.sort_unstable();
        let copy = under.iter().map(|u| u.1).eq(drawn());
        read.push((node.id.as_str(), copy, drawn().nth(1).is_none()));
        if !copy {
            let row = rows.entry(y).or_default();
            for (i, c) in (0i64..).zip(node.text.chars()) {
                if !c.is_whitespace() {
                    row.insert((x.saturating_add(i * width), c, size, font));
                }
            }
        }
    }
    let copy_at = |k: Option<usize>| k.and_then(|k| read.get(k)).is_some_and(|r| r.1);
    read.iter()
        .enumerate()
        .filter(|&(k, r)| r.1 && (!r.2 || copy_at(k.checked_sub(1)) || copy_at(Some(k + 1))))
        .map(|(_, r)| r.0)
        .collect()
}

/// Whether `node` continues the heading unit the open block's last run `prev` belongs to (decision
/// #38): both are inferred headings carrying one `layout_unit` on one page, and `node` opens a new
/// line — a heading the reader set on two lines. **Body text keeps its line breaks**: joining a unit
/// of prose with a space was measured and lost ParseBench content faithfulness on 170 pages, since a
/// list set without markers reads as one paragraph once joined, and a bold title line read as a
/// title only while it stood on a line of its own. Decision #109 joins plain body lines keeping the
/// break ([`body_line_continues`]). Called by both projections.
///
/// Decision #47: a label — level 7 — keeps its lines, as body text does, unless its column wrapped
/// it: `node` opens a line [`wrapped_labels`] names. Two labels set one under the other, `ARTICLE
/// 11` over `DIVIDEND EQUIVALENTS`, are two, and joined each would stop being the line it names;
/// `NOTICE OF PUBLIC` over `HEARING` in a newspaper's narrow column is one.
///
/// Decision #81: a line of bold body text — its runs bold, none an inferred heading — continues the
/// bold line above it in one layout unit where its column wrapped it, `node` opening a line
/// [`wrapped_labels`] names: a bold sentence set on two lines is one span, which a reader keyed by
/// the phrase finds, and bold lines set one under the other keep their lines.
pub(crate) fn unit_continues(
    prev: &crate::Node,
    node: &crate::Node,
    wrapped: &std::collections::BTreeSet<&str>,
) -> bool {
    let unit = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| a.inferred_heading)
            .and_then(|a| a.layout_unit.map(|u| (u, a.inferred_heading_level)))
    };
    let label = unit(node).is_some_and(|(_, level)| level.unwrap_or(1) > 6);
    let bold_body = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| !a.inferred_heading && a.bold)
            .and_then(|a| a.layout_unit)
    };
    prev.parent == node.parent
        && on_different_lines(prev, node)
        && ((unit(prev).is_some()
            && unit(prev) == unit(node)
            && (!label || wrapped.contains(node.id.as_str())))
            || (bold_body(prev).is_some()
                && bold_body(prev) == bold_body(node)
                && wrapped.contains(node.id.as_str())))
}

/// Decision #141. Whether two runs read as headings may join by the unit clauses across the
/// marked-content sequences they sit in: both are inferred headings or labels, and neither
/// sequence is one a structure element cites — a bare `PdfMcid`, or no locator. A page that opens
/// a sequence at every word or line and has no tree to bind them says nothing about where its
/// text joins, and [`sequence_join`] joins across sequences only where a tree does; so a heading
/// set word by word was a `#` line per word. The heading rule read these runs as one line and the
/// units rule as one unit, and the unit clauses join them as they join an untagged page's. Body
/// text keeps its blocks. Called by both projections.
pub(crate) fn unbound_heading_pair(prev: &crate::Node, node: &crate::Node) -> bool {
    let unbound = |n: &crate::Node| {
        matches!(
            n.structural_locator,
            None | Some(crate::StructuralLocator::PdfMcid(_))
        )
    };
    let heading = |n: &crate::Node| text_run_attributes(n).is_some_and(|a| a.inferred_heading);
    unbound(prev) && unbound(node) && heading(prev) && heading(node)
}

/// Whether `node` continues, on a line of its own, the plain body text `prev` belongs to (decision
/// #109): both runs of one layout unit on one page, neither read as a heading nor bold, `node`
/// opening a new line. The lines stay lines, so a list set without markers still reads a line at a
/// time, and the block holds the piece of text the unit read: a paragraph, which this projection used
/// to write as a block per line. A bold line keeps its own block, where a title reads as one, and a
/// mark set beside a heading, which shares its unit, is no line of the heading. Called by both
/// projections.
pub(crate) fn body_line_continues(prev: &crate::Node, node: &crate::Node) -> bool {
    let unit = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| !a.inferred_heading && !a.bold)
            .and_then(|a| a.layout_unit)
    };
    prev.parent == node.parent
        && unit(prev).is_some()
        && unit(prev) == unit(node)
        && on_different_lines(prev, node)
}

/// The pair [`script_continues`] needs: one parent, one layout unit and different lines.
/// [`body_line_continues`]'s test minus its **bold** clause (decision #186) and minus its
/// **heading** clause (decision #200).
///
/// **Why the bold clause is the wrong test here.** `body_line_continues` decides whether two
/// *lines* are one block, and excludes bold so that a bold line keeps its own block — a title or a
/// label (decision #47) reads as one, and welding it onto the body around it is what that clause
/// prevents. But the two runs here are **not two lines**: they are one line with a mark raised off
/// its baseline, which is why `on_different_lines` is true of them at all. Asking whether a bold
/// line may join the body says nothing about whether a mark may stay on the line it is drawn on,
/// and answering the second question with the first stranded every mark on a bold line.
///
/// **The heading exclusion went the same way, and for the same kind of reason** (decision #200).
/// It stood on the reading that a mark set beside a heading shares the heading's unit and is no
/// line of it — decision #131's own clause, which decision #186 looked at and kept deliberately.
/// The documents say otherwise. Excluding the heading did not keep a mark off it: it cut the
/// heading in half. A bold heading carrying a footnote caller after its first word was written as
/// **two headings**, `# Results` over `# and Discussion`, and the ground truth joins the caller to
/// the heading's text — opendataloader-bench `01030000000199` heads a section
/// `Upstage universal OCR model E2E performance evaluation1`, caller and all, where this engine
/// wrote `## evaluation` and then a spurious `### 1`. Four of those 200 documents carry the shape,
/// and on `01030000000185` an author list came out as seventeen lines, split by its own `∗†`
/// affiliation markers.
///
/// A heading's mark now pairs, so a mark stays on the line it was drawn on whether or not that
/// line is a heading. What a mark still cannot do is join two *different* lines:
/// `on_different_lines` is true of a mark pair only because the mark sits off its own line's
/// baseline, and every other clause here — one parent, one layout unit, and
/// [`script_continues`]'s own geometry — is untouched.
///
/// Measured: on an untagged page `12<sup>th</sup> from …` read as one line where nothing was bold
/// and as two or three blocks as soon as any of the three runs was, the geometry being identical.
fn mark_pair_shares_a_unit(prev: &crate::Node, node: &crate::Node) -> bool {
    let unit = |n: &crate::Node| text_run_attributes(n).and_then(|a| a.layout_unit);
    prev.parent == node.parent
        && unit(prev).is_some()
        && unit(prev) == unit(node)
        && on_different_lines(prev, node)
}

/// Whether `node` goes on along `prev`'s line across a raised or lowered mark (decision #131),
/// `Some(true)` with one space and `Some(false)` with none: either run set as a superscript or a
/// subscript, the two sharing a parent, a layout unit and no heading ([`mark_pair_shares_a_unit`] —
/// decision #186 dropped the bold clause this read through [`body_line_continues`]), and `node` drawn after
/// `prev` — starting right of it, set back over its reach ([`ink_reach`]) by no more than one of its
/// glyphs or, where `prev` has no measure to cap its advance by, past the whole of its advance — on
/// a baseline less than two of the larger run's median glyphs from `prev`'s: about an em
/// ([`FontMeasure::word_gap`] reads a median glyph as half of one), where `scripts.rs` sets a script
/// within half its line's em of it. Measured from the glyphs the page draws, since `font_size` is
/// the `Tf` operand, which a page that scales its text by the matrix sets at 1; and two glyphs, not
/// one, since a median glyph runs under half an em: of the 2,277 such pairs a mark makes in the 236
/// benchmark documents this join first moved, 312 lie more than one glyph off and none two. A mark
/// sits off its line's baseline, so the line break written there was never on the page. **A known limit**: a column of vertical text, whose glyphs the script
/// rule may read as marks, sets each glyph within a glyph of the one above, and one set just right
/// of it joins. The space goes in where the page drew one: in either run's text,
/// or a gap that [`ink_contiguous`] reads as a word gap. Called by both projections.
pub(crate) fn script_continues(
    prev: &crate::Node,
    node: &crate::Node,
    pitch: &PitchReference,
) -> Option<bool> {
    let script = |n: &crate::Node| text_run_attributes(n).is_some_and(|a| a.script.is_some());
    let (Some(a), Some(b)) = (
        prev.native_locator.run_locator(),
        node.native_locator.run_locator(),
    ) else {
        return None;
    };
    // Decision #186's second half. [`pitch_reference`] measures a `(font_id, font_size)` pair only
    // where two runs carry it, so a face the document draws **once** — a lone bold ordinal, a lone
    // raised cut — had no entry and this read 0, collapsing the bound to 0 and refusing every
    // pair. Where the reference has no measure the run's own glyph is measured from the run: its
    // advance over the codes it draws, which is the single sample `pitch_reference` declined to
    // take a median of. That bar is there so a document-wide figure is corroborated before a word
    // gap or a line tolerance rests on it; this bound asks only how big the glyphs in *these two
    // runs* are, and the answer is on the runs. Strictly a widening of 0, so no pair that joins
    // today can stop joining.
    let glyph = |n: &crate::Node| {
        let a = text_run_attributes(n);
        a.and_then(|t| pitch.get(&(t.font_id.as_str(), t.font_size)))
            .map(|m| m.pitch)
            .or_else(|| {
                let codes = i64::try_from(a?.char_codes.len()).ok()?;
                let advance = n.native_locator.run_locator()?.advance?;
                (codes > 0 && advance > 0).then(|| advance / codes)
            })
            .unwrap_or(0)
    };
    let along = b.origin_x > a.origin_x
        && (a.origin_y - b.origin_y).abs() < 2 * glyph(prev).max(glyph(node))
        && match ink_reach(prev, pitch) {
            Some((reach, measure)) => b.origin_x - reach >= -measure.pitch,
            None => a.advance.is_some_and(|w| b.origin_x >= a.origin_x + w),
        };
    ((script(prev) || script(node)) && along && mark_pair_shares_a_unit(prev, node)).then(|| {
        prev.reading_text().ends_with(char::is_whitespace)
            || node.reading_text().starts_with(char::is_whitespace)
            || !ink_contiguous(prev, node, pitch)
    })
}

/// Whether `node` continues, on a line of its own, the label `prev` belongs to (decision #65): both
/// labels — level 7 — of one layout unit on one page, `node` opening a new line that its column did
/// not wrap ([`unit_continues`] joins those). The lines stay lines, each written bold as before, in
/// one block: `IN THE MATTER OF THE` over `PETITION OF Erika Kristina` reads as one label, and
/// `ARTICLE 11` over `DIVIDEND EQUIVALENTS` is still two lines a reader can take one at a time.
/// Called by both projections.
pub(crate) fn label_line_continues(prev: &crate::Node, node: &crate::Node) -> bool {
    let unit = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| a.inferred_heading && a.inferred_heading_level.unwrap_or(1) > 6)
            .and_then(|a| a.layout_unit)
    };
    prev.parent == node.parent
        && unit(prev).is_some()
        && unit(prev) == unit(node)
        && on_different_lines(prev, node)
}

/// Whether `node` continues the heading line whose open block `block` is the section number or
/// marker of (decision #65): both inferred headings of one level, on the one line the heading rule
/// read — one line key — `node` drawn after `prev`, and `block` a number, a roman numeral or a
/// letter closed by `.` or `)`, or a bullet ([`is_label_head`]), and `node` holding a letter — a
/// title, where a folio's `6` beside its `7` is none. A tab set between `2.1.2` and its
/// title is wider than any word gap the ink joins bridge, so the two were headings of their own.
/// Only the gap after the number is bridged: two headings that share a baseline with nothing
/// numbering one of them — a bilingual page's `INTRODUCTORY NOTE` and `NOTE INTRODUCTIVE` — stay
/// two. Called by both projections.
///
/// **Or set beside it** (decision #98): a number set in a size or a weight of its own is no
/// heading of its title's level, nor on its title's line — `5` before `Fund Type`, a display `2.1`
/// before `WATERLOO IN HISTORIOGRAPHY` — and was a block of its own. It joins where it stands out,
/// a heading or bold, its title does too or the number is a heading, and the title opens just after
/// it: past the middle of `prev_box`, the measured box of the number's last run, within
/// [`NUMBER_TITLE_GAP_HEIGHTS`] of its heights of its right edge, its baseline inside it. A folio
/// set in a corner stands beside no title.
pub(crate) fn heading_number_continues(
    prev: &crate::Node,
    node: &crate::Node,
    block: &str,
    prev_box: Option<(i64, i64, i64, i64)>,
) -> bool {
    let level = |n: &crate::Node| {
        text_run_attributes(n)
            .filter(|a| a.inferred_heading)
            .map(|a| a.inferred_heading_level)
    };
    let drawn_after = match (
        prev.native_locator.run_locator(),
        node.native_locator.run_locator(),
    ) {
        (Some(a), Some(b)) => b.origin_x > a.origin_x,
        _ => false,
    };
    let one_line = level(prev).is_some()
        && level(prev) == level(node)
        && line_key(prev).is_some()
        && line_key(prev) == line_key(node)
        && drawn_after;
    let bold = |n: &crate::Node| text_run_attributes(n).is_some_and(|a| a.bold);
    let origin = node
        .native_locator
        .run_locator()
        .map(|b| (b.origin_x, b.origin_y));
    let beside = (level(prev).is_some() || bold(prev))
        && (level(prev).is_some() || level(node).is_some() || bold(node))
        && prev_box
            .zip(origin)
            .is_some_and(|((x0, y0, x1, y1), (x, y))| {
                2 * x >= x0 + x1
                    && x - x1 <= NUMBER_TITLE_GAP_HEIGHTS * (y1 - y0)
                    && (y0..=y1).contains(&y)
            });
    prev.parent == node.parent
        && (one_line || beside)
        && is_label_head(block.trim())
        && node.text.chars().any(char::is_alphabetic)
}

/// The measured box of the node at `index`, `x0, y0, x1, y1` in the declared system, where it has
/// one: what [`heading_number_continues`] reads a number's place by (decision #98).
pub(crate) fn measured_box(
    repr: &crate::DocumentRepresentation,
    index: usize,
) -> Option<(i64, i64, i64, i64)> {
    match repr.geometry_at(index) {
        Some(crate::GeometryPresence::Measured(r)) => Some((r.x0(), r.y0(), r.x1(), r.y1())),
        _ => None,
    }
}

/// Whether `node` continues `prev`'s block across the gap between them on one line (decision #68):
/// both runs of one layout unit on one page — the units rule's reading that they are one piece of
/// text — `node` on `prev`'s line ([`same_line`], measured by `prev`'s font), drawn after it and
/// set over it by no more than one of its glyphs. A gap the ink joins bridge never reaches here,
/// and a gap the units rule reads as two pieces of text is two units already. Decision #111: a run
/// with no reach, whose font gives it no width or which is the only run of its font and size and so
/// has no measure, goes on along its own baseline from a space it ends with, which the page drew: a
/// font without widths set a page's every word as a block. A run ending in no space is left apart,
/// since it may be part of a word. Called by both projections.
pub(crate) fn unit_gap_continues(
    prev: &crate::Node,
    node: &crate::Node,
    pitch: &PitchReference,
) -> bool {
    let unit = |n: &crate::Node| text_run_attributes(n).and_then(|a| a.layout_unit);
    let (Some(a), Some(b)) = (
        prev.native_locator.run_locator(),
        node.native_locator.run_locator(),
    ) else {
        return false;
    };
    let along = prev.parent == node.parent
        && unit(prev).is_some()
        && unit(prev) == unit(node)
        && b.origin_x > a.origin_x;
    along
        && match ink_reach(prev, pitch) {
            Some((reach, measure)) => {
                line_key(prev).is_some_and(|line| same_line(line, node, measure))
                    && b.origin_x - reach >= -measure.pitch
            }
            None => {
                line_key(prev) == line_key(node)
                    && prev.reading_text().ends_with(char::is_whitespace)
            }
        }
}

/// The runs that open a label's next line where the label's column wrapped it (decision #47,
/// folded into `-v12`): each names a line [`unit_continues`] joins to the label line above.
///
/// Two lines of one label unit, on one page, are one label where the second **starts where the
/// first does** (within its own height), **opens with no number or marker**, follows a first line
/// that **ends no sentence**, and **its first word, with its space, would not have fit** after the
/// first line within the text the label heads — the body lines read after its unit, up to the next
/// heading, that start where it starts, measured by the widest of them. A first line running past
/// that measure is set to another, and stays a line of its own. Measured on ParseBench: the
/// `NOTICE OF PUBLIC` / `HEARING` of a newspaper's narrow column joins, `ARTICLE 11` over
/// `DIVIDEND EQUIVALENTS` and a centred title's lines do not.
///
/// Decision #81: two lines of bold body text — every inked run bold, neither an inferred heading —
/// of one layout unit are asked the same, and two things more: a line set in capitals over one that
/// is not is a heading over its text, and a line ending in a hyphen keeps its line, since joined
/// across the break with a space it would write `Dupont- Steilacoom`, a space the page never set.
///
/// Decision #85: a tagged page carries no layout units, and a producer that tags each line of a
/// title as an element of its own leaves its lines apart. Two bold lines there whose first runs
/// are children of one kind of element are asked the same, the bold lines in a row standing for
/// the unit and the text they head being the body lines straight below that start where they
/// start — a tagged page has no inferred heading to stop at. And a second line opening with a
/// lowercase letter continues the first whatever that measure says: a title its author broke by
/// hand, `Building resilience` over `across markets`, reads on.
///
/// Decision #94: the heading rule reads a tagged page whose tree tags no heading, and a title set
/// on two lines there is two inferred headings with no unit to join them. A heading line's next
/// line of its level, under one parent element, set straight below it — within its own height,
/// and over it — continues it, as a unit's heading lines are one heading; unless the first line
/// ends a sentence or names what follows (`.`, `?`, `!`, `:`), ends in a hyphen, or is set in
/// capitals over a line that is not, or the second opens with a number or a marker. And labels
/// there join under one parent element only: `Select Board Meeting` over the date of its meeting,
/// each its own element, stay two.
pub(crate) fn wrapped_labels(repr: &DocumentRepresentation) -> std::collections::BTreeSet<&str> {
    // One line: its first inked run, its text, its box, and the label, heading and unit it carries.
    struct Line<'a> {
        first: &'a str,
        text: String,
        rect: Option<(i64, i64, i64, i64)>,
        label: bool,
        bold: bool,
        heading: bool,
        /// Decision #94: the level an inferred heading line carries, 1 where it states none.
        level: Option<u8>,
        unit: Option<u32>,
        page: u32,
        /// Decision #85: the structure-tree path above a tagged line's first run, its parent's.
        tagged: Option<&'a [String]>,
    }
    let payload = repr.payload();
    let mut lines: Vec<Line<'_>> = Vec::new();
    let mut open: Option<LineKey> = None;
    for (i, node) in payload.nodes.iter().enumerate() {
        let (Some(a), Some(key)) = (text_run_attributes(node), line_key(node)) else {
            open = None;
            continue;
        };
        if open != Some(key) {
            open = Some(key);
            lines.push(Line {
                first: "",
                text: String::new(),
                rect: None,
                label: false,
                bold: true,
                heading: false,
                level: None,
                unit: None,
                page: key.page,
                tagged: None,
            });
        }
        let Some(line) = lines.last_mut() else {
            continue;
        };
        line.text.push_str(&node.text);
        if node.text.trim().is_empty() {
            continue;
        }
        line.bold &= a.bold;
        if line.first.is_empty() {
            line.first = node.id.as_str();
            line.heading = a.inferred_heading;
            line.level = a
                .inferred_heading
                .then(|| a.inferred_heading_level.unwrap_or(1));
            line.label = a.inferred_heading && a.inferred_heading_level.unwrap_or(1) > 6;
            line.unit = a.layout_unit;
            line.tagged = match node.structural_locator.as_ref() {
                Some(crate::StructuralLocator::PdfTagged(t))
                    if t.derivation == crate::DerivationClass::Extracted
                        && t.role_path.len() > 1 =>
                {
                    Some(&t.role_path[..t.role_path.len() - 1])
                }
                _ => None,
            };
        }
        if let Some(crate::GeometryPresence::Measured(r)) = repr.geometry_at(i) {
            let b = (r.x0(), r.y0(), r.x1(), r.y1());
            line.rect = Some(line.rect.map_or(b, |o| {
                (o.0.min(b.0), o.1.min(b.1), o.2.max(b.2), o.3.max(b.3))
            }));
        }
    }
    let lines: Vec<(Line<'_>, (i64, i64, i64, i64))> = lines
        .into_iter()
        .filter_map(|l| l.rect.map(|r| (l, r)))
        .collect();
    let mut out = std::collections::BTreeSet::new();
    for i in 1..lines.len() {
        let ((a, ra), (b, rb)) = (&lines[i - 1], &lines[i]);
        let height = rb.3 - rb.1;
        // Two lines of a tagged page, under one parent element: what stands for a unit there.
        let one_parent =
            a.unit.is_none() && b.unit.is_none() && a.tagged.is_some() && a.tagged == b.tagged;
        let bold_body = a.bold
            && b.bold
            && !a.heading
            && !b.heading
            && ((a.unit.is_some() && a.unit == b.unit) || one_parent);
        let caps =
            |t: &str| t.chars().any(char::is_alphabetic) && !t.chars().any(char::is_lowercase);
        // Decision #94: a heading the rule read on a tagged page continues on its next line of its
        // level under one parent element, set straight below it within a line's height and over
        // it — as a layout unit's heading lines are one heading — unless the first line ends a
        // sentence, names what follows or ends in a hyphen, the second opens with a number or a
        // marker, or a line in capitals stands over one that is not.
        if a.heading
            && !a.label
            && a.level == b.level
            && one_parent
            && a.page == b.page
            && rb.1 >= ra.1
            && rb.1 - ra.3 <= height
            && rb.0 < ra.2
            && ra.0 < rb.2
            && !a.text.trim_end().ends_with(['?', '!', '.', ':', '-'])
            && !opens_with_label(&b.text)
            && (!caps(&a.text) || caps(&b.text))
        {
            out.insert(b.first);
            continue;
        }
        // Decision #94: on a tagged page, labels of one parent element only.
        let labels = a.label && b.label && (a.unit.is_some() || one_parent);
        if !(labels || bold_body)
            || (bold_body && caps(&a.text) && !caps(&b.text))
            || (bold_body && a.text.trim_end().ends_with('-'))
            || a.page != b.page
            || (ra.0 - rb.0).abs() > height
            || opens_with_label(&b.text)
            || a.text.trim_end().ends_with(['?', '!', '.'])
        {
            continue;
        }
        let below = lines[i..].iter().skip_while(|(l, _)| {
            l.page == a.page
                && if a.unit.is_some() {
                    l.unit == a.unit
                } else {
                    l.tagged == a.tagged && l.bold
                }
        });
        let heads = if a.unit.is_some() || a.tagged.is_none() {
            below
                .take_while(|(l, _)| l.page == a.page && !l.heading)
                .filter(|(_, r)| (r.0 - ra.0).abs() <= height)
                .map(|(_, r)| r.2)
                .max()
        } else {
            // A tagged page has no inferred heading to stop at: the body lines straight below.
            below
                .take_while(|(l, r)| l.page == a.page && (r.0 - ra.0).abs() <= height)
                .map(|(_, r)| r.2)
                .max()
        };
        let text = b.text.trim();
        let chars = i64::try_from(text.chars().count()).unwrap_or(i64::MAX);
        let word =
            i64::try_from(text.chars().take_while(|c| !c.is_whitespace()).count()).unwrap_or(0);
        let first_word = (1 + word) * (rb.2 - rb.0) / chars.max(1);
        let lowercase = a.unit.is_none() && a.tagged.is_some() && opens_lowercase(&b.text);
        if lowercase || heads.is_some_and(|edge| ra.2 <= edge + height && ra.2 + first_word > edge)
        {
            out.insert(b.first);
        }
    }
    out
}

/// Whether `text` opens with a number — `2`, `3.1.`, `(4)` — a roman numeral or a letter closed by
/// `.` or `)`, or a bullet, and then whitespace: a line that opens a heading or an item of its own.
fn opens_with_label(text: &str) -> bool {
    let text = text.trim_start();
    let Some((head, _)) = text.split_once(char::is_whitespace) else {
        return false;
    };
    is_label_head(head)
}

/// Whether `head` is a number — `2`, `3.1.`, `(4)` — a roman numeral or a letter closed by `.` or
/// `)`, or a bullet: what [`opens_with_label`] reads before the whitespace, and what
/// [`heading_number_continues`] reads as a whole block.
fn is_label_head(head: &str) -> bool {
    if head.chars().count() == 1 && "•·▪◦‣–—*-".contains(head) {
        return true;
    }
    let head = head.strip_prefix('(').unwrap_or(head);
    let body = head.trim_end_matches(['.', ')']);
    let closed = body.len() < head.len();
    let numbered = !body.is_empty()
        && body
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    let lettered = closed
        && (body.len() == 1 && body.bytes().all(|b| b.is_ascii_alphabetic())
            || !body.is_empty()
                && (body.bytes().all(|b| b"IVXLC".contains(&b))
                    || body.bytes().all(|b| b"ivxlc".contains(&b))));
    numbered || lettered
}

/// Whether the content stream marked this run as page furniture rather than flow content.
///
/// **Neither [`heading_level`] nor [`list_role`] can see this**, because both bail unless the
/// locator is [`crate::StructuralLocator::PdfTagged`] — so without an explicit test a running head
/// or a footer passes every other clause of [`hyphen_tail`] and joins onto the body run before it.
///
/// # Why that is a defect and not a curiosity
///
/// A page whose last body line ends in a soft hyphen and whose footer is the next node in reading
/// order projects `Rates may be recalcu-` + `Confidential draft` as **`recalcuConfidential`** — a
/// word that appears nowhere on the page, welded out of two streams the document itself declared
/// separate (PDF 32000 §14.8.2.2, and `ethos-parser-pdf`'s own binding rule: *artifact wins*).
///
/// It also breaks a promise [`to_markdown`] rule 1 makes out loud. Artifacts are kept in the
/// projection precisely so *a consumer that wants them gone drops them itself, knowing it did* —
/// and the per-run `source` segment is the only handle a consumer has for that. One segment
/// spanning body text and a running head takes the handle away.
///
/// **Equality rather than exclusion**, because a two-line running head may hyphenate exactly like
/// a paragraph. What may not happen is a join *across* the boundary.
pub(crate) fn is_page_artifact(node: &crate::Node) -> bool {
    matches!(
        node.structural_locator,
        Some(crate::StructuralLocator::PdfArtifact(_))
    )
}

/// [`is_page_artifact`], or a run the reader found to be a page's header or footer
/// ([`crate::TextRunAttributes::furniture`]): the boundary a hyphen join may not cross, from body
/// text into either or back. Kept to the join, where [`is_page_artifact`]'s other readers each say
/// for themselves what a found header means to them.
fn is_furniture(node: &crate::Node) -> bool {
    is_page_artifact(node) || text_run_attributes(node).is_some_and(|a| a.furniture.is_some())
}

/// The reading-order region a run landed in, or `None` for a node that has none (D4-S3).
///
/// # Why the join needs it
///
/// The same reason it needs [`is_page_artifact`], one boundary over. The bottom of one column and
/// the top of the next are **adjacent in reading order, on the same page, on different
/// baselines**, and neither is a heading, a list item, a cell or page furniture — so every other
/// clause of [`hyphen_tail`] passes and a trailing hyphen welds the two columns together.
/// `a_hyphen_is_not_joined_across_a_column_boundary` is that defect, measured: `recalcu-` at the
/// foot of the left column and `Confidential` at the head of the right produced
/// **`recalcuConfidential`**, a word the page draws nowhere.
///
/// # Where, never what
///
/// This reads the region as a **boundary** and nothing else. It does not ask which region, does
/// not order them, and derives no heading, paragraph or column name from one — comparing two runs
/// for inequality is the whole use. A region is where text sits; what text *is* comes from the
/// structure tree or from nowhere (`docs/16-D4-SCOPE.md` §3, checklist P14).
///
/// `None` for every non-run node and for every run on a page the cut did not divide, so two such
/// nodes compare equal and the join behaves exactly as it did before D4 — which is what
/// `two_runs_in_one_region_still_join` and the untouched hyphen tests assert.
pub(crate) fn region_of(node: &crate::Node) -> Option<u32> {
    match &node.attributes {
        crate::NodeAttributes::TextRun(a) => a.region,
        _ => None,
    }
}

/// The marked-content group a run belongs to, **when the document declares one** (v2.2-S1).
///
/// A PDF marks its content: `BDC` opens a sequence and every glyph inside it carries that
/// sequence's id. Two runs sharing one are two fragments of one thing *the producer said was one
/// thing* — so joining them claims nothing this engine inferred. That is the whole licence for
/// this rule, and it is why the key is built from the declaration rather than from geometry.
///
/// **Absence is never a group.** A run with no structural locator, or a page artifact whose `mcid`
/// is absent — which `PdfArtifactLocator` documents as the usual case, and which is *every* one of
/// `nist-sp-800-207`'s 4 826 artifact runs — returns `None` and therefore never joins with
/// anything. Reading absence as a group would have welded that document's vertical margin stamp,
/// its running head and its folio into one block per page:
/// `This publication is available free of charge from:https://doi.org/…NISTSP800-207ZEROTRUST…`,
/// across 156 pt of white space. That is `recalcuConfidential` (D4-S3) again, 59 times per
/// document, and it is what an earlier draft of this rule did.
///
/// `region` is in the key **read for inequality only** — a block never spans a column boundary,
/// which is the same clause `hyphen_tail` needed at D4-S3. It says where a run is not, never what
/// it is, so decision 19's line is untouched.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct GroupKey {
    page: u32,
    region: Option<u32>,
    /// Which locator kind declared the id, so a tagged `4` and an artifact `4` are never one group.
    kind: u8,
    mcid: i64,
    /// Decision #84: the element holding the run's block of text, where its tagged locator names
    /// one ([`crate::PdfTaggedLocator::block_element`]). One sequence is one element's, so it adds
    /// nothing to equality; [`sequence_join`] reads it across two.
    element: Option<crate::PdfObjectNumber>,
}

/// How a run cited through another marked-content sequence than the open block's continues the
/// block (decision #84, [`sequence_join`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SequenceJoin {
    /// One block element holds both, on one line: `space` where the page drew one.
    ElementLine { space: bool },
    /// One block element holds both, and this run opens the element's next line, written as
    /// [`element_next_line`] says (decision #126).
    ElementNextLine,
    /// Children of one kind of element, drawn next along one line.
    Line,
    /// Decision #85: a tagged bold line [`wrapped_labels`] names, onto the next line with one
    /// space. The projections' own clause, as [`unit_continues`] is: [`sequence_join`] never
    /// returns it.
    Wrapped,
}

/// What the page drew between two runs on one line, as [`sequence_join`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Between {
    /// A space, in either run's own text or as a run of its own.
    pub(crate) space: bool,
    /// No gap the page drew: [`read_together`], or else [`ink_contiguous`].
    pub(crate) contiguous: bool,
}

/// Decision #84. Whether `node`, cited through another marked-content sequence than `prev`, the
/// open block's last run, continues the block. A tagged page that changes sequence wherever its
/// style or its line changes — Word's export — projected a block per change.
///
/// 1. **One block element holds both** ([`crate::PdfTaggedLocator::block_element`]), and `node`
///    continues as a run of one sequence would. On `prev`'s line: where the page drew a space,
///    or no gap ([`Between`]), and never drawn back over `prev` — starting more than half a glyph
///    of its font before `prev`'s ink ends, as the second drawing does where a page thickens a
///    heading by drawing its line twice. On a later line, where the baseline moved at least a
///    glyph of `prev`'s font — less is the same line drawn twice — and `prev` does not end in a
///    hyphen, since joined by a space a broken word would read `Dupont- Steilacoom`; written as
///    [`element_next_line`] says (decision #126).
/// 2. **Children of one kind of element**, at one heading level, joined where the page drew
///    `node` next along `prev`'s line ([`ink_sequenced`]), as an untagged page's runs join: a
///    producer that tags one line as several elements, or a run as none the file numbers.
///
/// `line_ink` is where the block's ink ends on its line; `pitch` measures `prev`'s font. Without
/// either nothing joins. Both projections and [`geometric_blocks`] call this, so they cannot drift.
pub(crate) fn sequence_join(
    open: GroupKey,
    key: GroupKey,
    prev: &crate::Node,
    node: &crate::Node,
    between: Between,
    line_ink: Option<(&crate::Node, i64, FontMeasure)>,
    pitch: &PitchReference,
) -> Option<SequenceJoin> {
    if open.page != key.page || open.region != key.region || open.kind != key.kind {
        return None;
    }
    if open.element.is_some() && open.element == key.element {
        let prev_measure =
            text_run_attributes(prev).and_then(|t| pitch.get(&(t.font_id.as_str(), t.font_size)));
        let node_measure =
            text_run_attributes(node).and_then(|t| pitch.get(&(t.font_id.as_str(), t.font_size)));
        let scripted = [prev, node]
            .iter()
            .any(|n| text_run_attributes(n).is_some_and(|t| t.script.is_some()));
        // Decision #185, the second of the two causes. [`pitch_reference`] measures a font only
        // where the document draws it **twice**, so a raised mark set in a cut of the face the
        // document draws once — one ordinal on a resume, one footnote caller in a report — has no
        // measure, and this branch refused on the `?` before it read any geometry. Refusing here
        // closes the block, so every run after the mark was stranded on a block of its own: the
        // mark's own line survived and its remainder did not. Where the mark is unmeasured the
        // line is measured by the run beside it, which is a run of the same line and corroborated
        // by the same two-run bar; a tolerance scaled by a 10pt superscript was never the right
        // scale for the 12pt line it rides on. A measured `prev` is unchanged, so this arm can
        // only turn a refusal into a join and can never move a pair that joins today.
        let measure = match (prev_measure, node_measure) {
            (Some(m), _) => m,
            (None, Some(m)) if scripted => m,
            _ => return None,
        };
        let (Some(a), Some(b)) = (
            prev.native_locator.run_locator(),
            node.native_locator.run_locator(),
        ) else {
            return None;
        };
        // Decision #185, the first of the two causes: a raised or lowered mark is off its line's
        // baseline by construction — decision #131 settled that it stays on its line — and this
        // branch judged every pair either by `same_line`'s tolerance, a **tenth** of the font's
        // median glyph, or by `stepped`'s **whole** glyph. Between those two lies a dead zone
        // where a mark is too far off the baseline to be its line and not far enough to be the
        // next one, so nothing joined and the element broke mid-line. A mark is held to its line
        // within two glyphs, `script_continues`'s own bound for the untagged path, and still has
        // to follow horizontally by the test below. Two glyphs of the **larger** of the two runs,
        // as `script_continues` measures it: a mark is set in a smaller font than the text it
        // rides on, so judging the rise by `prev`'s own glyph holds the mark to its line and then
        // strands the text after it — measured, where `prev` is the mark itself.
        let on_its_line = line_key(prev).is_some_and(|line| same_line(line, node, *measure))
            || (scripted
                && (a.origin_y - b.origin_y).abs()
                    < 2 * prev_measure
                        .map_or(0, |m| m.pitch)
                        .max(node_measure.map_or(0, |m| m.pitch)));
        if on_its_line {
            let over = a.origin_x + a.advance.unwrap_or(0) - b.origin_x;
            return (2 * over <= measure.pitch && (between.space || between.contiguous)).then_some(
                SequenceJoin::ElementLine {
                    space: between.space,
                },
            );
        }
        let stepped = (a.origin_y - b.origin_y).abs() >= measure.pitch;
        let broken = prev.reading_text().trim_end().ends_with('-');
        return (stepped && !broken).then_some(SequenceJoin::ElementNextLine);
    }
    let (ink, end, reference) = line_ink?;
    let along = line_key(prev).is_some_and(|line| same_line(line, node, reference))
        && ink_sequenced(ink, end, reference, node);
    (along && same_parent(prev, node) && heading_level(prev) == heading_level(node))
        .then_some(SequenceJoin::Line)
}

/// Decision #126. What joins `nodes[i]`, whose text is `text`, onto `prev`'s element's next line
/// ([`SequenceJoin::ElementNextLine`]): a line break, as [`body_line_continues`] keeps one on an
/// untagged page, since a producer that opens a sequence at every line — Chromium's — sets a
/// resume's fields a line each. One space in a `heading`, which an ATX heading must keep on one
/// line; on a line [`wrapped_labels`] says its column wrapped (decisions #47, #81, #85); from a
/// bold run onto a bold run, so a bold phrase or paragraph its column wrapped stays one span,
/// unless the run is a label opening its line, `Duration:`; and before a line CommonMark would
/// read as a block of its own ([`opens_block_syntax`]), read on along its line where the run holds
/// no whole word ([`read_on`]), so `1` and `. Led a team` are one marker. Any other span — italic,
/// a script — closes at the line's end and opens again on the next. Called by both projections.
pub(crate) fn element_next_line(
    prev: &crate::Node,
    nodes: &[crate::Node],
    i: usize,
    text: &str,
    heading: bool,
    wrapped: &std::collections::BTreeSet<&str>,
) -> &'static str {
    let node = &nodes[i];
    let bold = |n: &crate::Node| text_run_attributes(n).is_some_and(|a| a.bold);
    let label = text.trim_end().ends_with(':');
    if heading
        || wrapped.contains(node.id.as_str())
        || (bold(prev) && bold(node) && !label)
        || opens_block_syntax(read_on(nodes, i, text).as_deref().unwrap_or(text))
    {
        " "
    } else {
        "\n"
    }
}

/// Whether `text`, opening a line, would read in CommonMark as a block of its own — an ATX
/// heading, a quote, a list item, a fence, an HTML block — or as a setext underline, a thematic
/// break or a table's delimiter row under the line above (decision #126).
fn opens_block_syntax(text: &str) -> bool {
    let t = text.trim_start();
    let spaced = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    let hashes = t.len() - t.trim_start_matches('#').len();
    let number = t.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = t.len() - number.len();
    ((1..=6).contains(&hashes) && spaced(&t[hashes..]))
        || t.starts_with('>')
        || (t.starts_with(['-', '+', '*']) && spaced(&t[1..]))
        || ((1..=9).contains(&digits) && number.starts_with(['.', ')']) && spaced(&number[1..]))
        || t.starts_with("```")
        || t.starts_with("~~~")
        || (t.starts_with('<')
            && t[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)))
        || (!t.is_empty() && t.chars().all(|c| "-=*_|: \t".contains(c)))
}

/// Decision #130. The `<w:p>` a DOCX run belongs to, as its part and paragraph; `None` for any
/// other address.
pub(crate) fn docx_paragraph(node: &crate::Node) -> Option<(&str, u32)> {
    match &node.native_locator {
        crate::NativeLocator::Docx(d) => Some((d.part.as_str(), d.paragraph)),
        _ => None,
    }
}

/// A slide paragraph's address: part, shape or frame, cell row and column, and paragraph.
type SlideParagraph<'a> = (&'a str, u32, Option<u32>, Option<u32>, u32);

/// Decision #135 (review). The slide paragraph a run is in, as its locator states it, or `None` for
/// any other node.
fn slide_paragraph(node: &crate::Node) -> Option<SlideParagraph<'_>> {
    match &node.native_locator {
        crate::NativeLocator::Pptx(l) => {
            Some((l.part.as_str(), l.shape, l.row, l.column, l.paragraph))
        }
        _ => None,
    }
}

/// Decision #135. The worksheet a workbook cell's node is addressed under, as its locator states
/// it; `None` for any other node. The Markdown and HTML heading over a sheet's table and the
/// element view's table `name` both read it here.
pub(crate) fn sheet_name(node: &crate::Node) -> Option<&str> {
    match &node.native_locator {
        crate::NativeLocator::Xlsx(l) => Some(l.sheet.as_str()),
        _ => None,
    }
}

/// Decision #130. Whether a DOCX run's `<w:t>` preserve their whitespace (`xml:space="preserve"`).
fn docx_preserved(node: &crate::Node) -> bool {
    matches!(&node.attributes, crate::NodeAttributes::OfficeRun(a) if a.space_preserved)
}

/// Decision #130. Which of two whitespace characters a stretch holding both projects as: a line
/// break over a tab, a tab over a space.
fn wider(a: char, b: char) -> char {
    match (a, b) {
        ('\n', _) | (_, '\n') => '\n',
        ('\t', _) | (_, '\t') => '\t',
        _ => ' ',
    }
}

/// Decision #130. What one stretch of a DOCX run's whitespace projects as: one line break where it
/// holds one, one tab where it holds one, one space otherwise, nothing where it is empty. **In a
/// run whose `<w:t>` do not preserve their whitespace, a stretch holding a space is one space**:
/// it is the XML's own indentation, which ECMA-376 makes insignificant there, as a pretty-printed
/// `<w:t>` writes it. Word never sets a space beside a tab or a break it states in such a run,
/// since it preserves a `<w:t>` that starts or ends with one. A lone line feed such a `<w:t>`
/// holds cannot be told from a `<w:br/>` in the record, and stays a line break.
fn stretch(whitespace: &str, preserved: bool) -> Option<char> {
    if !preserved && whitespace.contains(' ') {
        return Some(' ');
    }
    whitespace
        .chars()
        .map(|c| if c == '\n' || c == '\t' { c } else { ' ' })
        .reduce(wider)
}

/// Decision #130. Whether the line a DOCX paragraph's line break opens — `rest`, then the runs of
/// the paragraph after `nodes[i]` — would read in CommonMark as a block of its own
/// ([`opens_block_syntax`]). Its first word is read across up to eight runs ([`read_on`]).
fn opens_line(nodes: &[crate::Node], i: usize, rest: &str) -> bool {
    let line = read_on(nodes, i, rest);
    let line = line.as_deref().unwrap_or(rest);
    opens_block_syntax(line.split_whitespace().next().unwrap_or_default())
}

/// `rest`, read on across up to eight runs after `nodes[i]` until it holds a whole first word, as
/// [`list_role_at`] reads a list run's, since a producer cuts a run anywhere: `1` and `. apples`,
/// `` ` `` and ` `` `. Only along the line `nodes[i]` is on: the runs of its DOCX paragraph, or of
/// its PDF line (review of decision #126). `None` where `rest` holds its first word whole, which is
/// then read where it lies: copied at every line break of a run, it made the run's projection
/// quadratic in its length (review of decision #130).
fn read_on(nodes: &[crate::Node], i: usize, rest: &str) -> Option<String> {
    if rest.trim_start().contains(char::is_whitespace) {
        return None;
    }
    let (paragraph, on) = (docx_paragraph(&nodes[i]), line_key(&nodes[i]));
    let mut line = rest.to_string();
    for node in nodes.iter().skip(i + 1).take(8) {
        if line.trim_start().contains(char::is_whitespace)
            || docx_paragraph(node) != paragraph
            || line_key(node) != on
        {
            break;
        }
        line.push_str(node.reading_text());
    }
    Some(line)
}

/// The text `nodes[i]` projects as: [`normalize`]'s, and for a DOCX run (decision #130) each
/// stretch of whitespace as [`stretch`] reads it, where `normalize` writes one space for every
/// stretch; a line break before a line [`opens_line`] reads as a block is one space, as decision
/// #126 writes one. Word states a tab and a line break as elements, `<w:tab/>` and `<w:br/>`, which
/// the reader reads into the run's text. Both projections call it.
pub(crate) fn projected_text(nodes: &[crate::Node], i: usize) -> String {
    let node = &nodes[i];
    let text = node.reading_text();
    if docx_paragraph(node).is_none() {
        return normalize(text);
    }
    let preserved = docx_preserved(node);
    let trimmed = text.trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut from = None;
    for (at, ch) in trimmed.char_indices() {
        if ch.is_whitespace() {
            from.get_or_insert(at);
            continue;
        }
        if let Some(gap) = from
            .take()
            .and_then(|start| stretch(&trimmed[start..at], preserved))
        {
            // Decision #136: and in a heading, which an ATX heading keeps on one line.
            let block = gap == '\n'
                && (heading_level(node).is_some() || opens_line(nodes, i, &trimmed[at..]));
            out.push(if block { ' ' } else { gap });
        }
        out.push(ch);
    }
    out
}

/// Decision #130. What joins `nodes[i]` onto `prev`, the open block's last run, where both are
/// runs of one DOCX paragraph: the whitespace the paragraph holds between them — at `prev`'s end,
/// in the whitespace runs between, at `nodes[i]`'s start — each stretch read as [`stretch`] reads
/// it, the widest of them written ([`wider`]), or nothing where it holds none, so a word its runs
/// split stays one word. A line break before a line [`opens_line`] reads as a block is one space.
/// `None` where the two are not runs of one DOCX paragraph. Both projections call it.
pub(crate) fn paragraph_seam(
    nodes: &[crate::Node],
    i: usize,
    prev: &crate::Node,
) -> Option<&'static str> {
    let paragraph = docx_paragraph(prev)?;
    let node = nodes
        .get(i)
        .filter(|n| docx_paragraph(n) == Some(paragraph))?;
    let (before, after) = (prev.reading_text(), node.reading_text());
    let between = nodes[..i]
        .iter()
        .rev()
        .take_while(|n| docx_paragraph(n) == Some(paragraph) && n.reading_text().trim().is_empty())
        .map(|n| stretch(n.reading_text(), docx_preserved(n)));
    let gap = [stretch(
        &before[before.trim_end().len()..],
        docx_preserved(prev),
    )]
    .into_iter()
    .chain(between)
    .chain([stretch(
        &after[..after.len() - after.trim_start().len()],
        docx_preserved(node),
    )])
    .flatten()
    .reduce(wider);
    Some(match gap {
        None => "",
        Some('\n') if heading_level(node).is_some() || opens_line(nodes, i, after) => " ",
        Some('\n') => "\n",
        Some('\t') => "\t",
        Some(_) => " ",
    })
}

/// Whether `node`, just joined with `line_ink` its ink, sits on another line than `open_line`, or
/// the block has none (decision #84).
pub(crate) fn moved_line(
    open_line: Option<LineKey>,
    line_ink: Option<(&crate::Node, i64, FontMeasure)>,
    node: &crate::Node,
) -> bool {
    line_ink
        .is_some_and(|(_, _, measure)| open_line.is_none_or(|line| !same_line(line, node, measure)))
}

/// Whether two runs' structure-tree paths differ in their last element alone: two children of one
/// kind of element (decision #84).
fn same_parent(a: &crate::Node, b: &crate::Node) -> bool {
    match (a.structural_locator.as_ref(), b.structural_locator.as_ref()) {
        (
            Some(crate::StructuralLocator::PdfTagged(x)),
            Some(crate::StructuralLocator::PdfTagged(y)),
        ) => {
            let (x, y) = (&x.role_path, &y.role_path);
            x.len() > 1 && x.len() == y.len() && x[..x.len() - 1] == y[..y.len() - 1]
        }
        _ => false,
    }
}

/// The [`GroupKey`] of a run, or `None` where no producer declared one.
///
/// **A sequence this engine wrote is no declaration** (auto-tagging S3,
/// `docs/23-AUTO-TAGGING-SCOPE.md` §4.3). The declared join's licence is the producer's own
/// statement that these runs are one thing; on an engine-tagged document the producer of the
/// sequence is this engine, and the licence does not transfer. A `PdfTagged` locator whose
/// `derivation` is `Computed` — the writer's `/Div` read back — therefore returns `None`, and
/// the undeclared path applies exactly as it does on the untagged original. Reading the written
/// sequence as a declaration would reach, through the file, the weld across a baseline that
/// v2.2-S5 refused to make on geometry alone, and the anchor map — node ids and no derivation —
/// could not say so. Author structure is untouched: an `Extracted` locator keys exactly as it
/// has since v2.2-S1.
pub(crate) fn group_key(node: &crate::Node) -> Option<GroupKey> {
    let loc = node.native_locator.run_locator()?;
    let (kind, mcid, element) = match node.structural_locator.as_ref()? {
        // No projection rule id moves for this arm: no input that existed before it projects
        // differently — every locator a reader minted before auto-tagging is `Extracted` — and
        // the new input class projects as its untagged twin, block for block and byte for byte
        // apart from the assurance block (scope §4.3, pinned by
        // `crates/ethos-parser-cli/tests/tag_roundtrip.rs`).
        crate::StructuralLocator::PdfTagged(t)
            if t.derivation == crate::DerivationClass::Computed =>
        {
            return None;
        }
        crate::StructuralLocator::PdfTagged(t) => (0u8, t.mcid, t.block_element),
        crate::StructuralLocator::PdfMcid(m) => (1u8, *m, None),
        crate::StructuralLocator::PdfArtifact(a) => (2u8, a.mcid?, None),
    };
    Some(GroupKey {
        page: loc.page,
        region: region_of(node),
        kind,
        mcid,
        element,
    })
}

/// The text-run attributes a run carries, or `None` for any other node kind.
pub(crate) fn text_run_attributes(node: &crate::Node) -> Option<&crate::TextRunAttributes> {
    match &node.attributes {
        crate::NodeAttributes::TextRun(a) => Some(a),
        _ => None,
    }
}

/// The line a run was drawn on — **where, never what** (v2.2-S5).
///
/// Four values, all read for equality and none for order, which is the same posture `region`
/// already takes at [`region_of`]: it says two runs are not on one line, never what either line
/// is. Nothing downstream may read a role from it, and nothing here names one — decision #19's
/// line, and `docs/06-STEAL-REFUSE.md` P14.
///
/// **`baseline` is why this cannot touch decision #21.** `origin_y` is compared for equality, so
/// a key can never span two baselines, so the fallback below can neither merge two lines into a
/// flow nor split one. `docs/19-BLOCK-SUBDIVISION-SCOPE.md` measures *vertical* gaps between
/// baselines and is parked; this is *horizontal*, within one baseline, and the two rules cannot
/// reach each other's evidence.
///
/// **`artifact` separates two streams the document itself declared separate.** Page furniture and
/// flow content share a page and sometimes a baseline; welding one onto the other is disaster
/// D4-S3 in its horizontal form.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineKey {
    page: u32,
    region: Option<u32>,
    artifact: bool,
    baseline: i64,
}

/// Whether `node` continues the line keyed `line`: the same page, region and stream, and a
/// baseline within a tenth of the font's median glyph of the line's (`measure`, from the run before
/// it). A line set skewed — a scanner's text layer, a page drawn a fraction of a degree off — moves
/// its baseline a few centipoints from one run to the next, and ParseBench's `text_simple__parish`
/// projected every run of it as a block of its own. The run before `node` keys the line, so the
/// tolerance does not accumulate: each step is measured from the last.
pub(crate) fn same_line(line: LineKey, node: &crate::Node, measure: FontMeasure) -> bool {
    line_key(node).is_some_and(|k| {
        k.page == line.page
            && k.region == line.region
            && k.artifact == line.artifact
            && on_one_baseline(k.baseline, line.baseline, measure.pitch)
    })
}

/// Whether two baselines are one line's: within a tenth of the font's median glyph, `pitch`.
fn on_one_baseline(a: i64, b: i64, pitch: i64) -> bool {
    10 * (a - b).abs() <= pitch
}

pub(crate) fn line_key(node: &crate::Node) -> Option<LineKey> {
    let loc = node.native_locator.run_locator()?;
    Some(LineKey {
        page: loc.page,
        region: region_of(node),
        artifact: is_page_artifact(node),
        baseline: loc.origin_y,
    })
}

/// How wide one glyph is in this document, per `(font resource, size)`, as the document draws it.
///
/// Keyed exactly as the document keys its own fonts, and measured on the document being parsed —
/// so it is not a constant in this source at all. A key with fewer than two runs is **absent**:
/// one observation cannot corroborate itself, and a run whose font appears nowhere else is
/// refused rather than trusted.
pub(crate) type PitchReference<'a> = std::collections::HashMap<(&'a str, i64), FontMeasure>;

/// What one font at one size measures on this page, taken from the page's own drawing.
///
/// Two numbers, both medians over the document rather than constants: `pitch`, the width of one
/// glyph, which bounds how far a run's ink can reach; and `space`, the width of the space this
/// font actually draws, where it draws one at all. Neither is a threshold anybody chose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct FontMeasure {
    pub(crate) pitch: i64,
    pub(crate) space: Option<i64>,
}

impl FontMeasure {
    /// The narrowest gap that may be a word gap in this font: the space the page draws, or,
    /// where the font draws its spaces inside runs and none alone, a quarter of its median glyph
    /// (`-v12`). ParseBench's `text_simple__endnote` kerns by position at 13 to 21 centipoints
    /// in a font whose median glyph is 351 and whose every space is inside a run, and projected
    /// one fragment per block. A word space is rarely under a quarter of an em, and a median
    /// glyph is about half of one.
    pub(crate) fn word_gap(self) -> i64 {
        self.space.unwrap_or(self.pitch / 4)
    }
}

pub(crate) fn pitch_reference(nodes: &[crate::Node]) -> PitchReference<'_> {
    let mut per_font: std::collections::HashMap<(&str, i64), Vec<i64>> =
        std::collections::HashMap::new();
    // **The space the page draws, kept apart from the glyphs it draws beside it.** A run whose
    // text is nothing but whitespace and whose characters the reader did not insert is the
    // document stating, in its own metrics, how wide a word gap is in this font at this size.
    // Nothing here decides what that width should be.
    let mut per_font_space: std::collections::HashMap<(&str, i64), Vec<i64>> =
        std::collections::HashMap::new();
    for node in nodes {
        let (Some(a), Some(loc)) = (text_run_attributes(node), node.native_locator.run_locator())
        else {
            continue;
        };
        let (Some(advance), glyphs) = (loc.advance, i64::try_from(a.char_codes.len()).unwrap_or(0))
        else {
            continue;
        };
        if advance <= 0 || glyphs == 0 {
            continue;
        }
        let key = (a.font_id.as_str(), a.font_size);
        if a.synthesized.is_empty() && !node.text.is_empty() && node.text.trim().is_empty() {
            per_font_space
                .entry(key)
                .or_default()
                .push(advance / glyphs);
            continue;
        }
        per_font.entry(key).or_default().push(advance / glyphs);
    }
    let median = |v: &mut Vec<i64>| {
        v.sort_unstable();
        v[v.len() / 2]
    };
    let mut measures: PitchReference = per_font
        .into_iter()
        .filter_map(|(k, mut v)| {
            (v.len() >= 2).then(|| {
                let pitch = median(&mut v);
                let space = per_font_space.get(&k).cloned().map(|mut s| median(&mut s));
                (k, FontMeasure { pitch, space })
            })
        })
        .collect();
    // **A font that draws only spaces is measured by the spaces it draws** (folded into `-v12`).
    // Word sets a document's spaces in fonts of their own: ParseBench's `text_simple__append` draws
    // `FUTURE`, `AGENDA` and `ITEMS` in one face and the spaces between them in two others. With no
    // glyph of its own measured such a space had no reach, the line was abandoned at it, and every
    // word projected as a block of its own — mid-line on 75 of that corpus's 501 text documents.
    // Its glyph IS the space, so its median space is its pitch, corroborated by two runs as any
    // other: 62 of the 75 draw two or more and carry their lines; the rest still break.
    for (k, mut s) in per_font_space {
        if s.len() >= 2 && !measures.contains_key(&k) {
            let space = median(&mut s);
            measures.insert(
                k,
                FontMeasure {
                    pitch: space,
                    space: Some(space),
                },
            );
        }
    }
    measures
}

/// Where `a`'s ink ends, and the width of one of its glyphs — both taken from the document's own
/// measure of the font rather than from `a`'s advance alone.
///
/// **`advance` is not an ink width, and this is the whole reason v2.2-S5 needs a second opinion.**
/// A table cell is commonly drawn as one run whose advance is the CELL PITCH, so
/// `origin_x + advance` lands on the *next cell* and a gap test reads ~0 across 120 pt of white
/// space. Measured on a chemistry paper: `AC` is drawn at
/// `origin_x` 31 181 with an advance of 12 053 — 6 026 per glyph, where the same font's median is
/// ~330, eighteen times over — and the next cell's `AA` begins at 43 229. A rule reading `advance`
/// alone joins them and emits `ACAA`, a token the page draws nowhere.
///
/// Capping the reach is what refuses that, and the bound it buys is **provable rather than
/// measured**: acceptance needs
/// `next.origin_x <= prev.origin_x + (glyphs + 1) × reference + INK_EPSILON_CENTIPOINTS`, so reach
/// per glyph can never exceed one reference glyph plus `(reference + 12) / glyphs`, however badly
/// `advance` lies.
///
/// **The slack is one glyph on each side, and it was one-sided until this was measured.** The cap
/// read `glyphs × reference`, which allowed a run to overlap the next by a whole glyph and yet
/// refused it a single centipoint of reach beyond the estimate. `reference` is a **median**, so
/// half of all runs exceed `glyphs × reference` by construction — and the epsilon is 12
/// centipoints, so a fraction of one percent is enough to break a join that is really abutting.
/// Measured on a chemistry page: `coordi` advances 2 509
/// over 6 glyphs against a font median of 415, so the cap truncated its reach by 21 centipoints
/// and turned a true 8-centipoint gap into a computed 29 — `coordi` and `nation` came out as two
/// blocks, and the whole page projected one word per block.
///
/// **`-v12`: the cap is twice the median per glyph.** A median is narrower than half the runs it
/// is taken over, and a run of wide glyphs passes it by more than one glyph of slack: `onom`
/// advances 549 a glyph on ParseBench's `text_multilang__turkish2`, and `ekonom` and `ik` came
/// out as two blocks. Over that corpus's 506 text documents the cap broke 1 468 abutting pairs
/// on 134 documents, at a median of 1.58 times the reference. The `AC` run is still refused by a
/// factor of nine.
///
/// Before `-v12`: the multiplier is still 1 everywhere it appears — one glyph's width per glyph, one glyph of
/// tolerance above, one glyph of permitted overlap below. The `AC` cell-pitch run above is
/// refused by a factor of eighteen and is nowhere near the widened bound.
pub(crate) fn ink_reach(node: &crate::Node, pitch: &PitchReference) -> Option<(i64, FontMeasure)> {
    let loc = node.native_locator.run_locator()?;
    let advance = loc.advance?;
    if advance < 0 {
        return None;
    }
    let a = text_run_attributes(node)?;
    let glyphs = i64::try_from(a.char_codes.len()).ok()?;
    if glyphs == 0 {
        return None;
    }
    let measure = *pitch.get(&(a.font_id.as_str(), a.font_size))?;
    Some((
        loc.origin_x + advance.min((glyphs + 1) * 2 * measure.pitch),
        measure,
    ))
}

/// Whether `a` ends with a space **this reader inserted**, rather than one the page drew.
///
/// A PDF may open a word gap by moving the text cursor instead of drawing a space glyph. The
/// reader recognises that and writes the space into the run's own `text`, flagging it in
/// [`crate::TextRunAttributes::synthesized`] so nothing downstream mistakes it for a character the
/// document contains.
///
/// **This asks the flag rather than the reason string.** `SynthesizedAt::reason` is "in the
/// format's own vocabulary" — `tj-gap` is the PDF reader's word — and core has no business
/// knowing it. That a space was inserted at all is the format-neutral fact, and it is the one
/// this needs.
fn reader_inserted_trailing_space(a: &crate::Node) -> bool {
    if !a.text.ends_with(char::is_whitespace) {
        return false;
    }
    let Some(attrs) = text_run_attributes(a) else {
        return false;
    };
    let Some(last) = a.text.chars().count().checked_sub(1) else {
        return false;
    };
    attrs
        .synthesized
        .iter()
        .any(|s| usize::try_from(s.char_index).is_ok_and(|i| i == last))
}

/// Whether `b` is the next ink after `a` on one line — drawn **after** it, not over it, no gap.
///
/// Two-sided where [`ink_contiguous`] is one-sided, because a declaration is no longer supplying
/// the order. `a_end` and `a_reference` come from [`ink_reach`]; `a` may be a whitespace-only run
/// the projection skipped, which is how contiguity carries across a space the page drew.
pub(crate) fn ink_sequenced(
    a: &crate::Node,
    a_end: i64,
    a_measure: FontMeasure,
    b: &crate::Node,
) -> bool {
    let (Some(x), Some(y)) = (
        a.native_locator.run_locator(),
        b.native_locator.run_locator(),
    ) else {
        return false;
    };
    // 1. Drawn after, not over. `dx == 0` is exact overprint and `dx < 0` a backward jump; both
    //    are refused, because neither is "the next ink along this line".
    y.origin_x > x.origin_x
        // 2. No gap the page drew — **or** a gap this reader already read as a space and wrote
        //    into `a`'s own text. The second clause is the whole of v2.2-S7.
        //
        //    Without it an untagged page whose word gaps are cursor moves rather than space
        //    glyphs emits ONE WORD PER BLOCK: the reader inserts the space, and the block rule
        //    then measures the same gap against a 12-centipoint quantization epsilon and calls it
        //    a break. 253 of 735 documents of a corpus were more than half sub-3-character
        //    blocks, holding 53% of all their text.
        //
        //    **It joins on the reader's own prior finding, not on a new threshold.** A gap
        //    epsilon sized to word spaces was measured and refused at 0.47.0 — *"Latin has a
        //    trough to site it in and CJK has none"* — and re-measured here over 749 409
        //    same-baseline pairs: the Latin distribution decays monotonically from its
        //    word-space mode with no empty band anywhere, so any ceiling would be a tuned knob.
        //    There is none. What bounds this instead is that the space is **already in `a`'s
        //    text either way**, so the join moves a block boundary and changes no byte of text.
        //
        //    The declared path above has always joined on exactly this test — `drew_space`, with
        //    no gap check at all — because an mcid group is the document's own statement that two
        //    runs belong together. This is the same clause reaching the undeclared path, where
        //    the reader's insertion is the only statement available.
        //    **Third clause, `-v9`: a gap narrower than the space this font draws is not a word
        //    gap, and the page is what says so.** A page that sets its type with tracking draws
        //    each glyph as its own run and leaves a few centipoints between the boxes — 22 on
        //    `01030000000103`, against a 12-centipoint quantization epsilon sized for rounding —
        //    so every letter became its own block and the document projected one character per
        //    paragraph. 54 of the 200 opendataloader-bench documents averaged under 20 characters
        //    a block, and their mean NID was 0.81 against 0.90 for the rest
        //    (`docs/measurements/liteparse-head-to-head/README.md` §6).
        //
        //    **It is not the gap epsilon 0.47.0 refused**, and the difference is where the number
        //    comes from. That epsilon would have been a constant chosen to sit in a trough that
        //    Latin has and CJK does not. This is the median advance of the runs *this document*
        //    draws whose text is nothing but whitespace, in *this* font at *this* size: the page's
        //    own statement of what a word gap measures. A font that draws no space at all supplies
        //    no measure and joins nothing new — the clause simply does not apply, and every
        //    document whose word gaps are cursor moves keeps the behaviour clause two gives it.
        //
        //    Strictly narrower, so a gap the width of the drawn space is still a word gap; and
        //    the space glyph itself is a run on the same baseline, so it joins, and its character
        //    reaches the text the way the page drew it.
        && (y.origin_x - a_end <= INK_EPSILON_CENTIPOINTS
            || reader_inserted_trailing_space(a)
            || y.origin_x - a_end < a_measure.word_gap())
        // 3. Overlapping by at most one of `a`'s own glyphs. Negative tracking is ordinary — CJK
        //    medians sit near -42 centipoints — but an overlap deeper than a glyph means the two
        //    runs are stacked rather than sequenced.
        && y.origin_x - a_end >= -a_measure.pitch
}

/// Which stretch of drawn ink each run of a line read right to left lies in (decision #54), by
/// node id: see [`read_stretches`].
pub(crate) type Stretches<'a> = std::collections::HashMap<&'a str, usize>;

/// The stretches of ink the runs of each line read right to left lie in (decision #54).
///
/// Such a line's runs come in the order the right-to-left rule reads them, so the run read next
/// is not the next ink along the line, and [`ink_sequenced`] — which follows the pen left to
/// right — would break between every two. Here each such line is taken as the page draws it, its
/// runs left to right, and cut wherever `ink_sequenced` cuts a drawn line; two runs of one stretch
/// join in both projections, with the space the page drew between them, and two of different
/// stretches do not ([`read_together`]). A line is the runs consecutive in reading order that carry
/// a reading, on one page, in one region and stream, each within one of its first run's glyphs of
/// that run's baseline, so the marks set above and below its letters ride with it. Empty on a
/// representation no run of which is read right to left.
pub(crate) fn read_stretches<'a>(
    nodes: &'a [crate::Node],
    pitch: &PitchReference,
) -> Stretches<'a> {
    let read = |n: &crate::Node| text_run_attributes(n).is_some_and(|a| a.reading.is_some());
    let mut out = Stretches::new();
    let mut stretch = 0usize;
    let mut start = 0;
    while start < nodes.len() {
        let first = &nodes[start];
        let Some(key) = line_key(first).filter(|_| read(first)) else {
            start += 1;
            continue;
        };
        let reach = ink_reach(first, pitch).map_or(0, |(_, measure)| measure.pitch);
        let end = nodes[start..]
            .iter()
            .position(|n| {
                !read(n)
                    || !line_key(n).is_some_and(|k| {
                        k.page == key.page
                            && k.region == key.region
                            && k.artifact == key.artifact
                            && (k.baseline - key.baseline).abs() <= reach
                    })
            })
            .map_or(nodes.len(), |n| start + n);
        let mut drawn: Vec<&crate::Node> = nodes[start..end].iter().collect();
        drawn.sort_by_key(|n| match n.native_locator.run_locator() {
            Some(loc) => loc.origin_x,
            _ => 0,
        });
        let mut line_ink: Option<(&crate::Node, i64, FontMeasure)> = None;
        for node in drawn {
            if !line_ink.is_some_and(|(ink, end, measure)| ink_sequenced(ink, end, measure, node)) {
                stretch += 1;
            }
            out.insert(node.id.as_str(), stretch);
            // The furthest reach so far, so a mark drawn inside the glyph before it does not pull
            // the line's ink back to itself.
            line_ink = match (line_ink, ink_reach(node, pitch)) {
                (Some(ink), Some((end, _))) if ink.1 >= end => Some(ink),
                (_, Some((end, measure))) => Some((node, end, measure)),
                (_, None) => None,
            };
        }
        start = end;
    }
    out
}

/// Whether two runs of lines read right to left lie in one stretch of the ink the page drew
/// (decision #54, [`read_stretches`]); `None` unless both are such runs, where the joins along a
/// drawn line decide.
pub(crate) fn read_together(
    stretches: &Stretches<'_>,
    a: &crate::Node,
    b: &crate::Node,
) -> Option<bool> {
    Some(stretches.get(a.id.as_str())? == stretches.get(b.id.as_str())?)
}

/// The gap, in centipoints, at or below which the page drew no space between two runs.
///
/// A quantization epsilon, not a tuned threshold. Measured on the gate corpus, the gap between
/// same-baseline pairs in one group is 0 for 64 120 of 64 143 pairs on `nist-sp-800-207` and the
/// histogram between 13 and 150 centipoints is **empty** — raw gaps cluster at -1, +1 and +2
/// centipoints, which is per-glyph coordinate rounding. Any epsilon in that valley gives the same
/// answer; an epsilon of 0 breaks 28 785 boundaries, which is the measurement proving a tolerance
/// is needed and that its value is not a knob.
///
/// **What that justification does NOT cover, stated because v2.2-S5 now leans on this number
/// outside the population it was measured on.** The valley was measured on *declared* pairs of
/// *one Latin document*. On undeclared pairs of a private corpus — roughly four fifths of
/// which set CJK — the 13-150 centipoint band is not empty: CJK draws no word space, so its gap
/// distribution decays monotonically and has no valley to site an epsilon in. The number is kept
/// because it is the one already in the tree and because raising it would be a per-script knob,
/// but a CJK reader is being told less by `ink_contiguous` than a Latin one.
pub(crate) const INK_EPSILON_CENTIPOINTS: i64 = 12;

/// Whether two runs in one group are **ink-contiguous** — no gap the page drew between them.
///
/// One-sided: it bounds how far apart two runs may be and says nothing about overlap or about
/// which was drawn first. Inside a marked-content group the producer's declaration supplies both,
/// which is why v2.2-S1 needed no more. [`ink_sequenced`] is the two-sided form the undeclared
/// fallback needs.
///
/// **`-v12`: or a gap narrower than the space this font draws**, [`ink_sequenced`]'s third clause
/// reaching the declared path. A producer that kerns by position leaves a few dozen centipoints
/// between two runs of one word — 24 on ParseBench's `text_simple__minutes`, in a font whose
/// space is 243 — and every such pair opened a block mid-word: 22 116 pairs on 102 of that
/// corpus's 506 text documents.
pub(crate) fn ink_contiguous(a: &crate::Node, b: &crate::Node, pitch: &PitchReference) -> bool {
    let (Some(x), Some(y)) = (
        a.native_locator.run_locator(),
        b.native_locator.run_locator(),
    ) else {
        return false;
    };
    let Some(advance) = x.advance else {
        return false;
    };
    let gap = y.origin_x - (x.origin_x + advance);
    gap <= INK_EPSILON_CENTIPOINTS
        || text_run_attributes(a)
            .and_then(|t| pitch.get(&(t.font_id.as_str(), t.font_size)))
            .is_some_and(|measure| gap < measure.word_gap())
}

/// Whether two runs sit on different baselines — the test for "broken across a line".
///
/// # Measured, not assumed
///
/// Without this clause the rule joins any run ending in `-` to the run after it, **including two
/// fragments of one line**. That is not hypothetical: `cfpb-home-loan-toolkit` page 24 draws
/// `non-escrowed` as a string of tiny runs at one baseline — `non-`, `escr`, `o`, `w` … — and the
/// rule fired on `non-` + `escr` and produced **`nonescr`**, deleting a compound hyphen the
/// document meant and yielding a word that is not one. It was the only place the rule fired on the
/// whole benchmark corpus, and it fired wrongly.
///
/// A hyphen inside a line is a hyphen the author wrote. Only a hyphen at a line's end is a
/// candidate for having been inserted by the line break, which is the whole premise of checklist
/// **P15** and of the `hyphenated-line-break` fixture.
///
/// **Conservative on purpose.** Runs without a glyph-run locator, or on a page whose lines do not
/// separate in `origin_y`, simply do not join. A missed join reads as two words, which is what the
/// page drew; a wrong join invents one. Given `docs/01-CONTRACT.md`'s posture on fabrication, those
/// are not comparable costs.
pub(crate) fn on_different_lines(a: &crate::Node, b: &crate::Node) -> bool {
    match (
        a.native_locator.run_locator(),
        b.native_locator.run_locator(),
    ) {
        (Some(x), Some(y)) => x.origin_y != y.origin_y,
        _ => false,
    }
}

/// Hyphens removed closing up a word the document broke across a line (v1.1-S3).
///
/// **A character bucket, not a [`StructuralErasure`]**, and that is the whole test for which
/// census a disclosure belongs in: a hyphen *is* a character of node text, and it really is not in
/// the Markdown. The GFM erasures are counted separately because a merged cell's text is emitted
/// in full and a `tables-flattened` character bucket would read `0`.
///
/// `chars` is the number of hyphens dropped; `nodes` is the number of runs that lost one, which is
/// the same number — a run is the head of at most one join.
pub(crate) const HYPHENATION_REJOIN_DROPPED: &str = "hyphenation-rejoin-dropped-v1";

/// Runs left out because the page painted them over a copy of themselves (decision #110): a heavy
/// look made by painting a line twice, a masthead stacked to look thick. [`overprinted_runs`] names
/// them. **A character bucket**, for [`HYPHENATION_REJOIN_DROPPED`]'s reason: the characters are in
/// the representation, which keeps every copy the page drew, and are not in this text.
pub(crate) const OVERPRINTED_RUN_DROPPED: &str = "overprinted-run-dropped-v1";

/// Runs left out because the caller asked for repeated page furniture to go (decision #134,
/// [`ProjectionOptions::drop_furniture`]): a running head, a folio. Counted as a node of a kind
/// the projection drops is counted — every character of its text, U+0000 and whitespace with it —
/// and the representation keeps every run. Only with the option, so no default artifact has it.
pub(crate) const PAGE_FURNITURE_NOT_PROJECTED: &str = "page-furniture-not-projected-v1";

/// Runs left out because the caller asked for flagged text to go (decision #139,
/// [`ProjectionOptions::drop_flagged`]): runs carrying any [`crate::TextFinding`]. Counted as
/// [`PAGE_FURNITURE_NOT_PROJECTED`] is, and only with the option.
pub(crate) const FLAGGED_TEXT_NOT_PROJECTED: &str = "flagged-text-not-projected-v1";

/// Flagged runs the projection WROTE (decision #206): the distinct runs [`flagged_runs`] names —
/// the ones [`ProjectionOptions::drop_flagged`] would leave out — that a `source` segment names
/// too. Their text is written; what does not reach it is the finding, which stays on the record,
/// so this is a structural code and no character bucket, as [`HEADING_LEVEL_UNRESOLVED`] is.
///
/// **Defined by the option, not by the findings**: a flagged run the option keeps — a scan's text
/// layer, invisible text on a page decision #205 spares, an off-page run that may show — is
/// written and not counted. **Runs, not characters, and not the option's bucket**: a run may be
/// one letter or a whole line, and `flagged-text-not-projected-v1` also holds flagged runs of
/// whitespace, which no segment names, and runs the default already leaves out as off-page, so
/// its node count can be larger. **An absent code is no clean bill**, for the first reason and
/// because text can be hidden in a way that leaves no finding. Only without the option.
pub(crate) const FLAGGED_RUNS_WRITTEN: &str = "flagged-runs-written-v1";

/// Runs left out because the document drew them outside every page box, so no reader of the page
/// sees them: the ones whose geometry is [`crate::GeometryAbsence::MeasuredOffPage`].
///
/// **The record keeps every one**, with its text, its origin, and its `off-page-text` finding
/// where its origin is off the page too — that finding tests the origin alone, so a run drawn off
/// the page from an origin on it carries none — D4-S5 is untouched, and `extract` is
/// byte-identical. What changes is this projection, which
/// answers what the page *says* rather than what the file *draws*. Counted as
/// [`PAGE_FURNITURE_NOT_PROJECTED`] is, and kept on request with
/// [`ProjectionOptions::keep_off_page`].
///
/// Narrower than [`ProjectionOptions::drop_flagged`] on purpose: that one leaves out every flagged
/// run — invisible render mode, tiny text, a layer switched off, the colour beneath it — and it
/// keys on the `off-page-text` *finding*, which tests the origin alone, so a run starting on the
/// page whose box runs past the edge carries none. This keys on the measured geometry instead,
/// which is the question a projection of the visible page is actually asking.
pub(crate) const OFF_PAGE_TEXT_NOT_PROJECTED: &str = "off-page-text-not-projected-v1";

/// Extracted runs left out because their page was read from its drawing in their place (decision
/// #199): every one on a page `broken-font-page-recognized` names, whose recognized runs are
/// written instead. Counted as a page a drafting model's reading replaces is
/// (`replaced-by-proposed-page-v1`); the representation keeps every run. Only on a record read
/// with `--ocr-undecoded`.
pub(crate) const REPLACED_BY_RECOGNIZED_PAGE: &str = "replaced-by-recognized-page-v1";

/// Runs written without their style's marks because the caller asked for unstyled text (decision
/// #158, [`ProjectionOptions::unstyled`]): counted once per run written where the styled text
/// would have marked it — bold, italic, a strikeout, an underline, a superscript or a subscript —
/// so not a run the projection leaves out, nor one in a table cell or a heading's bold, which no
/// mark marks. No character is left out, so it counts runs, as
/// [`LIST_ITEMS_INFERRED_FROM_MARKERS`] counts items, and only with the option.
pub(crate) const INLINE_STYLES_NOT_WRITTEN: &str = "inline-styles-not-written-v1";

/// What a projection leaves out beyond its rule, or keeps that its rule leaves out, on its
/// caller's request (decision #134).
///
/// **Off by default, and off is [`to_markdown`] and [`crate::to_html`] byte for byte.** No option
/// moves a rule id. What one leaves out is counted under a code of its own, so an artifact shows
/// where the option acted; where it found nothing to leave out, the artifact is the default one,
/// byte for byte, and either call reproduces it. `keep_repeated_header` keeps what the rule
/// leaves out and counts (decision #151): where it acts, that count is gone.
///
/// **Non-exhaustive**, so a later option is no breaking change: a caller outside this crate starts
/// from `ProjectionOptions::default()` and sets the fields it wants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProjectionOptions {
    /// Leave out page furniture that repeats: a line of runs the reader flagged as a header or a
    /// footer ([`crate::TextRunAttributes::furniture`], on a page with no author structure), or
    /// marked `/Artifact` by a tagged page, whose text another page's furniture repeats on the
    /// same side of it and across the same place — whitespace aside and each run of digits read
    /// as one, so `Page 9 of 12` and `Page 10 of 12` repeat. A line goes whole or stays whole.
    /// A running head and a folio go; a title set apart on one page stays, and so does a cover's
    /// year at its foot where the folios stand elsewhere. **Known limits**: a numbered title at
    /// the head of each chapter's first page, `Chapter 1`, `Chapter 2`, reads as a running head and
    /// goes; a year set where the folios stand goes with them; a folio in roman numerals, `ii`,
    /// `iii`, is not read as a number, so repeats only where its text does. An `/Artifact` may be
    /// a watermark or a background's text, and one repeated so goes too. The block around a line
    /// left out ends there, and the list around it, as the furniture's own block ended them.
    /// Since decision #136, a Word document's header and footer parts go too, whole: a section
    /// sets them on its pages by declaration, and the record reads each once.
    /// Counted as `page-furniture-not-projected-v1`. See [`repeated_furniture`].
    pub drop_furniture: bool,
    /// Keep a table's header row that the next page repeats, where the table goes on there as
    /// one ([`continued_tables`], decision #142), as a row of the joined table. By default it goes
    /// (decision #151), as a reader of the page skips it, counted as
    /// `repeated-table-header-not-projected-v1`; the record keeps it. This wins over
    /// [`Self::drop_furniture`].
    pub keep_repeated_header: bool,
    /// Keep text the document drew outside every page box. By default it goes, as a reader of the
    /// page never sees it, counted as `off-page-text-not-projected-v1`; the record keeps it with
    /// its `off-page-text` finding, so `extract` is unchanged (D4-S5).
    ///
    /// Default `false` in the sense [`Self::keep_repeated_header`] is: the text goes unless a
    /// caller asks for it. Set it to read a page as the file draws it rather than as a reader
    /// sees it — a page extracted from a wider original keeps the neighbour it carries.
    /// See [`OFF_PAGE_TEXT_NOT_PROJECTED`].
    pub keep_off_page: bool,
    /// Write a list item for each layout unit opening with a list marker, on a document that
    /// declares no author structure (decision #138): a bullet, or a number of up to three digits
    /// or one letter closed by `.` or `)` — `1.`, `a)`, `(3)` — followed by its text. The
    /// marker stays as the page drew it, after `- `, the item holds the rest of its unit, and the
    /// depth is read from where it stands against the items open before it. A list is two items
    /// or more: a marker line with no other next to it stays a paragraph. A marker alone opens
    /// one only where the run after it stands apart. An inferred heading stays a heading, and
    /// furniture and a table's runs grow no item. Counted once per item as
    /// `list-items-inferred-from-markers-v1` in the structural census. **Known limits**:
    /// consecutive numbered lines the type rule did not read as headings (`1. Introduction` at
    /// body size) read as items; the roman `ii.` to `iv.` are no markers; and `- 2. x`, written as
    /// a tagged item is, renders as a bullet holding an ordered list. See [`marker_items`].
    pub infer_lists: bool,
    /// Leave out every text run the reader flagged with a [`crate::TextFinding`] (decision #139):
    /// drawn invisible, off the visible page, under a point, in a layer switched off, or filled in
    /// the colour beneath it — what a reader of the page does not see. **A scan's text layer
    /// stays**: a run whose findings are `invisible-render-mode`, with `tiny-text` or not, and
    /// whose origin a placed image holds (`runs_inside`, decision #97) on a page its images
    /// together cover half of or more, is the words of the picture under it. **So does every run
    /// of those findings on a page holding a picture whose place the record does not state**
    /// (decision #205) — one set through a turned matrix, as a deskewed scan is — wherever on
    /// the page the run lies, since it may be that picture's words. **An off-page run
    /// goes only where its measured box is known and misses the visible box**; one extract gives no
    /// box — any whose box crosses the media box's edge — stays. A run goes as though the page had not drawn it: the block around it goes
    /// on, and a table cell keeps its other runs. Counted as `flagged-text-not-projected-v1`;
    /// without the option, the runs it would leave out are counted as `flagged-runs-written-v1`
    /// (decision #206). See [`flagged_runs`].
    pub drop_flagged: bool,
    /// Write every run's text without the marks for its style (decision #158): no `**`, `*`,
    /// `~~`, `<u>`, `<sup>` or `<sub>` in Markdown, no `<strong>`, `<em>`, `<s>`, `<u>`, `<sup>`
    /// or `<sub>` in HTML. The text, headings, lists and tables are as without it; only the
    /// marks go, each a `syntax` segment, and every `source` segment is the one the styled text
    /// has — cut where a mark would have stood — so each byte keeps its anchor. For a reader that
    /// compares text and has no use for its look. Counted as `inline-styles-not-written-v1`, once
    /// per run a mark would have marked. See [`emitter`]. **Known limit**: Markdown escapes no
    /// block syntax in a run's text, so a styled run opening a line with `#`, `>`, `-` or `1.`,
    /// which its marks kept as text, reads as a heading, a quote or a list item without them, as
    /// a plain run already does.
    pub unstyled: bool,
}

/// The emitter a projection writes with: emphasis as the runs carry it, or, where the caller asked
/// for unstyled text (decision #158), its spans opened and closed as they would be with no mark
/// written — so each `source` segment is the one the styled text has (review: with no emphasis at
/// all, a bold run and the plain run after it in one marked-content sequence ran into one segment
/// naming both). [`Emit::unwritten_runs`] counts the runs written so.
pub(crate) fn emitter(nodes: &[crate::Node], markup: Markup, unstyled: bool) -> Emit {
    let mut e = Emit::with_emphasis(nodes, markup);
    e.emphasis.unwritten = unstyled;
    e
}

/// The runs [`ProjectionOptions::drop_flagged`] leaves out: every text run carrying a finding,
/// but three kinds of run a reader may see.
///
/// - **A scan's text layer**: a run whose findings are `invisible-render-mode`, and
///   `tiny-text` with it or not, whose origin lies in a placed image (`runs_inside`, decision #97)
///   on a page where the images together cover half the page or more — one picture, or strips.
/// - **Any run of those findings on a page holding a picture whose place the record does not
///   state** (decision #205), wherever on the page the run lies: a picture set through a turned
///   matrix ([`crate::PaintedRect::NotAxisAligned`], a scanner's deskew of a fraction of a
///   degree) or one this profile cannot express (`Malformed`). Such a picture has no rectangle,
///   so no run is listed inside it and its share of the page cannot be measured; the run may be
///   its words, and what this cannot say is unseen stays. Measured before it was written: on
///   ParseBench and ParseBench-2 the option took the whole text layer off five scanned pages a
///   reader sees whole, every one a deskewed scan. **Known limits**: the record states neither
///   such a picture's size nor whether it shows, and `NotAxisAligned` is also what a placement
///   collapsed to a line or a point reads as, so one of any size, on the page or off it, keeps
///   every such run of its page — a run inside a small placed picture too, which on any other
///   page goes. Narrowing it needs the reader to record an extent for a turned picture.
/// - **A run that may show**: a run whose one finding is `off-page` — its origin is off the
///   visible box — unless its measured box is known and misses that box. Extract gives no box to
///   a run whose box crosses the media box's edge, so such a run stays, whether one glyph or every
///   glyph lies off the page.
pub(crate) fn flagged_runs(repr: &DocumentRepresentation) -> std::collections::BTreeSet<&str> {
    let payload = repr.payload();
    type Ink = (i64, i64, i64, i64);
    let pages: std::collections::BTreeMap<u32, (Ink, &crate::NodeId)> = payload
        .pages
        .iter()
        .map(|p| {
            let seen = p.visible.map_or((0, 0, p.width, p.height), |v| {
                (v.x0(), v.y0(), v.x1(), v.y1())
            });
            (p.index, (seen, &p.id))
        })
        .collect();
    // Each page's placed images, cut to the page, and the runs they hold.
    let mut placed: std::collections::BTreeMap<u32, (Vec<Ink>, Vec<&str>)> = Default::default();
    // The pages holding a picture whose place the record does not state (decision #205).
    let mut unplaced: std::collections::BTreeSet<&crate::NodeId> = Default::default();
    for n in &payload.nodes {
        if let (crate::NodeAttributes::Image(a), crate::NativeLocator::PdfImage(at)) =
            (&n.attributes, &n.native_locator)
        {
            match (at.rect.painted(), pages.get(&at.page)) {
                (Some(r), Some(((x0, y0, x1, y1), _))) => {
                    let entry = placed.entry(at.page).or_default();
                    entry.0.push((
                        r.x0().max(*x0),
                        r.y0().max(*y0),
                        r.x1().min(*x1),
                        r.y1().min(*y1),
                    ));
                    entry.1.extend(a.runs_inside.iter().map(|id| id.as_str()));
                }
                // By the image's own page node, which is what a run's `parent` names too.
                (None, _) => {
                    unplaced.insert(&n.parent);
                }
                (Some(_), None) => {}
            }
        }
    }
    let scanned: std::collections::BTreeSet<&str> = placed
        .into_iter()
        .filter(|(page, (rects, _))| {
            pages.get(page).is_some_and(|((x0, y0, x1, y1), _)| {
                // In 128 bits: a page a hundred million points a side has an area past `i64`,
                // and the product wrapped either way — a scan read as covering nothing, or a
                // small picture as covering half a page of negative area (decision #205).
                let side = |lo: &i64, hi: &i64| (i128::from(*hi) - i128::from(*lo)).max(0);
                2 * union_area(rects) >= side(x0, x1) * side(y0, y1)
            })
        })
        .flat_map(|(_, (_, runs))| runs)
        .collect();
    let seen_of: std::collections::BTreeMap<&crate::NodeId, Ink> =
        pages.values().map(|(seen, id)| (*id, *seen)).collect();
    payload
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            use crate::TextFinding::{InvisibleRenderMode, OffPage, TinyText};
            text_run_attributes(n).is_some_and(|a| match a.findings[..] {
                [] => false,
                [InvisibleRenderMode] | [InvisibleRenderMode, TinyText] => {
                    !scanned.contains(n.id.as_str()) && !unplaced.contains(&n.parent)
                }
                [OffPage] => measured_box(repr, *i)
                    .zip(seen_of.get(&n.parent))
                    .is_some_and(|((a0, b0, a1, b1), (x0, y0, x1, y1))| {
                        !(a0 < *x1 && *x0 < a1 && b0 < *y1 && *y0 < b1)
                    }),
                _ => true,
            })
        })
        .map(|(_, n)| n.id.as_str())
        .collect()
}

/// How many of [`flagged_runs`] the projection wrote ([`FLAGGED_RUNS_WRITTEN`]). One segment may
/// name several runs and one run several segments, so the ids are counted, not the segments.
pub(crate) fn flagged_written(repr: &DocumentRepresentation, segments: &[Segment]) -> usize {
    let flagged = flagged_runs(repr);
    segments
        .iter()
        .filter(|s| s.kind == SegmentKind::Source)
        .flat_map(|s| &s.node_ids)
        .filter(|id| flagged.contains(id.as_str()))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// Runs the document drew with no part of them on their page: the ones whose box D4-S5 measured
/// and found clear of the page, [`crate::GeometryAbsence::MeasuredOffPage`].
///
/// **The geometry decides it, alone** (decision #204). Until that decision the absence said only
/// that the page did not *contain* the box, which a run starting on the page and overrunning its
/// edge also satisfies, so this asked for the `OffPage` finding as well in order to spare such a
/// run: keyed on the absence alone, that reading dropped the visible heading `1. Introduction and
/// Methodology` on `01030000000036` and a `<UN>` the page does show on four more. #204 gave the
/// crossing case its own absence, [`crate::GeometryAbsence::MeasuredAcrossPageEdge`], so the
/// geometry now answers this rule's question exactly and the finding has no work left to do.
///
/// **Asking for the finding as well would now spare text nobody can see.** It tests the run's
/// ORIGIN, and a run whose origin is on the page can still draw every glyph it has off the page;
/// requiring it would keep that run, which is the opposite of what this rule is for.
///
/// Narrower than [`flagged_runs`], deliberately: that function is the whole of decision #139's
/// option — invisible render mode, tiny text, a switched-off layer, the colour beneath — and
/// leaving out unreadable off-page text is the only part of that ground which is a default.
pub(crate) fn off_page_runs(repr: &DocumentRepresentation) -> std::collections::BTreeSet<&str> {
    repr.payload()
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            // The geometry alone, and it is now enough (decision #204). D4-S5 measures the box
            // against the page, and `MeasuredOffPage` says no part of it is on one -- which is
            // exactly this rule's question: text nobody can see.
            //
            // Until that variant split, the absence said only that the page did not CONTAIN the
            // box, so this asked for the `OffPage` finding too, to spare a run that crosses an
            // edge: a reader sees that run. Now the absence answers it exactly, and asking for
            // the finding as well would SPARE text nobody can see -- this returns the runs to
            // LEAVE OUT, so a second conjunct only shrinks that set -- because the finding tests
            // the run's ORIGIN, and a run whose origin is on the page can still draw every glyph
            // it has off the page.
            text_run_attributes(n).is_some()
                && matches!(
                    repr.geometry_at(*i),
                    Some(crate::GeometryPresence::Absent(
                        crate::GeometryAbsence::MeasuredOffPage
                    ))
                )
        })
        .map(|(_, n)| n.id.as_str())
        .collect()
}

/// The area the rectangles `(x0, y0, x1, y1)` cover together, overlaps once: column by column
/// between the x edges, the y spans each column holds merged.
fn union_area(rects: &[(i64, i64, i64, i64)]) -> i128 {
    let mut xs: Vec<i64> = rects.iter().flat_map(|r| [r.0, r.2]).collect();
    xs.sort_unstable();
    xs.dedup();
    xs.windows(2)
        .map(|w| {
            let mut spans: Vec<(i64, i64)> = rects
                .iter()
                .filter(|r| r.0 <= w[0] && w[1] <= r.2 && r.1 < r.3)
                .map(|r| (r.1, r.3))
                .collect();
            spans.sort_unstable();
            let (mut total, mut reach) = (0_i128, i64::MIN);
            for (lo, hi) in spans {
                total += (i128::from(hi) - i128::from(lo.max(reach))).max(0);
                reach = reach.max(hi);
            }
            total * (i128::from(w[1]) - i128::from(w[0]))
        })
        .sum()
}

/// Takes the runs `left` names out of every planned cell (decision #139), so the projection meets
/// each as a run no table owns and leaves it out there. A cell of nothing else is written empty.
pub(crate) fn leave_cells(plans: &mut [TablePlan<'_>], left: &std::collections::BTreeSet<&str>) {
    for slot in plans.iter_mut().flat_map(|p| p.slots.iter_mut()) {
        slot.retain(|n| !left.contains(n.id.as_str()));
    }
}

/// The runs [`ProjectionOptions::drop_furniture`] leaves out: each furniture line whose text
/// another page repeats, on the same side of it and across the same place.
///
/// **A line, never a run**: a page's consecutive furniture runs on one baseline, so a running
/// head set a run per word, or per letter, goes whole or stays whole, and a title set apart on
/// one page keeps every word another page's furniture shares. Its text is compared without its
/// whitespace and with each run of digits read as one digit. Its side is the half of its page the
/// middle of its measured box lies in — for a flagged line the side its band names — and its
/// place the span across the page that box covers, which must overlap the other line's. A line
/// with no text, or no measured box, is not compared, so a space a page drew as an `/Artifact`
/// still joins what lies either side of it; and a table's run is left to its cell, as
/// [`overprinted_runs`] leaves it. A Word header or footer part's runs are [`office_furniture`]'s.
pub(crate) fn repeated_furniture<'a>(
    repr: &'a DocumentRepresentation,
    owner: &std::collections::HashMap<&str, usize>,
) -> std::collections::BTreeSet<&'a str> {
    type Ink = (i64, i64, i64, i64);
    let payload = repr.payload();
    // Each line: its runs, its page, its text as compared, and its box.
    let mut lines: Vec<(Vec<&str>, &crate::NodeId, String, Option<Ink>)> = Vec::new();
    let mut prev: Option<&crate::Node> = None;
    for (i, n) in payload.nodes.iter().enumerate() {
        let furniture = (text_run_attributes(n).is_some_and(|a| a.furniture.is_some())
            || is_page_artifact(n))
            && !owner.contains_key(n.id.as_str());
        if !furniture {
            prev = None;
            continue;
        }
        if !prev.is_some_and(|p| p.parent == n.parent && !on_different_lines(p, n)) {
            lines.push((Vec::new(), &n.parent, String::new(), None));
        }
        prev = Some(n);
        let (ids, _, key, ink) = lines.last_mut().expect("a line is open");
        ids.push(n.id.as_str());
        for c in n.text.chars().filter(|c| !c.is_whitespace()) {
            let c = if c.is_numeric() { '0' } else { c };
            if !(c == '0' && key.ends_with('0')) {
                key.push(c);
            }
        }
        if let Some((x0, y0, x1, y1)) = measured_box(repr, i) {
            *ink = Some(ink.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
                (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
            }));
        }
    }

    // By text and side, each line's span across, its page, and where it stands in `lines`.
    let height: std::collections::BTreeMap<&crate::NodeId, i64> =
        payload.pages.iter().map(|p| (&p.id, p.height)).collect();
    type Span<'p> = (i64, i64, &'p crate::NodeId, usize);
    let mut groups: std::collections::BTreeMap<(&str, bool), Vec<Span<'_>>> = Default::default();
    for (k, (_, page, key, ink)) in lines.iter().enumerate() {
        if let (false, Some((x0, y0, x1, y1)), Some(h)) = (key.is_empty(), ink, height.get(page)) {
            let top = y0 + y1 < *h;
            groups
                .entry((key, top))
                .or_default()
                .push((*x0, *x1, page, k));
        }
    }
    // A line repeats where a line of another page starts before it ends and ends after it starts.
    // Sorted by start, the lines starting before one ends are a prefix, so each prefix keeps the
    // furthest end, its page, and the furthest end on any other page.
    let mut repeated = vec![false; lines.len()];
    for group in groups.values_mut() {
        group.sort_unstable_by_key(|&(x0, ..)| x0);
        let mut reach: (Option<(i64, &crate::NodeId)>, i64) = (None, i64::MIN);
        let mut prefix = vec![reach];
        for &(_, x1, page, _) in group.iter() {
            reach = match reach {
                (None, other) => (Some((x1, page)), other),
                (Some((end, p)), other) if p == page => (Some((end.max(x1), p)), other),
                (Some((end, _)), _) if x1 > end => (Some((x1, page)), end),
                (best, other) => (best, other.max(x1)),
            };
            prefix.push(reach);
        }
        for &(x0, x1, page, k) in group.iter() {
            let (best, other) = prefix[group.partition_point(|&(start, ..)| start <= x1)];
            let end = match best {
                Some((end, p)) if p != page => end,
                _ => other,
            };
            repeated[k] |= end >= x0;
        }
    }
    lines
        .into_iter()
        .zip(repeated)
        .filter(|(_, r)| *r)
        .flat_map(|((ids, ..), _)| ids)
        .collect()
}

/// Decision #136. The runs of a Word header or footer part, which its section sets on its pages by
/// declaration and the record reads once: [`ProjectionOptions::drop_furniture`] leaves them out
/// whole, and a table they make up with them ([`plan_tables`]).
pub(crate) fn office_furniture(
    payload: &crate::representation::RepresentationPayload,
) -> std::collections::BTreeSet<&str> {
    payload
        .nodes
        .iter()
        .filter(|n| {
            matches!(&n.attributes, crate::NodeAttributes::OfficeRun(a) if a.furniture.is_some())
        })
        .map(|n| n.id.as_str())
        .collect()
}

/// U+0000 in node text, which neither projection writes (review 2026-09-26).
///
/// **Neither format can carry it.** CommonMark replaces it with U+FFFD, and an HTML parser drops
/// it from text and reads `&#0;` as U+FFFD — so a `source` segment holding one renders as a string
/// the node does not hold. There is no escape to reach for, since both formats' references land on
/// U+FFFD. So [`Emit::source_encoded`] and its siblings write the text without it, and this counts
/// it, as [`HYPHENATION_REJOIN_DROPPED`] counts a hyphen: a character of node text, really not in
/// the output.
///
/// **Only U+0000.** Every other control survives both formats — CommonMark passes it as text, and
/// an HTML parser keeps it with a parse error, which a numeric reference raises too. For
/// U+0080–U+009F a reference would be worse: HTML reads `&#x92;` as U+2019.
///
/// `chars` is the number removed; `nodes` the number of runs that held one.
pub(crate) const NULL_CHARACTERS_NOT_PROJECTED: &str = "null-characters-not-projected-v1";

/// The bucket a non-projected node belongs to.
///
/// One per node kind rather than one catch-all, because each is a different fact about the
/// document and collapsing them would put "we dropped 40 characters" where "a reviewer's note and
/// a form value are different things" belongs.
pub(crate) fn dropped_code(kind: NodeKind) -> Option<&'static str> {
    match kind {
        NodeKind::TextRun => None,
        // v1-S4: a field's `/V` lives in the AcroForm tree and no content stream draws it. That
        // slice exists to keep it distinguishable from page text; pasting it into a Markdown body
        // would undo exactly that.
        NodeKind::FormField => Some("form-field-values-not-projected-v1"),
        // A reviewer's note is markup OVER the document. A consumer who cannot tell it from the
        // page's own words cannot cite either one safely.
        NodeKind::Annotation => Some("annotation-text-not-projected-v1"),
        // A placement, not a picture — zero characters. The bucket is almost always 0 and exists
        // so the census is exhaustive by construction rather than by the reader trusting that an
        // image node carries no text.
        NodeKind::Image => Some("image-nodes-carry-no-text-v1"),
    }
}

/// One geometric block: the nodes it holds, in order, and the text they join to (v2.2-S7).
///
/// **The text is verbatim concatenation and nothing else.** A space the page drew is a run of its
/// own, with its own characters, so joining member texts reproduces exactly what the document
/// drew and invents no separator. That is why this carries no space rule where the Markdown
/// projection needs one: Markdown normalizes whitespace and must render a drawn space as its own
/// single byte, and this does not render anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeometricBlock {
    /// Indices into the node slice this was built from, in order.
    pub members: Vec<usize>,
    /// The members' own text, concatenated.
    pub text: String,
}

/// Group runs into blocks by the rule both projections already use (v2.2-S7).
///
/// **This is `where`, never `what`** — decision #19. A block is a set of runs the page drew as one
/// piece of ink; it is not a paragraph, a heading, a section or a column, and nothing downstream
/// may read a role from one.
///
/// The clauses are the ones [`to_markdown`] joins on, called rather than restated so the two
/// cannot drift: a declared marked-content group ([`group_key`]); across two, the runs of one
/// block element and the children of one kind of element along one line ([`sequence_join`],
/// decision #84); or, where the document declared nothing, the next ink along one baseline
/// ([`line_key`] + [`ink_sequenced`], with the reach capped by [`ink_reach`]). What this does NOT carry is the projection-specific breaks — list
/// items, hyphen rejoins and heading markers are renderings, and a grounding consumer wants the
/// ink.
///
/// `table_owned` names the node ids a table already claims. A cell's runs are grounded through
/// the table, so merging them into a prose block would put one run in two places.
pub fn geometric_blocks(
    nodes: &[crate::Node],
    table_owned: &std::collections::BTreeSet<&str>,
) -> Vec<GeometricBlock> {
    let pitch = pitch_reference(nodes);
    let stretches = read_stretches(nodes, &pitch);
    let mut out: Vec<GeometricBlock> = Vec::new();
    let mut open_group: Option<GroupKey> = None;
    let mut open_line: Option<LineKey> = None;
    let mut line_ink: Option<(&crate::Node, i64, FontMeasure)> = None;
    let mut open_prev: Option<&crate::Node> = None;

    for (i, node) in nodes.iter().enumerate() {
        // A node of another kind, or one a table already claims, is its own block and closes
        // whatever was open — the same two resets the emitter makes.
        let standalone =
            node.kind != crate::NodeKind::TextRun || table_owned.contains(node.id.as_str());

        let key = group_key(node);
        let joins =
            !standalone
                && match (open_group, key, open_prev) {
                    (Some(open), Some(k), Some(_)) if open == k => true,
                    (Some(open), Some(k), Some(prev)) => {
                        let between = Between {
                            space: prev.reading_text().ends_with(char::is_whitespace)
                                || node.reading_text().starts_with(char::is_whitespace),
                            contiguous: read_together(&stretches, prev, node)
                                .unwrap_or_else(|| ink_contiguous(prev, node, &pitch)),
                        };
                        sequence_join(open, k, prev, node, between, line_ink, &pitch).is_some()
                    }
                    (None, None, Some(prev)) => read_together(&stretches, prev, node)
                        .unwrap_or_else(|| match (open_line, line_ink) {
                            (Some(line), Some((ink, end, reference))) => {
                                same_line(line, node, reference)
                                    && ink_sequenced(ink, end, reference, node)
                            }
                            _ => false,
                        }),
                    _ => false,
                };

        match out.last_mut() {
            Some(block) if joins => {
                block.members.push(i);
                block.text.push_str(node.reading_text());
            }
            _ => out.push(GeometricBlock {
                members: vec![i],
                text: node.reading_text().to_string(),
            }),
        }

        if standalone {
            open_group = None;
            open_prev = None;
            open_line = None;
            line_ink = None;
        } else {
            open_group = key;
            open_prev = Some(node);
            open_line = line_key(node);
            line_ink = ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
            if line_ink.is_none() {
                open_line = None;
            }
        }
    }
    out
}

// -------------------------------------------------------------------------------------------
// The emitter
// -------------------------------------------------------------------------------------------

/// The string being built and the map being built beside it, in lockstep.
///
/// Every byte of the Markdown goes through [`Emit::syntax`] or [`Emit::source`], which is what
/// makes law 2 hold **by construction** rather than by a final audit: there is no `push_str` in
/// the projection that does not also record what it pushed.
pub(crate) struct Emit {
    pub(crate) markdown: String,
    pub(crate) segments: Vec<Segment>,
    /// Characters that landed in a `source` segment, which is `coverage.source_chars_emitted`.
    pub(crate) emitted_chars: usize,
    /// Bold and italic, where a run's font declares them (decision #38). Inert — and every byte
    /// what it was before — on a representation with no styled run.
    emphasis: Emphasis,
    /// A style's mark would have stood here and was not written ([`ProjectionOptions::unstyled`],
    /// decision #158): the next `source` bytes open a segment of their own, as they would after
    /// the mark.
    cut: bool,
    /// The last character the styled text would have written, its unwritten marks counted
    /// (decision #158, third review): what a rule reading the text before a span reads, so the
    /// unstyled text decides as the styled one does.
    tail: Option<char>,
    /// Decision #168: the boxes the pages draw beside runs, by run id — one before it, one after.
    boxes: std::collections::BTreeMap<String, (bool, bool)>,
    /// Decision #168: the run a box is drawn after, and how many wait there — two where a word
    /// joined over its line's end has one after each half — written before the next syntax that
    /// leaves the run or the next run's text.
    box_after: Option<(String, usize)>,
    /// Decision #168: the boxes written, which [`DRAWN_BOXES_WRITTEN`] counts.
    boxes_written: usize,
}

/// Whether a run's font declares itself bold and italic (decision #38), whether a drawn line
/// strikes it through or underlines it (decision #154), and whether it is set as a superscript or
/// a subscript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    under: bool,
    script: Option<crate::Script>,
}

/// The markup a projection writes emphasis in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Markup {
    /// `**bold**`, `*italic*`, `***both***`.
    Markdown,
    /// `<strong>`, `<em>`, both nested.
    Html,
}

impl Style {
    fn of(node: &crate::Node) -> Self {
        match &node.attributes {
            crate::NodeAttributes::TextRun(a) => Self {
                bold: a.bold,
                italic: a.italic,
                strike: a.strikeout,
                under: a.underline,
                script: a.script,
            },
            _ => Self::default(),
        }
    }

    /// The opening and closing markers, empty for unstyled text. A script nests inside the
    /// emphasis — `**x<sup>2</sup>**` — and is written as an HTML element in both projections,
    /// since Markdown has no syntax of its own for one. A strikeout (`~~`, `<s>`) holds the
    /// emphasis, and an underline (`<u>` in both, Markdown having none) holds the strikeout
    /// (decision #154): `<u>~~**x**~~</u>`. A whole line in bold and underlined alone is written
    /// with the bold outside, `**<u>x</u>**`, once the line ends, save where
    /// [`Emit::bold_outside`] says not.
    fn markers(self, markup: Markup) -> (String, String) {
        let (uopen, uclose) = if self.under {
            ("<u>", "</u>")
        } else {
            ("", "")
        };
        let (xopen, xclose) = match (markup, self.strike) {
            (_, false) => ("", ""),
            (Markup::Markdown, true) => ("~~", "~~"),
            (Markup::Html, true) => ("<s>", "</s>"),
        };
        let (open, close) = match (markup, self.bold, self.italic) {
            (_, false, false) => ("", ""),
            (Markup::Markdown, true, true) => ("***", "***"),
            (Markup::Markdown, true, false) => ("**", "**"),
            (Markup::Markdown, false, true) => ("*", "*"),
            (Markup::Html, true, true) => ("<strong><em>", "</em></strong>"),
            (Markup::Html, true, false) => ("<strong>", "</strong>"),
            (Markup::Html, false, true) => ("<em>", "</em>"),
        };
        let (sopen, sclose) = match self.script {
            None => ("", ""),
            Some(crate::Script::Superscript) => ("<sup>", "</sup>"),
            Some(crate::Script::Subscript) => ("<sub>", "</sub>"),
        };
        (
            format!("{uopen}{xopen}{open}{sopen}"),
            format!("{sclose}{close}{xclose}{uclose}"),
        )
    }
}

/// The emphasis state an [`Emit`] keeps (decision #38).
///
/// A span opens where a run's style differs from the open span's and closes before the next
/// run of another style, before any syntax that is not spaces, and so at every block boundary.
/// Spaces the projection writes between runs are held until the next run, so a closing marker
/// sits against the text it closes — `**bold** text`, never `**bold **text`, which CommonMark
/// does not read as emphasis. No span opens inside a heading, which is marked already, or a
/// table cell. Every marker is `syntax`: the document drew no such bytes.
///
/// Decision #83: a **mark** — a run of punctuation alone, in no style of its own — set right after
/// a bold run stays inside the span, `**necessary?**` rather than `**necessary**?`, where a space,
/// a line's end, more punctuation or more of the span follows it. It is held until the next text
/// shows which: where that text starts with a letter or a digit the span closes before the mark,
/// since CommonMark reads no closing marker set between punctuation and a letter.
#[derive(Debug, Default)]
struct Emphasis {
    /// `None` where no run is styled, and then nothing below is consulted.
    markup: Option<Markup>,
    /// The styled runs, by node id.
    styles: std::collections::BTreeMap<String, Style>,
    open: Style,
    held: String,
    heading: bool,
    table: bool,
    mark: Option<Mark>,
    /// Decision #158: the spans open and close as they would, and their marks go unwritten.
    unwritten: bool,
    /// Decision #158: the runs written in a style whose marks went unwritten.
    unwritten_runs: usize,
    /// Decision #171: where the open span's marker, written at this offset, opens its line with
    /// `<u>**` and the bold inside it has not changed since.
    whole_line: Option<usize>,
}

/// A mark held after a bold span (decision #83): what [`Emit::source_encoded`] or
/// [`Emit::source_continuing`] was given, written once the next text shows where the span closes.
#[derive(Debug)]
struct Mark {
    text: String,
    chars: usize,
    node: String,
    continuing: bool,
}

impl Emit {
    pub(crate) fn new() -> Self {
        Self {
            markdown: String::new(),
            segments: Vec::new(),
            emitted_chars: 0,
            emphasis: Emphasis::default(),
            cut: false,
            tail: None,
            boxes: std::collections::BTreeMap::new(),
            box_after: None,
            boxes_written: 0,
        }
    }

    /// Decision #168: write each box the pages draw beside its run, `☐` as syntax.
    pub(crate) fn with_drawn_boxes(&mut self, pages: &[crate::PageRecord]) {
        for b in pages.iter().flat_map(|p| &p.drawn_boxes) {
            let entry = self.boxes.entry(b.beside.as_str().to_owned()).or_default();
            match b.side {
                crate::BoxSide::Before => entry.0 = true,
                crate::BoxSide::After => entry.1 = true,
            }
        }
    }

    /// The boxes written beside their runs (decision #168): what [`DRAWN_BOXES_WRITTEN`] counts.
    pub(crate) fn boxes_written(&self) -> usize {
        self.boxes_written
    }

    /// Decision #168: before the text of `runs` — one run, or the two a word joined over its
    /// line's end is written from — the box drawn after the run written last, where one waits,
    /// then each box drawn before one of `runs`; the boxes drawn after them wait for whatever
    /// leaves `last`, the run whose text the write ends in, and are queued only once every box
    /// before is written, since writing one flushes what waits. Each box once: a run's text
    /// written in pieces, or past an escape, opens its boxes at its first piece.
    fn open_boxes(&mut self, runs: &[&str], last: &str) {
        if self
            .box_after
            .as_ref()
            .is_some_and(|(after, _)| !runs.contains(&after.as_str()) && after != last)
        {
            self.write_box_after(true);
        }
        let mut after = 0;
        for run in runs {
            if let Some((b, a)) = self.boxes.get_mut(*run) {
                let (b, a) = (std::mem::take(b), std::mem::take(a));
                if b {
                    self.boxes_written += 1;
                    self.syntax("\u{2610} ");
                }
                after += usize::from(a);
            }
        }
        // A run's boxes open once, so none already waits after `last`.
        if after > 0 {
            self.box_after = Some((last.to_owned(), after));
        }
    }

    /// Decision #168: the box drawn after the last run written, where one waits — with a space
    /// after it where the next run's text follows it straight on.
    fn write_box_after(&mut self, spaced: bool) {
        if let Some((_, waiting)) = self.box_after.take() {
            self.boxes_written += waiting;
            let mut boxes = " \u{2610}".repeat(waiting);
            if spaced {
                boxes.push(' ');
            }
            self.syntax(&boxes);
        }
    }

    /// An emitter that writes the bold and italic `nodes`' fonts declare, in `markup`.
    pub(crate) fn with_emphasis(nodes: &[crate::Node], markup: Markup) -> Self {
        let styles: std::collections::BTreeMap<String, Style> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let mut style = Style::of(n);
                // Decision #154 (review): a run holding a `~`, or set against one, is not written
                // struck in Markdown, where the tilde could run into the marker — closing the span
                // or opening a fence.
                let before = i.checked_sub(1).and_then(|k| nodes.get(k));
                let against = before.is_some_and(|b| b.text.ends_with('~'))
                    || nodes.get(i + 1).is_some_and(|a| a.text.starts_with('~'));
                if markup == Markup::Markdown && (n.text.contains('~') || against) {
                    style.strike = false;
                }
                (n.id.as_str().to_owned(), style)
            })
            .filter(|(_, style)| *style != Style::default())
            .collect();
        let mut e = Self::new();
        if !styles.is_empty() {
            e.emphasis = Emphasis {
                markup: Some(markup),
                styles,
                ..Emphasis::default()
            };
        }
        e
    }

    /// The runs written in a style whose marks went unwritten (decision #158): what
    /// [`INLINE_STYLES_NOT_WRITTEN`] counts.
    pub(crate) fn unwritten_runs(&self) -> usize {
        self.emphasis.unwritten_runs
    }

    /// The block just opened is a heading: no span opens in it before the next line break.
    pub(crate) fn heading(&mut self) {
        self.emphasis.heading = true;
    }

    /// A table starts (`true`) or ends: no span opens in its cells.
    pub(crate) fn table(&mut self, inside: bool) {
        if inside {
            self.settle(true);
            self.close_emphasis(false);
            self.flush_held();
        }
        self.emphasis.table = inside;
    }

    /// Close any open span and write any held spaces: the end of the projection.
    pub(crate) fn finish(&mut self) {
        self.write_box_after(false);
        self.settle(true);
        self.close_emphasis(true);
        self.flush_held();
    }

    /// Close the open span; `line_end` where its line ends after it, held spaces aside.
    fn close_emphasis(&mut self, line_end: bool) {
        if let Some(markup) = self.emphasis.markup {
            let (_, close) = self.emphasis.open.markers(markup);
            self.write_mark(&close);
            if let Some(at) = self.emphasis.whole_line.take().filter(|_| line_end) {
                self.bold_outside(at);
            }
            self.emphasis.open = Style::default();
        }
    }

    /// Decision #171: a whole line in bold and underlined alone, `<u>**X**</u>` just closed, is
    /// written `**<u>X</u>**` — the same bytes, the bold now outside — since ParseBench reads a
    /// line as a bold title only where it opens and closes with `**`. Only a whole line: two bold
    /// spans abutting mid-line would run into `****`. Both markers are syntax of their own length,
    /// so every segment stands. Not where the text holds a `*`, which the bold's run would take for
    /// its partner once the outer `**` stands against the line's edge, so that CommonMark reads no
    /// bold, or closes with a `\`, which would escape `</u>`.
    fn bold_outside(&mut self, at: usize) {
        let bold = if self.emphasis.open.italic {
            "***"
        } else {
            "**"
        };
        let end = self.markdown.len();
        let text = &self.markdown[at + bold.len() + 3..end - bold.len() - 4];
        if text.contains('*') || text.ends_with('\\') {
            return;
        }
        self.markdown
            .replace_range(end - bold.len() - 4..end, &format!("</u>{bold}"));
        self.markdown
            .replace_range(at..at + bold.len() + 3, &format!("{bold}<u>"));
    }

    /// A style's mark: written, or, where the caller asked for unstyled text (decision #158), left
    /// out with the `source` segment cut where it would have stood, so every segment is the one
    /// the styled text has.
    fn write_mark(&mut self, s: &str) {
        if !self.emphasis.unwritten {
            self.write_syntax(s);
        } else if let Some(last) = s.chars().last() {
            self.cut = true;
            self.tail = Some(last);
        }
    }

    fn flush_held(&mut self) {
        let held = std::mem::take(&mut self.emphasis.held);
        self.write_syntax(&held);
    }

    /// Whether `s`, `node`'s text, is a mark set right after a bold span (decision #83). Not after
    /// a script, and never one holding a character Markdown reads as inline syntax: a `\` there
    /// would escape the closing marker, and a `` ` `` could open a code span across it.
    fn holds_mark(&self, node: &str, s: &str) -> bool {
        let open = self.emphasis.open;
        // Decision #154 (review): not after a strikeout or an underline, which the mark is not.
        open.bold
            && !open.strike
            && !open.under
            && open.script.is_none()
            && !self.emphasis.styles.contains_key(node)
            && s.chars()
                .all(|c| !c.is_alphanumeric() && !c.is_whitespace() && !"\\`*_<>&|#".contains(c))
    }

    /// Write the held mark (decision #83): inside the open span, or after it where `inside` is
    /// false.
    fn settle(&mut self, inside: bool) {
        if let Some(mark) = self.emphasis.mark.take() {
            if !inside {
                self.close_emphasis(false);
            }
            self.flush_held();
            self.write_source(&mark.text, mark.chars, &mark.node, mark.continuing);
        }
    }

    /// Open, close or continue a span for `s`, the text `node` is about to write.
    fn before_text(&mut self, node: &str, s: &str) {
        let Some(markup) = self.emphasis.markup else {
            return;
        };
        let style = if self.emphasis.table {
            Style::default()
        } else if self.emphasis.heading {
            // Decision #154: a heading is marked already, but not struck or underlined.
            let s = self.emphasis.styles.get(node).copied().unwrap_or_default();
            Style {
                strike: s.strike,
                under: s.under,
                ..Style::default()
            }
        } else {
            self.emphasis.styles.get(node).copied().unwrap_or_default()
        };
        self.settle(style == self.emphasis.open || !s.starts_with(char::is_alphanumeric));
        if style == self.emphasis.open {
            self.flush_held();
            return;
        }
        // Decision #131: where only the script changes, with nothing held between, the emphasis
        // stays open and only the script's element closes and opens: `*U<sub>t</sub>*`, where
        // closing it wrote `*U**<sub>t</sub>*`, which CommonMark reads with its asterisks as text.
        let open = self.emphasis.open;
        if self.emphasis.held.is_empty()
            && (style.bold, style.italic, style.strike, style.under)
                == (open.bold, open.italic, open.strike, open.under)
        {
            let script = |script| Style {
                script,
                ..Style::default()
            };
            self.write_mark(&script(open.script).markers(markup).1);
            self.write_mark(&script(style.script).markers(markup).0);
            self.emphasis.open = style;
            return;
        }
        // Decision #154 (review): where a strikeout or an underline goes on and only what is
        // inside it changes, it stays open and only the emphasis inside it closes and opens:
        // `~~old**Act**now~~`, where closing it wrote `~~~~`, which is no strikeout.
        if (open.strike || open.under) && (style.strike, style.under) == (open.strike, open.under) {
            let inner = |s: Style| Style {
                strike: false,
                under: false,
                ..s
            };
            self.write_mark(&inner(open).markers(markup).1);
            self.flush_held();
            self.write_mark(&inner(style).markers(markup).0);
            self.emphasis.open = style;
            self.emphasis.whole_line = None;
            return;
        }
        self.close_emphasis(false);
        self.flush_held();
        // Decision #154 (review): GFM opens no `~~` set between a letter or digit and punctuation,
        // so `cost~~-~~effective` is text: a run whose `~~` would stand so is not written struck.
        let mut style = style;
        if markup == Markup::Markdown && style.strike && !style.under {
            let inner = Style {
                strike: false,
                ..style
            };
            let next = inner.markers(markup).0.chars().next().or(s.chars().next());
            if self.tail.is_some_and(char::is_alphanumeric)
                && next.is_some_and(|c| !c.is_alphanumeric())
            {
                style.strike = false;
            }
        }
        // Decision #171: a span opening its line `<u>**` may be the whole line.
        let (marker, at) = (style.markers(markup).0, self.markdown.len());
        let opens_line = at == 0 || self.markdown.ends_with('\n');
        self.write_mark(&marker);
        self.emphasis.open = style;
        self.emphasis.whole_line =
            (!self.emphasis.unwritten && opens_line && marker.starts_with("<u>**")).then_some(at);
    }

    /// Bytes this exporter invented. Coalesced with an immediately preceding syntax segment.
    ///
    /// **Coalescing is cosmetic and safe**: two adjacent syntax segments and one syntax segment
    /// say exactly the same thing about every byte, and a GFM row would otherwise produce four
    /// segments per empty cell. It can never merge across a `source` segment, because the match
    /// requires the previous segment to end where this one starts *and* to be syntax.
    pub(crate) fn syntax(&mut self, s: &str) {
        // Decision #168: a box drawn after a run stands before whatever leaves it; an escape
        // inside the run's text does not.
        if self.box_after.is_some() && !s.is_empty() && !s.starts_with('\\') {
            self.write_box_after(false);
        }
        if self.emphasis.markup.is_some() && !s.is_empty() {
            // Inside: no syntax either projection writes starts with a letter or a digit.
            self.settle(true);
            if s.bytes().all(|b| b == b' ') {
                self.emphasis.held.push_str(s);
                return;
            }
            self.close_emphasis(s.starts_with('\n'));
            self.flush_held();
            if s.contains('\n') {
                self.emphasis.heading = false;
            }
        }
        self.write_syntax(s);
    }

    fn write_syntax(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let start = self.markdown.len();
        self.markdown.push_str(s);
        let end = self.markdown.len();
        match self.segments.last_mut() {
            Some(last) if last.kind == SegmentKind::Syntax && last.end == start => last.end = end,
            _ => self.segments.push(Segment {
                kind: SegmentKind::Syntax,
                start,
                end,
                node_ids: Vec::new(),
            }),
        }
        self.cut = false;
        self.tail = s.chars().last();
    }

    /// Bytes that invert to `node`'s canonical text.
    ///
    /// **Never coalesced**, even with an adjacent source segment naming the same node: a segment
    /// is the unit a consumer inverts, and merging two would claim a contiguity in the document
    /// that only exists in this string.
    pub(crate) fn source(&mut self, s: &str, node: &str) {
        self.source_encoded(s, s.chars().count(), node);
    }

    /// Append to the previous `source` segment, naming this node alongside the ones already there.
    ///
    /// **The exception `Self::source`'s "never coalesced" states the rule for** (v2.2-S1). That
    /// rule refuses to merge two segments whose contiguity exists only in this string. Here the
    /// contiguity is the document's: both runs sit in one marked-content sequence and no gap was
    /// drawn between them, so the bytes really are adjacent on the page. `joined_source` already
    /// emits one segment naming two nodes for the hyphen join, on the same argument; this is that
    /// mechanism at block scale.
    ///
    /// A segment naming several nodes **reads and does not ground** — a consumer sees
    /// `node_ids.len() > 1` and knows the quote spans runs. That is the identical signal the
    /// hyphen join has carried since v1.1-S3.
    pub(crate) fn source_continuing(&mut self, s: &str, node: &str) {
        self.text(s, s.chars().count(), node, true);
    }

    /// Bytes that stand for `chars` characters of one node's text.
    ///
    /// # Why the count is a parameter (v1.1-S4)
    ///
    /// For Markdown the two are always the same: a `source` segment's bytes *are* the normalized
    /// text. HTML has to encode three characters as entities — `<` becomes `&lt;` — and those
    /// four bytes still stand for exactly **one** character the document drew.
    ///
    /// Law 4 counts **characters of node text**, not emitted bytes, so letting an entity inflate
    /// the count would break the census in the direction that hides things: `emitted` would exceed
    /// what the representation holds and the whitespace residue would underflow. Passing the
    /// unescaped count keeps `emitted + dropped == in_representation` exactly true, and keeps it
    /// true for the same reason on both artifacts.
    pub(crate) fn source_encoded(&mut self, s: &str, chars: usize, node: &str) {
        self.text(s, chars, node, false);
    }

    /// `node`'s text, written — or held, where it is a mark after a bold span (decision #83).
    /// `continuing` appends it to an adjacent `source` segment, as [`Self::source_continuing`].
    fn text(&mut self, s: &str, chars: usize, node: &str, continuing: bool) {
        let (s, chars) = writable(s, chars);
        if s.is_empty() {
            return;
        }
        self.open_boxes(&[node], node);
        if self.holds_mark(node, &s) {
            self.settle(true);
            self.emphasis.mark = Some(Mark {
                text: s.into_owned(),
                chars,
                node: node.to_string(),
                continuing,
            });
            return;
        }
        self.before_text(node, &s);
        if self.emphasis.unwritten && self.emphasis.open != Style::default() {
            self.emphasis.unwritten_runs += 1;
        }
        self.write_source(&s, chars, node, continuing);
    }

    /// Bytes of a drafting model's text, from the proposed block `id` (decision #147): never
    /// coalesced, never counted among the source characters, and no emphasis span is open across
    /// them.
    pub(crate) fn proposed(&mut self, s: &str, id: &str) {
        if s.is_empty() {
            return;
        }
        if self.emphasis.markup.is_some() {
            self.settle(true);
            self.close_emphasis(false);
            self.flush_held();
        }
        let start = self.markdown.len();
        self.markdown.push_str(s);
        self.segments.push(Segment {
            kind: SegmentKind::Proposed,
            start,
            end: self.markdown.len(),
            node_ids: vec![id.to_string()],
        });
        self.cut = false;
        self.tail = s.chars().last();
    }

    fn write_source(&mut self, s: &str, chars: usize, node: &str, continuing: bool) {
        let start = self.markdown.len();
        self.markdown.push_str(s);
        let end = self.markdown.len();
        match self.segments.last_mut() {
            Some(last)
                if continuing
                    && !self.cut
                    && last.kind == SegmentKind::Source
                    && last.end == start =>
            {
                last.end = end;
                if last.node_ids.iter().all(|id| id != node) {
                    last.node_ids.push(node.to_string());
                }
            }
            _ => self.segments.push(Segment {
                kind: SegmentKind::Source,
                start,
                end,
                node_ids: vec![node.to_string()],
            }),
        }
        self.cut = false;
        self.tail = s.chars().last().or(self.tail);
        self.emitted_chars += chars;
    }

    /// The two halves of a word the document broke across a line, written as one word (v1.1-S3).
    ///
    /// # One segment naming two nodes
    ///
    /// [`Segment::node_ids`] has always been a list; this is the first emitter to put more than
    /// one id in it. It has to be one segment: the hyphen that marked where the halves met is no
    /// longer in the string, so there is no byte offset at which the first run stops being the
    /// answer and the second starts. Splitting it into two adjacent segments would put that
    /// boundary somewhere and claim a precision the join threw away.
    ///
    /// A consumer inverting these bytes gets both runs, which is what the page has.
    pub(crate) fn joined_source(&mut self, s: &str, first: &str, second: &str) {
        self.joined_source_encoded(s, s.chars().count(), first, second);
    }

    /// [`Self::joined_source`], with the character count given rather than measured.
    ///
    /// The HTML projection needs it for the reason [`Self::source_encoded`] exists: its bytes are
    /// entity-encoded, so they may stand for fewer characters than they occupy.
    pub(crate) fn joined_source_encoded(
        &mut self,
        s: &str,
        chars: usize,
        first: &str,
        second: &str,
    ) {
        let (s, chars) = writable(s, chars);
        if s.is_empty() {
            return;
        }
        // Decision #168: both runs' boxes, around the word they now write together.
        self.open_boxes(&[first, second], second);
        self.before_text(first, &s);
        if self.emphasis.unwritten && self.emphasis.open != Style::default() {
            self.emphasis.unwritten_runs += 2;
        }
        let start = self.markdown.len();
        self.markdown.push_str(&s);
        self.segments.push(Segment {
            kind: SegmentKind::Source,
            start,
            end: self.markdown.len(),
            node_ids: vec![first.to_string(), second.to_string()],
        });
        self.cut = false;
        self.tail = s.chars().last().or(self.tail);
        self.emitted_chars += chars;
    }

    /// A node's text inside a GFM cell, with the two characters GFM reads as structure escaped.
    ///
    /// # The backslash is syntax and the character it escapes is source
    ///
    /// GFM ends a cell at `|`, so a cell holding `a|b` has to be written `a\|b`. Emitting `\|` as
    /// one `source` segment would be the lie this module exists to avoid — the map would claim the
    /// document drew a backslash it never drew, and a consumer slicing that segment would get two
    /// characters where the page has one.
    ///
    /// So the escape is `syntax` and the escaped character stays `source`. A quote containing the
    /// pipe still inverts; a quote that reaches back over the backslash does not, which is the
    /// correct answer for a byte the exporter invented.
    ///
    /// **`\` is escaped too, not only `|`.** A cell whose text is literally `\|` would otherwise
    /// come out as `\` + `\|`, and GFM reads that as an escaped backslash followed by a *live*
    /// pipe — the cell would split at a character the document merely printed.
    fn cell_source(&mut self, text: &str, node: &str) {
        // Decision #168: a box before the run stands before an escape its text opens with.
        if !text.is_empty() {
            self.open_boxes(&[node], node);
        }
        let mut rest = text;
        while let Some(at) = rest.find(['|', '\\']) {
            self.source(&rest[..at], node);
            self.syntax("\\");
            let width = rest[at..].chars().next().map_or(0, char::len_utf8);
            self.source(&rest[at..at + width], node);
            rest = &rest[at + width..];
        }
        self.source(rest, node);
    }
}

/// `s` as a `source` writer may write it: without U+0000, and `chars` less as many.
///
/// Every [`Emit`] method that takes node text calls this first, so no path through either
/// projection writes the character; [`census`] counts what it removed, as
/// [`NULL_CHARACTERS_NOT_PROJECTED`]. `chars` counts the unescaped text, so an HTML entity beside
/// a U+0000 is still one character and the U+0000 is still one fewer.
fn writable(s: &str, chars: usize) -> (std::borrow::Cow<'_, str>, usize) {
    match s.matches('\0').count() {
        0 => (std::borrow::Cow::Borrowed(s), chars),
        n => (std::borrow::Cow::Owned(s.replace('\0', "")), chars - n),
    }
}

/// What the last block emitted was, so the separator between two of them is the right one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// A paragraph, a heading, or a table: separated from anything by a blank line.
    Standalone,
    /// A list item at this depth. Two list items are separated by **one** newline whatever their
    /// depths, because a blank line between them makes GFM a *loose* list — every item wrapped in
    /// a paragraph — and because a deeper item on the next line is exactly how GFM spells a
    /// sub-list.
    ListItem(usize),
}

/// Write the separator between the previous block and the one about to be written.
///
/// Nothing at the start of the document; a single newline between two list items; a blank line
/// everywhere else. All `syntax` — the document drew no separators, this exporter did, and a
/// quote spanning one is the string v1.1 exists to mark unquotable.
fn separate(e: &mut Emit, last: &mut Option<Block>, next: Block) {
    match (*last, next) {
        (None, _) => {}
        (Some(Block::ListItem(_)), Block::ListItem(_)) => e.syntax("\n"),
        _ => e.syntax("\n\n"),
    }
    *last = Some(next);
}

/// Project a representation into Markdown plus its map.
///
/// # The rule, in full — `markdown-blocks-v17`
///
/// 1. **Text runs only.** Every other node kind is dropped into its own named bucket. **Page
///    artifacts are NOT dropped**: a running head is a `text_run` carrying
///    `structural_locator: pdf_artifact`, and checklist O21/O22 is explicit that a reader deleting
///    running heads has silently edited the document. The flag stays in the representation and a
///    consumer that wants them gone drops them itself, knowing it did — or asks
///    [`to_markdown_with`] to, which counts what it left out (decision #134).
/// 2. **A heading when the tree says so**, `#` through `######` — or `#` where the reader read a
///    line as a heading from its type (decision #29); a paragraph otherwise.
/// 3. **A GFM table** for every table on the representation, at the position of the first run one
///    of its cells claims. A run emitted inside a table is **not** also emitted as a paragraph —
///    the characters move from linear source to cell source, they are not duplicated and they are
///    not dropped — but for a header row the next page repeats where the table goes on there,
///    left out and counted unless kept (decision #151).
/// 4. **A list item** for a run the structure tree places in an `/L`; nothing for a bullet
///    glyph, a hanging indent or a font name — unless the caller asks [`to_markdown_with`] to read
///    a unit opening with a marker as one, counted (decision #138).
/// 5. **Blank line between blocks**, which is `syntax` — the document drew no such bytes.
/// 6. **Node text is normalized** by [`normalize`], and a node whose normalization is empty
///    contributes no segment at all rather than an empty one. A DOCX run keeps its tabs and line
///    breaks ([`projected_text`]), and a DOCX paragraph's runs are one block (decision #130).
/// 7. **A word broken across a line is closed up** — v1.1-S3's one cosmetic, and the only clause
///    here that removes a character that is not whitespace (rule 6 collapses runs of it, and
///    counts them too). The conditions are [`hyphen_tail`]'s, or [`lone_hyphen_tail`]'s where
///    the line's hyphen is a run of its own (decision #160), the joined bytes are one `source`
///    segment naming both runs, and the hyphen is counted in `HYPHENATION_REJOIN_DROPPED`.
///    **The representation is untouched**: `extract` still holds both halves with the hyphen
///    verbatim, so the joined word is readable and *not* citable, and the map says which two
///    strings are.
/// 8. **U+0000 is not written.** Markdown cannot carry it; see [`NULL_CHARACTERS_NOT_PROJECTED`],
///    which counts it.
/// 9. **Bold and italic where a run's font declares them** (decision #38,
///    `TextRunAttributes::bold` and `italic`): `**…**`, `*…*`, `***…***`, one span over the runs
///    that share a style, closed before the spaces this exporter writes and at every block
///    boundary, and never inside a heading or a table cell. The markers are `syntax`. **A run set
///    as a superscript or a subscript** (`TextRunAttributes::script`) is written inside them as
///    `<sup>…</sup>` or `<sub>…</sub>`, under the same rules — Markdown has no syntax of its own
///    for either, and both survive every Markdown renderer as inline HTML. A mark — a run of
///    punctuation alone, in no style of its own — set right after a bold run is written inside
///    its span, unless a letter or a digit follows it directly (decision #83).
/// 10. **A run painted over a copy of itself is written once** (decision #110,
///     [`overprinted_runs`]), and the copy left out is counted in `OVERPRINTED_RUN_DROPPED`. The
///     representation keeps every copy.
///
/// # Where the tables go
///
/// At the position of the **first run in reading order that any of the table's cells claims** —
/// not at the end of the document, and never interleaved with the cell text as paragraphs. A
/// table whose cells enclose no run at all has no position in reading order, so it is emitted
/// after the text, in document order; it contributes syntax and nothing else.
///
/// # Errors
///
/// [`EngineError::Malformed`] if the map this builds does not tile its own output, which would be
/// a defect in this function rather than in its input — checked anyway, because law 2 is the one
/// thing a consumer cannot verify for itself without the source document.
pub fn to_markdown(
    repr: &DocumentRepresentation,
    parser_version: &str,
    profile_sha256: &Sha256Hex,
    markdown_rule: &str,
) -> Result<MarkdownArtifact, EngineError> {
    to_markdown_with(
        repr,
        parser_version,
        profile_sha256,
        markdown_rule,
        ProjectionOptions::default(),
    )
}

/// [`to_markdown`], leaving out what `options` asks to, counted (decision #134). Rule 1 stands
/// for a caller who does not ask: page furniture goes only on request, and the census says how
/// much went.
///
/// A record holding a drafting model's replies (its `assist` key) is projected with the model's
/// blocks placed and labelled by [`crate::proposed`]'s rule, and the artifact's
/// [`MarkdownArtifact::proposed`] census says what was written and left out (decision #147).
///
/// # Errors
///
/// As [`to_markdown`].
pub fn to_markdown_with(
    repr: &DocumentRepresentation,
    parser_version: &str,
    profile_sha256: &Sha256Hex,
    markdown_rule: &str,
    options: ProjectionOptions,
) -> Result<MarkdownArtifact, EngineError> {
    let plan = crate::proposed::Plan::of(repr, options)?;
    markdown_of(
        repr,
        parser_version,
        profile_sha256,
        markdown_rule,
        options,
        plan.as_ref(),
    )
}

/// Write the groups of a drafting model's blocks pending at this block boundary (decision #147),
/// each a block of its own.
fn proposals(
    e: &mut Emit,
    last: &mut Option<Block>,
    cursor: &mut Option<crate::proposed::Cursor<'_, '_>>,
) {
    let Some(cursor) = cursor else {
        return;
    };
    for group in cursor.take() {
        separate(e, last, Block::Standalone);
        cursor.markdown(e, group);
    }
}

/// [`to_markdown_with`], with a drafting model's blocks placed as `plan` says, or none.
pub(crate) fn markdown_of(
    repr: &DocumentRepresentation,
    parser_version: &str,
    profile_sha256: &Sha256Hex,
    markdown_rule: &str,
    options: ProjectionOptions,
    plan: Option<&crate::proposed::Plan<'_>>,
) -> Result<MarkdownArtifact, EngineError> {
    let payload = repr.payload();

    let mut e = emitter(&payload.nodes, Markup::Markdown, options.unstyled);
    e.with_drawn_boxes(&payload.pages);
    let mut buckets: std::collections::BTreeMap<&'static str, (usize, usize)> =
        std::collections::BTreeMap::new();
    let mut erasures: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut in_representation = 0usize;

    // Decision #136: a Word header's or footer's runs, on request, before the tables are planned,
    // so a table they make up goes with them.
    let office = if options.drop_furniture {
        office_furniture(payload)
    } else {
        Default::default()
    };
    // Decision #147: a page a drafting model's reading replaces goes as furniture left out goes,
    // its tables with it.
    let replaced = plan.map(|p| &p.replaced);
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
    // Decision #139: flagged runs leave their cells, so no table writes them.
    let flagged = if options.drop_flagged {
        flagged_runs(repr)
    } else {
        Default::default()
    };
    // Default-on, unlike `flagged`: text with no part of it on its page is text the page does not
    // say, whoever asks. `keep_off_page` reads the file as drawn instead.
    let off_page = if options.keep_off_page {
        Default::default()
    } else {
        off_page_runs(repr)
    };
    leave_cells(&mut plans, &flagged);
    // And off-page runs, for the same reason: a cell still holding one would emit it
    // while the skip below counts it dropped, and coverage would charge the document
    // twice for one character -- which validation refuses.
    leave_cells(&mut plans, &off_page);
    // Which table, if any, owns each run. A run in this map is emitted **inside** its table and
    // nowhere else; that is decision 1 of v1.1-S2, and it is the difference between a projection
    // that moves characters and one that duplicates them.
    let mut owner: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (t, plan) in plans.iter().enumerate() {
        for slot in &plan.slots {
            for node in slot {
                owner.insert(node.id.as_str(), t);
            }
        }
    }

    let mut emitted_tables = vec![false; plans.len()];
    let mut last: Option<Block> = None;
    // The list item currently open: the previous run's place in it, its own `/Lbl` or not.
    let mut open_item: Option<ListRole> = None;
    // Decision #136 (review): the `<w:ilvl>` each depth of the open DOCX list was set at.
    let mut docx_levels: Vec<usize> = Vec::new();
    // Set when the previous node's hyphen join already emitted this one's text, as the tail of a
    // joined word. Its characters still count toward `in_representation` — they are in the record
    // whether or not this pass reaches them separately — so the flag is read after that.
    let mut joined_tail = false;

    // v2.2-S1. The marked-content group currently open, the run that last emitted into it, and
    // whether a whitespace-only run was skipped since — `pending_space`, which exists because the
    // empty-text `continue` below drops those runs before any join state could see them. That
    // omission is how an earlier draft of this rule produced `backupwithholding` on `irs-fw9`:
    // the space between the two words IS a run, of its own, and it is skipped.
    let mut open_group: Option<GroupKey> = None;
    let mut open_prev: Option<&crate::Node> = None;
    // Decision #98: where the open block's last run stands in `payload.nodes`, for its measured
    // box — set where a block opens and where a run joins it at the ink. A block a gap join
    // extends holds a space, and is no section number standing alone, so the join leaves it.
    let mut open_at: Option<usize> = None;
    // Decision #126: whether the open block was opened as a heading, which keeps its lines on one.
    let mut open_heading = false;
    let mut pending_space = false;
    // Decision #65: the open block's text, which [`heading_number_continues`] reads for a section
    // number standing alone.
    let mut block_text = String::new();

    // v2.2-S5. The undeclared fallback. `open_line` is the line the open block was drawn on and
    // `line_ink` is how far along it the ink has reached — the run that last extended it, the x
    // that run's ink ends at, and that font's reference glyph width. One pre-pass measures the
    // document's own fonts, because `advance` alone cannot be trusted to be an ink width; see
    // `ink_reach`.
    let pitch = pitch_reference(&payload.nodes);
    let stretches = read_stretches(&payload.nodes, &pitch);
    let wrapped = wrapped_labels(repr);
    // Off-page runs join `flagged` here for the reason `overprinted_runs` already gives about
    // flagged text: a run this projection leaves out is no painting, so it cannot be a copy's
    // ORIGINAL either -- otherwise the copy a reader *can* see goes with it, and both are gone.
    let no_painting: std::collections::BTreeSet<&str> = flagged.union(&off_page).copied().collect();
    let overprinted = overprinted_runs(&payload.nodes, &owner, &no_painting, &pitch);
    let mut furniture = if options.drop_furniture {
        let mut furniture = repeated_furniture(repr, &owner);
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
    // Decision #199: a page read from its drawing writes its recognized runs, and its extracted
    // runs, which the record keeps, go as a swapped page's do.
    let read_instead = repr.runs_read_instead();
    furniture.extend(&read_instead);
    let mut cursor = plan.map(crate::proposed::Plan::cursor);
    // Decision #138: the runs that open a list item on request, and the unit of the one open.
    let items = if options.infer_lists {
        marker_items(repr)
    } else {
        Default::default()
    };
    let mut item_unit: Option<(&crate::NodeId, u32)> = None;
    let mut open_line: Option<LineKey> = None;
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

        // Decision #134: furniture left out on request goes as a node of a dropped kind goes.
        let dropped = dropped_code(node.kind).or_else(|| {
            let id = node.id.as_str();
            furniture.contains(id).then_some(if repeated.contains(id) {
                REPEATED_TABLE_HEADER_NOT_PROJECTED
            } else if replaced.is_some_and(|r| r.contains(id)) {
                crate::proposed::REPLACED_BY_PROPOSED_PAGE
            } else if read_instead.contains(id) {
                REPLACED_BY_RECOGNIZED_PAGE
            } else {
                PAGE_FURNITURE_NOT_PROJECTED
            })
        });
        if let Some(code) = dropped {
            let b = buckets.entry(code).or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            // v2.2-S1. A node of another kind between two runs ends the block: whatever the
            // producer marked, this projection put something else between them.
            open_group = None;
            open_prev = None;
            pending_space = false;
            open_line = None;
            line_ink = None;
            // Decision #134: and the list item, and the separator, as the furniture's own block
            // ended them, so the blocks either side are the default's with that block cut out.
            if code == PAGE_FURNITURE_NOT_PROJECTED
                || code == crate::proposed::REPLACED_BY_PROPOSED_PAGE
                || code == REPLACED_BY_RECOGNIZED_PAGE
            {
                open_item = None;
                if last.is_some() {
                    last = Some(Block::Standalone);
                }
            }
            continue;
        }

        // Decision #139: flagged text left out on request, as though the page had not drawn it.
        // The open block stands, as it does for a copy left out below.
        if flagged.contains(node.id.as_str()) {
            let b = buckets.entry(FLAGGED_TEXT_NOT_PROJECTED).or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // Text the document drew outside every page box goes, as though the page had not drawn
        // it — the open block stands, for #139's reason. D4-S5 keeps the run in the record
        // because the file does draw it; this projection answers what the PAGE says, and no
        // reader of the page sees a box that is not on it. A page extracted from a wider
        // original carries its neighbour's column this way, and projecting it reads as the
        // document saying something it never shows.
        if off_page.contains(node.id.as_str()) {
            let b = buckets.entry(OFF_PAGE_TEXT_NOT_PROJECTED).or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // Decision #110. The open block stands: what follows goes on from the copy kept.
        if overprinted.contains(node.id.as_str()) {
            let b = buckets.entry(OVERPRINTED_RUN_DROPPED).or_insert((0, 0));
            b.0 += node.text.chars().count();
            b.1 += 1;
            continue;
        }

        // **The run survived every drop above, so it is the one the NEXT run abuts against.**
        // This used to ask `payload.nodes[i - 1]` — the previous run in the RECORD, dropped or
        // not — so a run this projection left out still decided the separator for the run after
        // it, and two fragments of one word came out as `M ission` (CodeRabbit on PR #89). The
        // census cannot catch that: the space it adds is `syntax`, so coverage balances either
        // way. `emit_table` has always tracked its own `prev` for the same comparison.
        let prev_kept = last_kept;
        last_kept = Some(node);

        // A cell's run. The table is emitted the first time one of its runs comes up in reading
        // order, and every later run of the same table is already inside it.
        if let Some(&t) = owner.get(node.id.as_str()) {
            if !emitted_tables[t] {
                emitted_tables[t] = true;
                proposals(&mut e, &mut last, &mut cursor);
                separate(&mut e, &mut last, Block::Standalone);
                emit_table(&mut e, &plans[t], &pitch, &stretches);
                open_item = None;
            }
            // v2.2-S1. A table's runs are consumed by `emit_table`, so the block around them is
            // over whether or not this run opened it. Not resetting here is how a naive join
            // destroys every GFM table it touches — measured at TEDS 0.104 -> 0.000 when an
            // earlier draft of this rule was tried outside the projection.
            open_group = None;
            open_prev = None;
            pending_space = false;
            open_line = None;
            line_ink = None;
            continue;
        }

        let text = projected_text(&payload.nodes, i);
        if text.is_empty() {
            // Whitespace-only runs exist (a `Tj` of spaces is a real operator). They contribute no
            // Markdown, and they contribute no dropped characters either: `normalize` removed
            // whitespace, and whitespace is not content this projection claims to have lost.
            //
            // v2.2-S1: they DO contribute the knowledge that the page drew a space here, which the
            // join rule below needs and which dropping them silently destroyed. The group is not
            // closed — a space inside a marked-content sequence does not end it.
            if !node.text.is_empty() {
                pending_space = true;
                // v2.2-S5. A drawn space is ink on the line even though it projects to nothing,
                // so the reach moves past it rather than the line being abandoned. Without this
                // the fallback breaks at every space the page drew as its own run.
                match (open_line, line_ink) {
                    (Some(line), Some((ink, end, reference)))
                        if same_line(line, node, reference)
                            && ink_sequenced(ink, end, reference, node) =>
                    {
                        line_ink = ink_reach(node, &pitch).map(|(e, r)| (node, e, r));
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
            // Decision #136: a DOCX list paragraph's next run goes on in its item, with what the
            // paragraph holds between, as `paragraph_seam` joins any paragraph's runs.
            let seam = open_item
                .and(open_prev)
                .and_then(|prev| paragraph_seam(&payload.nodes, i, prev));
            let role = docx_item(node, role, open_item, &mut docx_levels, seam.is_some());
            if let Some(seam) = seam {
                e.syntax(seam);
                *erasures.entry(BLOCK_ELEMENT_RUN_JOINS).or_insert(0) += 1;
            } else if docx_paragraph(node).is_none() && role.continues(open_item) {
                // A second run inside an item the tree did not itself close. Joined here, and
                // counted where `ListRole::join_code` says.
                if let Some(code) = open_item.and_then(|open| role.join_code(open)) {
                    *erasures.entry(code).or_insert(0) += 1;
                }
                // `-v12`: no space between two fragments of one word, as in a table cell.
                // Same page first. `cell_runs_abut`'s geometric clauses compare page-RELATIVE
                // origins and never ask which page, so two runs whose coordinates line up either
                // side of a boundary join as one word — a hazard that PREDATES the predecessor
                // change above: with nothing dropped between them `i - 1` is already the last
                // run of the page before. The LOCATOR's page is asked because the origins
                // guarded are stated in its frame; `represent.rs` fills it and `parent` from the
                // same page, so on any record this engine wrote the two notions agree and the
                // choice is unobservable. Where a format has no pages both sides are `None`, the
                // pair passes here, and `cell_runs_abut`'s own `(Some, Some)` destructure and
                // its DOCX/PPTX paragraph test refuse it instead — so no format loses the guard.
                // Guarded here rather than inside `cell_runs_abut` only because its other
                // callers restart their predecessor per table slot and so cannot hand it one
                // from another page (CodeRabbit on PR #89).
                let abuts = prev_kept
                    .filter(|prev| {
                        prev.native_locator.run_locator().map(|l| l.page)
                            == node.native_locator.run_locator().map(|l| l.page)
                    })
                    .is_some_and(|prev| cell_runs_abut(prev, node, &pitch, &stretches));
                if !abuts {
                    e.syntax(" ");
                }
            } else {
                proposals(&mut e, &mut last, &mut cursor);
                separate(&mut e, &mut last, Block::ListItem(role.depth));
                // Two spaces per level, which is what GFM reads as a sub-list. `syntax`, like
                // the marker: the document drew an indent in *coordinates*, not in spaces.
                for _ in 0..role.depth {
                    e.syntax("  ");
                }
                // **Always `- `, never `1. `.** The representation carries no `/ListNumbering`,
                // and choosing an ordered marker without one would be this exporter deciding the
                // document meant a numbered list. Where the document DID draw its own number, it
                // drew it as an `/Lbl` — which is source text, emitted right here, so the item
                // reads `- 1. First`. A doubled marker is ugly; deleting the document's own
                // characters to make it pretty is the erasure A14 is about.
                e.syntax("- ");
            }
            e.source(&text, node.id.as_str());
            open_item = Some(role);
            last = Some(Block::ListItem(role.depth));
            // The list path has its own join and its own census code; a prose block never
            // continues into or out of one. Decision #136: a DOCX run is kept as the item's last,
            // for its paragraph's next run; `paragraph_seam` joins nothing outside its paragraph.
            open_group = None;
            open_prev = docx_paragraph(node).is_some().then_some(node);
            pending_space = false;
            open_line = None;
            line_ink = None;
            continue;
        }

        open_item = None;

        // v2.2-S1. **Join into the open block, or start a new one.** Before this, every run became
        // its own block: `nist-sp-800-207` projected as 68 112 blocks averaging two characters, and
        // "NIST Special Publication 800-207" arrived as forty of them.
        //
        // Four clauses, in order, and **the default is to break**. That posture is
        // `on_different_lines`' own, quoted because it decides this rule too: *"A missed join reads
        // as two words, which is what the page drew; a wrong join invents one."* A rule that joined
        // by default and looked for a reason to insert a space would fabricate a word wherever the
        // page drew its space by positioning rather than by a glyph — 467 word boundaries on
        // `nist-sp-800-171r3` alone, and the `SynthesisReason::TjGap` that might have covered them
        // fires **zero** times on four of the five gate documents.
        // v2.2-S5. Computed here rather than below so it keeps **first refusal** over the
        // undeclared join: a run that is the head of a word the page broke across a line opens a
        // block, so `hyphen_tail` can close the word up. Joining it into the block above instead
        // would strand the tail and re-open `nonescr` from the other side.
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
        let key = group_key(node);
        // Decision #160: a line's last hyphen drawn as a run of its own goes onto its line's
        // block, and the word it broke closes up there. The block goes on from the tail as the
        // block the tail would have opened went on: in its sequence, along its line.
        if let Some((tail, joined)) = lone_hyphen_tail(
            open_prev.filter(|_| !open_heading && matches!(last, Some(Block::Standalone))),
            &block_text,
            node,
            &text,
            next,
            &owner,
            pending_space,
            &stretches,
            &pitch,
        ) {
            e.joined_source(&joined, node.id.as_str(), tail.id.as_str());
            block_text.push_str(&joined);
            let b = buckets.entry(HYPHENATION_REJOIN_DROPPED).or_insert((0, 0));
            b.0 += 1;
            b.1 += 1;
            open_group = group_key(tail);
            open_prev = Some(tail);
            open_at = Some(i + 1);
            line_ink = ink_reach(tail, &pitch).map(|(x, r)| (tail, x, r));
            open_line = line_ink.and(line_key(tail));
            joined_tail = true;
            continue;
        }
        let mut across: Option<SequenceJoin> = None;
        let joining = match (open_group, key, open_prev) {
            (Some(open), Some(k), Some(prev)) if open == k => {
                // 1. The page drew a space — in either run's own bytes, or as a run of its own.
                let drew_space = pending_space
                    || prev.reading_text().ends_with(char::is_whitespace)
                    || node.reading_text().starts_with(char::is_whitespace);
                // 2. A line break inside one marked-content sequence. Rendering it as a space
                //    invents no word; welding across it would. `hyphen_tail` has already had first
                //    refusal, so a word the line break split is closed up instead. Same outcome as
                //    clause 1 and a different reason, which is why they are named separately here
                //    rather than written as two arms.
                let broke_a_line = on_different_lines(prev, node);
                if drew_space || broke_a_line {
                    Some(true)
                } else if read_together(&stretches, prev, node)
                    .unwrap_or_else(|| ink_contiguous(prev, node, &pitch))
                {
                    // 3. Same baseline, no gap the page drew: two fragments of one word.
                    Some(false)
                } else {
                    // 4. A visible gap with no whitespace anywhere, or no advance to judge with.
                    None
                }
            }
            // Decision #84. Another marked-content sequence: the next run of one block element, or a
            // child of one kind of element drawn next along the line — see `sequence_join`. The
            // second is geometry's licence, as an untagged run's is, so `hyphen_tail` keeps first
            // refusal over it.
            (Some(open), Some(k), Some(prev)) => {
                let between = Between {
                    space: pending_space
                        || prev.reading_text().ends_with(char::is_whitespace)
                        || node.reading_text().starts_with(char::is_whitespace),
                    contiguous: read_together(&stretches, prev, node)
                        .unwrap_or_else(|| ink_contiguous(prev, node, &pitch)),
                };
                across = sequence_join(open, k, prev, node, between, line_ink, &pitch)
                    .or_else(|| {
                        // Decision #85: a tagged bold line its column wrapped, or that reads on.
                        (wrapped.contains(node.id.as_str()) && on_different_lines(prev, node))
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
            // v2.2-S5. **Neither run carries a declaration**, so geometry is the whole licence
            // and every clause a declaration licensed is gone. `LineKey` equality holds the join
            // to one page, one region, one stream and one baseline; `ink_sequenced` holds it to
            // ink the page drew next along that line, with the reach capped by the document's own
            // measure of the font. Where v2.2-S1 could join across a line break because the
            // producer said the two runs were one sequence, here nothing said so — and welding
            // across a baseline with no declaration is exactly the disaster `group_key`'s
            // "absence is never a group" was written against.
            // Decision #54: two runs of a line read right to left join where they lie in one
            // stretch of the ink the page drew, with the space it drew between them.
            (None, None, Some(prev)) => match read_together(&stretches, prev, node) {
                Some(together) => (together && ht.is_none()).then(|| {
                    pending_space
                        || prev.reading_text().ends_with(char::is_whitespace)
                        || node.reading_text().starts_with(char::is_whitespace)
                }),
                None => match (open_line, line_ink) {
                    (Some(line), Some((ink, end, reference)))
                        if ht.is_none()
                            && same_line(line, node, reference)
                            && ink_sequenced(ink, end, reference, node) =>
                    {
                        Some(
                            pending_space
                                || ink.text.ends_with(char::is_whitespace)
                                || node.text.starts_with(char::is_whitespace),
                        )
                    }
                    _ => None,
                },
            },
            _ => None,
        };

        // Decision #38. A heading's next line, set in its layout unit, continues the heading line
        // with one space for the line break. `hyphen_tail` never closes a word up in a heading,
        // so there is no broken word to rejoin here.
        // Decision #65. A label's next line, set in its unit, continues the label's block on a line
        // of its own; a heading's section number takes the title it opens across the gap between
        // them. Both, like the unit join, only where nothing declared a group. Decision #68: runs
        // of one unit on one line take the gap between them as one space, where a page placed its
        // words by moving its pen and the ink joins above break at every word.
        // Decision #130: the next run of one DOCX paragraph, with what the paragraph holds between.
        // Decision #141: and across sequences no tree cites, between two heading runs.
        let sequenced = (key.is_some() || open_group.is_some())
            && !open_prev.is_some_and(|prev| unbound_heading_pair(prev, node));
        let continues = if joining.is_some() || sequenced {
            None
        } else if let Some(seam) =
            open_prev.and_then(|prev| paragraph_seam(&payload.nodes, i, prev))
        {
            Some((seam, BLOCK_ELEMENT_RUN_JOINS))
        } else if open_prev.is_some_and(|prev| unit_continues(prev, node, &wrapped)) {
            Some((" ", LAYOUT_UNIT_LINE_JOINS))
        } else if let Some(space) = open_prev.and_then(|prev| script_continues(prev, node, &pitch))
        {
            // Decision #131: a mark stays on its line.
            let separator = if space || pending_space { " " } else { "" };
            Some((separator, LAYOUT_UNIT_LINE_JOINS))
        } else if open_prev
            .is_some_and(|prev| label_line_continues(prev, node) || body_line_continues(prev, node))
        {
            Some(("\n", LAYOUT_UNIT_LINE_JOINS))
        } else if ht.is_none()
            && open_prev.is_some_and(|prev| {
                let prev_box = open_at.and_then(|k| measured_box(repr, k));
                heading_number_continues(prev, node, &block_text, prev_box)
            })
        {
            Some((" ", HEADING_NUMBER_JOINS))
        } else if ht.is_none()
            && open_prev.is_some_and(|prev| unit_gap_continues(prev, node, &pitch))
        {
            Some((" ", LAYOUT_UNIT_GAP_JOINS))
        } else {
            None
        };
        // Decision #138: an inferred item holds the rest of its unit, in whatever sequence.
        let continues = continues.or_else(|| {
            let space = pending_space
                || open_prev.is_some_and(|p| p.reading_text().ends_with(char::is_whitespace))
                || node.reading_text().starts_with(char::is_whitespace);
            joining
                .is_none()
                .then(|| open_prev.and_then(|p| item_continues(item_unit, p, node, space, &pitch)))
                .flatten()
        });
        if let Some((separator, code)) = continues {
            e.syntax(separator);
            block_text.push_str(separator);
            *erasures.entry(code).or_insert(0) += 1;
            pending_space = false;
            // Every other join here holds no sequence; an item's goes on in the run's.
            open_group = key;
            // Decision #109: a word its line broke closes up inside the block, and the block goes
            // on from the tail.
            if let Some((tail, joined)) =
                ht.filter(|_| open_prev.is_some_and(|prev| body_line_continues(prev, node)))
            {
                e.joined_source(&joined, node.id.as_str(), tail.id.as_str());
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
            e.source(&text, node.id.as_str());
            block_text.push_str(&text);
            open_prev = Some(node);
            open_line = line_key(node);
            line_ink = ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
            if line_ink.is_none() {
                open_line = None;
            }
            continue;
        }

        match joining {
            Some(space) => {
                // Decision #84: a join across sequences is licensed by the element or the line,
                // never by one sequence, and the block goes on in the new one.
                let declared = key.is_some() && across.is_none();
                if across.is_some() {
                    open_group = key;
                }
                // Decision #126: onto its element's next line, on a line of its own.
                let separator = match (across, open_prev) {
                    (Some(SequenceJoin::ElementNextLine), Some(prev)) => {
                        element_next_line(prev, &payload.nodes, i, &text, open_heading, &wrapped)
                    }
                    _ => " ",
                };
                if space {
                    // `syntax`, not source: the document drew a space somewhere, and this is this
                    // exporter's single normalized rendering of it. `html.rs`'s cell join settled
                    // the same question the same way.
                    e.syntax(separator);
                    e.source(&text, node.id.as_str());
                } else if declared {
                    e.source_continuing(&text, node.id.as_str());
                } else {
                    // v2.2-S5. `source`, never `source_continuing`. That method's licence is that
                    // "the contiguity is the document's"; under a geometric join it is this
                    // engine's, so the exception does not apply and the seam stays addressable —
                    // two abutting `source` segments naming different nodes.
                    e.source(&text, node.id.as_str());
                }
                if space {
                    block_text.push_str(separator);
                }
                block_text.push_str(&text);
                let code = if matches!(
                    across,
                    Some(SequenceJoin::ElementLine { .. } | SequenceJoin::ElementNextLine)
                ) {
                    BLOCK_ELEMENT_RUN_JOINS
                } else if across == Some(SequenceJoin::Wrapped) {
                    LAYOUT_UNIT_LINE_JOINS
                } else if declared {
                    MCID_RUN_JOINS
                } else if space {
                    BASELINE_RUN_JOINS_SPACED
                } else {
                    BASELINE_RUN_JOINS_ABUTTED
                };
                *erasures.entry(code).or_insert(0) += 1;
                pending_space = false;
                open_prev = Some(node);
                open_at = Some(i);
                line_ink = ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
                if line_ink.is_none() {
                    open_line = None;
                } else if key.is_some() && moved_line(open_line, line_ink, node) {
                    // Decision #84: a declared join onto a later line takes the open line with it,
                    // so a space the page drew there, and the next sequence, are read on it.
                    open_line = line_key(node);
                }
                continue;
            }
            None => {
                // Decision #138: a unit opening with a marker opens an item, no deeper than one
                // under the item open before it.
                let item = items.get(node.id.as_str()).map(|&depth| match last {
                    Some(Block::ListItem(open)) => depth.min(open + 1),
                    _ => 0,
                });
                proposals(&mut e, &mut last, &mut cursor);
                separate(
                    &mut e,
                    &mut last,
                    item.map_or(Block::Standalone, Block::ListItem),
                );
                item_unit = item.and_then(|_| unit_of(node));
                if let Some(depth) = item {
                    for _ in 0..depth {
                        e.syntax("  ");
                    }
                    e.syntax("- ");
                    *erasures
                        .entry(LIST_ITEMS_INFERRED_FROM_MARKERS)
                        .or_insert(0) += 1;
                }
                block_text.clear();
                block_text.push_str(&text);
                open_group = key;
                open_prev = Some(node);
                open_at = Some(i);
                pending_space = false;
                open_line = line_key(node);
                line_ink = ink_reach(node, &pitch).map(|(x, r)| (node, x, r));
                if line_ink.is_none() {
                    open_line = None;
                }
            }
        }

        // The heading marker, when the tree said so. Also `syntax`: `## ` is this exporter's
        // rendering of a role, not bytes the page drew. Emitted at block open only — a run joined
        // into an open block never re-emits it, which is why the `continue` above is above this.
        let level = heading_level(node);
        open_heading = level.is_some();
        if let Some(level) = level {
            e.syntax(&"#".repeat(level as usize));
            e.syntax(" ");
            e.heading();
        } else if let Some(code) = odf_heading_erasure(node) {
            // A block the document called a heading, coming out as body text. Counted here rather
            // than beside the predicate, for the reason the marker is emitted here: this is block
            // open, and a run joined into an open block must not count a second time.
            *erasures.entry(code).or_insert(0) += 1;
        }

        // A word the page broke across a line, closed up here and nowhere else. The two halves
        // become one `source` segment naming both runs, no separator goes between them, and the
        // hyphen that is no longer in the string is counted — see `HYPHENATION_REJOIN_DROPPED`.
        if let Some((tail, joined)) = ht {
            block_text.clear();
            block_text.push_str(&joined);
            e.joined_source(&joined, node.id.as_str(), tail.id.as_str());
            let b = buckets.entry(HYPHENATION_REJOIN_DROPPED).or_insert((0, 0));
            b.0 += 1;
            b.1 += 1;
            // v2.2-S5. The block now holds text from two baselines, so the reach measured for
            // this run no longer describes where its ink ends. Nothing may join onto it by
            // geometry. Decision #109: the next line of its unit goes on from the tail.
            open_line = None;
            line_ink = None;
            joined_tail = true;
            if key.is_none() {
                open_prev = Some(tail);
            }
            continue;
        }

        e.source(&text, node.id.as_str());
    }

    // Decision #147: what a drafting model proposed after the last node, or for a page after it.
    if let Some(cursor) = &mut cursor {
        cursor.end();
    }
    proposals(&mut e, &mut last, &mut cursor);

    // A table whose cells enclose no run has no first run to sit behind, so it has no position in
    // reading order at all. Emitting it here is the one place the grid is not where the document
    // put it, and it is the only honest option left: the alternative is to drop a grid the
    // document drew because nobody wrote in it.
    for (t, plan) in plans.iter().enumerate() {
        if plan.projected && !emitted_tables[t] {
            separate(&mut e, &mut last, Block::Standalone);
            emit_table(&mut e, plan, &pitch, &stretches);
        }
    }

    // Trailing newline, so the string is a well-formed text file. `syntax`, like every other byte
    // this exporter chose.
    if !e.markdown.is_empty() {
        e.syntax("\n");
    }

    e.finish();
    // Decision #158.
    if e.unwritten_runs() > 0 {
        erasures.insert(INLINE_STYLES_NOT_WRITTEN, e.unwritten_runs());
    }
    // Decision #168.
    if e.boxes_written() > 0 {
        erasures.insert(DRAWN_BOXES_WRITTEN, e.boxes_written());
    }
    // Decision #206. With the option on no flagged run is written, so there is nothing to count.
    if !options.drop_flagged {
        let written = flagged_written(repr, &e.segments);
        if written > 0 {
            erasures.insert(FLAGGED_RUNS_WRITTEN, written);
        }
    }
    let emitted_chars = e.emitted_chars;
    let anchor_map = AnchorMap::new(e.segments, &e.markdown)?;
    let markdown = e.markdown;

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

    let artifact = MarkdownArtifact {
        identity: ArtifactIdentity {
            artifact_type: MARKDOWN_ARTIFACT_TYPE.to_string(),
            schema_version: MARKDOWN_SCHEMA_VERSION.to_string(),
            parser_version: parser_version.to_string(),
            profile_sha256: profile_sha256.clone(),
        },
        source_sha256: payload.source.sha256.clone(),
        representation_sha256: repr.fingerprint().clone(),
        markdown_rule: markdown_rule.to_string(),
        markdown,
        anchor_map,
        coverage,
        source_losses: payload.assurance.source_losses(),
        proposed: cursor.map(crate::proposed::Cursor::finish),
    };
    artifact.validate()?;
    Ok(artifact)
}

/// Close the character census, for **either** projection (v1.1-S4).
///
/// # Why this is one function and not two
///
/// `ethos.html.v1` accounts for exactly the same characters as `ethos.markdown.v1` — the same
/// nodes are dropped for the same reasons, the same whitespace is collapsed by the same rule, and
/// the same hyphen is removed by the same predicate. Two copies of this arithmetic would be two
/// places for law 4 to stop holding, and only one of them would have a failing test.
///
/// The whitespace bucket is computed here rather than accumulated by the caller because it is a
/// *residue*: `emitted` counts NORMALIZED characters and normalization can only shrink a string,
/// so measuring `in_representation` over the same normalization would balance the census by moving
/// the goal posts — a run drawn as `Hello   world` would report 11 characters in a representation
/// that holds 13, and the two missing ones would be invisible. The denominator is the RAW text of
/// every node, and the difference gets its own named class.
///
/// `erasures` is **not** the same set on both artifacts, and the caller decides which it passes.
/// The test is whether that projection commits the erasure: HTML drops `gfm-row-zero-separator-v1`
/// (it asserts no header the record or the table's spans do not state) and recomputes
/// `gfm-span-slots-unrepresentable-v1` from what its grid could not hold, while keeping every code
/// that describes a fault in the **record** rather than a limit of GFM. See `crate::html`'s module
/// documentation for the table. Copying a code onto an artifact that does not commit the erasure
/// would disclose nothing; dropping one it does commit would be worse.
///
/// `left_out` names the runs an option left out whole (decision #134), which are counted in their
/// own bucket as a node of a dropped kind is, and so, like one, nowhere else.
pub(crate) fn census(
    payload: &crate::representation::RepresentationPayload,
    left_out: &std::collections::BTreeSet<&str>,
    in_representation: usize,
    emitted_chars: usize,
    mut buckets: std::collections::BTreeMap<&'static str, (usize, usize)>,
    erasures: std::collections::BTreeMap<&'static str, usize>,
) -> Coverage {
    // **Saturating, not wrapping, and the difference matters.** This is a residue: whatever the
    // representation offered that neither reached a `source` segment nor landed in a named bucket.
    // A plain `usize` subtraction underflows if the two projections ever double-count a character
    // — panicking in debug, and in release producing a bucket of 18 446 744 073 709 551 578 that
    // `Coverage::balances()` accepts, because both sides wrap by the same amount. That is the one
    // failure mode law 4 cannot afford: a census that is wrong AND self-consistent.
    //
    // Reachable today only from a hand-authored record — a table cell may name any declared node,
    // including an annotation, and such a node is charged to its dropped bucket AND emitted inside
    // the table. `ethos-parser extract` never writes one, but `ethos-parser markdown` and `ethos-parser html` accept
    // any correctly-fingerprinted representation, so the arithmetic fails closed instead.
    //
    // U+0000 first, so the residue below is whitespace alone. No writer emits it (`writable`), and
    // every projected run's text is written once, so the record says how many were removed.
    let projected =
        |n: &&crate::Node| dropped_code(n.kind).is_none() && !left_out.contains(n.id.as_str());
    let (nulls, nodes) = payload
        .nodes
        .iter()
        .filter(projected)
        .map(|n| n.text.matches('\0').count())
        .filter(|&count| count > 0)
        .fold((0, 0), |(chars, nodes), count| (chars + count, nodes + 1));
    if nulls > 0 {
        buckets.insert(NULL_CHARACTERS_NOT_PROJECTED, (nulls, nodes));
    }
    let accounted = emitted_chars + buckets.values().map(|(chars, _)| *chars).sum::<usize>();
    let collapsed: usize = in_representation.saturating_sub(accounted);
    if collapsed > 0 {
        let nodes = payload
            .nodes
            .iter()
            .filter(|n| projected(n) && normalize_shortens(&n.text))
            .count();
        buckets.insert("whitespace-collapsed-v1", (collapsed, nodes));
    }

    let dropped: Vec<DroppedBucket> = buckets
        .into_iter()
        .map(|(code, (chars, nodes))| DroppedBucket {
            code: code.to_string(),
            chars,
            nodes,
        })
        .collect();
    let dropped_chars = dropped.iter().map(|b| b.chars).sum();

    Coverage {
        source_chars_in_representation: in_representation,
        source_chars_emitted: emitted_chars,
        source_chars_dropped: dropped_chars,
        dropped,
        // Only non-zero classes appear, the same way a dropped bucket does: a list of codes all
        // reading `0` is the disclosure-shaped noise a reader learns to skip, and the codes are
        // documented at their constants whether or not this document tripped them.
        structural_erasures: erasures
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(code, count)| StructuralErasure {
                code: code.to_string(),
                count,
            })
            .collect(),
    }
}

// -------------------------------------------------------------------------------------------
// Tables
// -------------------------------------------------------------------------------------------

/// How one table will be laid out as GFM, decided before a byte is written.
pub(crate) struct TablePlan<'a> {
    /// Whether this table becomes a grid at all.
    pub(crate) projected: bool,
    /// The declared grid, row-major, `rows × columns` entries. Each is the ordered list of runs
    /// whose text belongs in that slot — empty for a slot a merge covers, for a hole, and for an
    /// origin cell that enclosed no run.
    pub(crate) slots: Vec<Vec<&'a crate::Node>>,
    /// What each slot **is**, row-major and the same length as [`Self::slots`] (v1.1-S4).
    ///
    /// GFM never needed this: it expands every merge, so a covered slot and an empty one both come
    /// out as an empty cell and telling them apart changes nothing. **HTML does need it**, because
    /// `<td rowspan>` carries the merge — the origin cell has to know its own span, and the slots
    /// it covers must produce no `<td>` at all rather than an empty one.
    pub(crate) roles: Vec<SlotRole>,
    /// Whether the cell originating in each slot is one the record flags a header (decision
    /// #167), row-major and the same length as [`Self::roles`]; false on a slot no cell
    /// originates in (decision #169).
    pub(crate) headers: Vec<bool>,
    /// Slots a declared merge asked for and this grid could not give it (v1.1-S4).
    ///
    /// Zero on every well-formed table. Non-zero when a span ran off the grid edge or collided
    /// with another cell's origin — see the resolution pass in [`plan_tables`]. A projection that
    /// carries merges declares this as [`GFM_SPAN_SLOTS_UNREPRESENTABLE`], because a merge the
    /// record asked for and the output does not show is exactly what that code counts.
    pub(crate) spans_clamped: usize,
    pub(crate) rows: usize,
    pub(crate) columns: usize,
    /// The worksheet name the table's cells are addressed under, written as a heading over it
    /// (decision #135). `None` for every table whose cells are not workbook cells.
    pub(crate) caption: Option<&'a str>,
    /// Decision #142: the runs of each continuation's first row that repeats this table's
    /// header, left out unless kept on request, counted under
    /// [`REPEATED_TABLE_HEADER_NOT_PROJECTED`]. Empty where that row is kept a row of the table
    /// (decision #151).
    pub(crate) repeated: Vec<&'a crate::Node>,
}

impl TablePlan<'_> {
    /// Whether the record declares `row` a header row (decision #169): a cell originates in it,
    /// and every cell originating in it is flagged a header (decision #167).
    pub(crate) fn declares_header_row(&self, row: usize) -> bool {
        let mut origins = (row * self.columns..(row + 1) * self.columns)
            .filter(|&i| matches!(self.roles.get(i), Some(SlotRole::Origin { .. })))
            .peekable();
        origins.peek().is_some() && origins.all(|i| self.headers.get(i) == Some(&true))
    }
}

/// What one slot of a planned grid is (v1.1-S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotRole {
    /// No cell originates or lands here: a hole in the grid the document drew.
    Empty,
    /// A cell starts here, covering `rowspan × colspan` slots. `1 × 1` is the ordinary case.
    Origin { rowspan: usize, colspan: usize },
    /// A merge from an earlier origin reaches this slot. **HTML emits nothing for it** — that is
    /// what `rowspan`/`colspan` on the origin already said, and a second `<td>` would put the
    /// merged cell's own width back into the row.
    Covered,
}

/// Decide the layout of every table, and count what GFM cannot say about them.
///
/// Runs are claimed here rather than during emission so that **claiming and emitting cannot
/// disagree**: the linear pass skips exactly the runs some slot will print, because it is reading
/// the same list this built.
///
/// Decision #136: a table whose every run is in `left_out` — a Word header's letterhead table, with
/// page furniture left out — is no grid and counts nothing here, and its runs go as `left_out`'s
/// do; and a DOCX table no run is in is no grid either, counted as one with no rows is, since with
/// no run it has no place in reading order but the end. A DOCX layout table ([`layout_tables`]) is
/// no grid either: its runs project as the blocks they are, in document order, counted under
/// [`LAYOUT_TABLE_AS_BLOCKS`].
///
/// Decision #142: a table the next page goes on with ([`continued_tables`]) takes that page's
/// rows under its own, a [`TABLES_JOINED_ACROSS_PAGES`] each, and the continuation is no grid of
/// its own. A table left out whole is never joined (decision #147). Its first row, where it repeats the header cell for cell, is left out where
/// `leave_out_repeated` asks, its runs in [`TablePlan::repeated`].
pub(crate) fn plan_tables<'a>(
    repr: &'a DocumentRepresentation,
    erasures: &mut std::collections::BTreeMap<&'static str, usize>,
    left_out: &std::collections::BTreeSet<&str>,
    leave_out_repeated: bool,
) -> Vec<TablePlan<'a>> {
    let payload = repr.payload();
    // The place in `payload.nodes` of each node id a table's cell names, built once for every
    // table read below; no other id is read.
    let named: std::collections::HashSet<&str> = payload
        .tables
        .iter()
        .flat_map(|t| &t.cells)
        .flat_map(|c| &c.node_ids)
        .map(|id| id.as_str())
        .collect();
    let at: std::collections::HashMap<&str, usize> = payload
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| named.contains(n.id.as_str()))
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let by_id = |id: &str| at.get(id).map(|&i| &payload.nodes[i]);
    // Document-wide, not per table: two tables on one page can only claim the same run if the
    // detectors overlapped, and the first one still keeps it.
    let mut claimed: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut plans = Vec::with_capacity(payload.tables.len());
    let layout = layout_tables(payload, &at);
    // The tables left out whole, by index.
    let mut left = std::collections::BTreeSet::new();

    for (t, table) in payload.tables.iter().enumerate() {
        let (rows, columns) = (table.rows as usize, table.columns as usize);
        let mut ids = table
            .cells
            .iter()
            .flat_map(|c| c.node_ids.iter())
            .peekable();
        let empty = ids.peek().is_none();
        if !empty && ids.all(|id| left_out.contains(id.as_str())) {
            left.insert(t);
            plans.push(TablePlan {
                projected: false,
                slots: Vec::new(),
                roles: Vec::new(),
                headers: Vec::new(),
                spans_clamped: 0,
                rows,
                columns,
                caption: None,
                repeated: Vec::new(),
            });
            continue;
        }
        let docx = table.detection_rule == crate::TABLE_DETECTION_DOCX_V1;
        if layout.contains(&t) {
            *erasures.entry(LAYOUT_TABLE_AS_BLOCKS).or_insert(0) += 1;
            plans.push(TablePlan {
                projected: false,
                slots: Vec::new(),
                roles: Vec::new(),
                headers: Vec::new(),
                spans_clamped: 0,
                rows,
                columns,
                caption: None,
                repeated: Vec::new(),
            });
            continue;
        }
        if rows == 0 || columns == 0 || (docx && empty) {
            // No grid to draw. The cells' runs are left unclaimed, so they project as paragraphs
            // and no character is lost — only the (empty) grid is.
            *erasures.entry(GFM_TABLE_NOT_PROJECTED).or_insert(0) += 1;
            plans.push(TablePlan {
                projected: false,
                slots: Vec::new(),
                roles: Vec::new(),
                headers: Vec::new(),
                spans_clamped: 0,
                rows,
                columns,
                caption: None,
                repeated: Vec::new(),
            });
            continue;
        }

        let mut slots: Vec<Vec<&crate::Node>> = vec![Vec::new(); rows * columns];
        let mut placed = vec![false; rows * columns];
        let mut roles = vec![SlotRole::Empty; rows * columns];
        let mut headers = vec![false; rows * columns];
        // Origins with the span they DECLARED, resolved after every cell is placed — a span
        // cannot be clamped against origins that have not been seen yet.
        let mut declared: Vec<(usize, usize, usize, usize, usize)> = Vec::new();

        for cell in &table.cells {
            let (r, c) = (cell.position.row as usize, cell.position.column as usize);
            let index = r * columns + c;
            if r >= rows || c >= columns || placed[index] {
                // Outside the grid the table declares, or on a slot another cell already
                // originates in. Both are cross-check faults the artifact already reports; here
                // the consequence is only that this cell has nowhere to print, so its runs stay
                // unclaimed and come out as paragraphs instead.
                *erasures.entry(GFM_CELL_NOT_PLACED).or_insert(0) += 1;
                continue;
            }
            placed[index] = true;
            headers[index] = cell.header;

            // **The merge, counted.** `rowspan × colspan - 1` slots held this cell and GFM cannot
            // say so; the text goes in the origin slot and the rest come out empty.
            let (rowspan, colspan) = (
                (cell.position.rowspan as usize).max(1),
                (cell.position.colspan as usize).max(1),
            );
            let covered =
                (cell.position.rowspan as usize).saturating_mul(cell.position.colspan as usize);
            if covered > 1 {
                *erasures.entry(GFM_SPAN_SLOTS_UNREPRESENTABLE).or_insert(0) += covered - 1;
            }

            // The declared span, kept for a second pass. **`placed` is left alone deliberately**:
            // marking covered slots there would change which later cells count as
            // `gfm-cell-not-placed-v1`, and S2's numbers are not this slice's to move.
            declared.push((index, r, c, rowspan, colspan));

            for id in &cell.node_ids {
                // A cell naming a node this record does not carry is refused at seal time
                // (`DocumentRepresentation::check_cell_runs_are_declared_nodes`), so a miss here
                // is a record that never existed rather than a case to guess at.
                let Some(node) = by_id(id.as_str()) else {
                    continue;
                };
                if claimed.insert(id.as_str()) {
                    slots[index].push(node);
                } else {
                    *erasures.entry(GFM_CELL_RUN_CLAIMED_TWICE).or_insert(0) += 1;
                }
            }
        }

        // **Resolve the spans, now that every origin is known.**
        //
        // A declared span is clamped to the slots it can actually reach: it stops at the grid
        // edge, and it stops at a slot another cell originates in. Both matter, and the second one
        // is not hypothetical — `fixtures/engine/ruled-table-overlap` declares a 2x2 whose row 1
        // holds BOTH a `colspan: 2` cell at (1,0) and an ordinary cell at (1,1). Without the
        // clamp the covered slot is promoted back to an origin by the later cell and the row emits
        // three cells wide in a two-column table.
        //
        // GFM never had to care: it expands every merge, so a covered slot and an empty one come
        // out identically and the arithmetic is the same either way. A projection that USES the
        // span has to resolve the collision, and the clamp is the only answer that neither drops a
        // cell nor widens the row. What the clamp costs is a merge the record asked for and this
        // grid cannot hold — which is what `GFM_SPAN_SLOTS_UNREPRESENTABLE` already means, so
        // `TablePlan::spans_clamped` carries it to whichever projection wants to declare it.
        let mut spans_clamped = 0usize;
        for &(index, r, c, rowspan, colspan) in &declared {
            // Clamped to the grid first, so a cell declaring `rowspan: 4_000_000_000` costs a
            // bounded walk rather than one proportional to a number the document chose.
            let max_rows = rows - r;
            let max_columns = columns - c;
            let mut fit_rows = rowspan.min(max_rows);
            let mut fit_columns = colspan.min(max_columns);

            // Then shrunk until it collides with no other origin.
            while fit_columns > 1
                && (0..fit_rows).any(|dr| placed[(r + dr) * columns + c + fit_columns - 1])
            {
                fit_columns -= 1;
            }
            while fit_rows > 1
                && (0..fit_columns).any(|dc| placed[(r + fit_rows - 1) * columns + c + dc])
            {
                fit_rows -= 1;
            }

            spans_clamped += rowspan.saturating_mul(colspan) - fit_rows * fit_columns;
            roles[index] = SlotRole::Origin {
                rowspan: fit_rows,
                colspan: fit_columns,
            };
            for dr in 0..fit_rows {
                for dc in 0..fit_columns {
                    if dr != 0 || dc != 0 {
                        roles[(r + dr) * columns + c + dc] = SlotRole::Covered;
                    }
                }
            }
        }

        // **A worksheet's table is headed by its sheet's name** (decision #135). The name is the
        // file's (`<sheet name>`), and every cell node already carries it in its locator, so the
        // heading quotes the record rather than inventing a label. It is `syntax`: no node's text
        // holds it, so it cannot be `source` (law 3), and making it a node would cite one name from
        // `xl/workbook.xml` that the record already states once per cell.
        let caption = table
            .cells
            .iter()
            .flat_map(|cell| &cell.node_ids)
            .find_map(|id| sheet_name(by_id(id.as_str())?));

        plans.push(TablePlan {
            projected: true,
            slots,
            roles,
            headers,
            spans_clamped,
            rows,
            columns,
            caption,
            repeated: Vec::new(),
        });
    }

    // Decision #142: a table the next page goes on with takes that page's rows under its own,
    // and the continuation is no grid of its own. Its delimiter row goes with it.
    let mut opens: Vec<usize> = (0..plans.len()).collect();
    for (t, link) in continued_tables(repr, &at).into_iter().enumerate() {
        let Some((prev, repeated)) = link else {
            continue;
        };
        // Decision #147: a table left out whole — a page a drafting model's reading replaces —
        // is joined to nothing and nothing to it, so no row is counted that no slot holds.
        if left.contains(&t) || left.contains(&opens[prev]) {
            continue;
        }
        let h = opens[prev];
        opens[t] = h;
        let (head, rest) = plans.split_at_mut(t);
        let (head, part) = (&mut head[h], &mut rest[0]);
        let skip = if repeated && leave_out_repeated {
            part.columns
        } else {
            0
        };
        head.repeated.extend(part.slots.drain(..skip).flatten());
        head.slots.append(&mut part.slots);
        head.roles.extend(part.roles.drain(skip..));
        head.headers.extend(part.headers.drain(skip..));
        head.rows += part.rows - usize::from(skip > 0);
        part.projected = false;
        part.roles.clear();
        part.headers.clear();
        *erasures.entry(TABLES_JOINED_ACROSS_PAGES).or_insert(0) += 1;
    }

    // GFM's delimiter row makes row 0 a header on every renderer there is. Once per table — see
    // the constant — and not on a table whose record declares row 0 its header (decision #169):
    // there the delimiter row says what the document said.
    for _ in plans
        .iter()
        .filter(|p| p.projected && !p.declares_header_row(0))
    {
        *erasures.entry(GFM_ROW_ZERO_SEPARATOR).or_insert(0) += 1;
    }

    plans
}

/// Write one table as GFM: header row, delimiter row, body rows.
///
/// Every pipe, space, dash and newline is `syntax`; only a cell's text is `source`. So a quote
/// lifted out of a cell inverts to the runs it came from, and a quote that picked up the table
/// chrome around it does not — which is the right answer, because the document drew a ruling
/// line there and not a `|`.
/// Whether two consecutive runs of one cell are fragments of one word (`-v12`): neither draws
/// whitespace at the seam, and the second is the next ink along the first's baseline with no gap
/// the page drew ([`ink_contiguous`]). A producer that draws a glyph a run otherwise projects a
/// cell as `M I S S I O N`, which the page draws nowhere.
pub(crate) fn cell_runs_abut(
    prev: &crate::Node,
    node: &crate::Node,
    pitch: &PitchReference,
    stretches: &Stretches<'_>,
) -> bool {
    // Decision #54: two runs of a line read right to left abut where they lie in one stretch of
    // drawn ink and neither reads a space at the seam.
    if let Some(together) = read_together(stretches, prev, node) {
        return together
            && !prev.reading_text().ends_with(char::is_whitespace)
            && !node.reading_text().starts_with(char::is_whitespace);
    }
    // Decision #136: two runs of one DOCX paragraph abut where neither holds whitespace at the
    // seam, as `paragraph_seam` joins them outside a table. Decision #135 (review): and two runs of
    // one paragraph of a slide's cell, as the record's cell text joins them, but not across an
    // `<a:br>`.
    if docx_paragraph(prev).is_some() || slide_paragraph(prev).is_some() {
        let line_break = matches!(
            &node.attributes,
            crate::NodeAttributes::OfficeSlideRun(a) if a.line_break_before
        );
        return (docx_paragraph(prev), slide_paragraph(prev))
            == (docx_paragraph(node), slide_paragraph(node))
            && !line_break
            && !prev.text.ends_with(char::is_whitespace)
            && !node.text.starts_with(char::is_whitespace);
    }
    let (Some(x), Some(y)) = (
        prev.native_locator.run_locator(),
        node.native_locator.run_locator(),
    ) else {
        return false;
    };
    y.origin_x > x.origin_x
        && !prev.text.ends_with(char::is_whitespace)
        && !node.text.starts_with(char::is_whitespace)
        && !on_different_lines(prev, node)
        && ink_contiguous(prev, node, pitch)
}

fn emit_table(e: &mut Emit, plan: &TablePlan, pitch: &PitchReference, stretches: &Stretches<'_>) {
    if let Some(name) = plan.caption.map(normalize).filter(|n| !n.is_empty()) {
        e.syntax("# ");
        e.syntax(&name);
        e.syntax("\n\n");
    }
    e.table(true);
    for row in 0..plan.rows {
        if row > 0 {
            e.syntax("\n");
        }
        e.syntax("|");
        for column in 0..plan.columns {
            e.syntax(" ");
            let mut first = true;
            let mut prev: Option<&crate::Node> = None;
            for node in &plan.slots[row * plan.columns + column] {
                let text = normalize(node.reading_text());
                let abuts = prev.is_some_and(|prev| cell_runs_abut(prev, node, pitch, stretches));
                prev = Some(node);
                if text.is_empty() {
                    continue;
                }
                if !first && !abuts {
                    // Two runs in one cell. The detector concatenates their raw text with nothing
                    // between; a space here is this exporter's, and saying so is why it is
                    // syntax — a quote spanning the join does not invert, exactly like the blank
                    // line between two paragraphs.
                    e.syntax(" ");
                }
                first = false;
                e.cell_source(&text, node.id.as_str());
            }
            e.syntax(" |");
        }
        if row == 0 {
            // The delimiter row, which is the whole reason `gfm-row-zero-separator-v1` exists.
            e.syntax("\n|");
            for _ in 0..plan.columns {
                e.syntax(" --- |");
            }
        }
    }
    e.table(false);
}

/// The digest of an artifact's canonical bytes, for callers that want to pin one.
///
/// # Errors
///
/// [`EngineError::Malformed`] if the artifact will not canonicalize.
pub fn fingerprint(artifact: &MarkdownArtifact) -> Result<Sha256Hex, EngineError> {
    let bytes = artifact.to_canonical_bytes()?;
    Sha256Hex::parse(format!("sha256:{}", sha256_hex_bytes(&bytes)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assurance::{Assurance, Limitation};
    use crate::derivation::GeometryPresence;
    use crate::representation::{
        NativeLocator, Node, NodeAttributes, NodeGeometry, PageRecord, PdfLocator,
        PdfTaggedLocator, ProcessingRun, ProcessorIdentity, RepresentationPayload, SourceIdentity,
        StructuralLocator, TextRunAttributes,
    };
    use crate::{
        Capabilities, CoordinateSystem, DerivationClass, IdAllocator, IdKind, NodeId, Profile,
        QRect,
    };

    /// The census asks [`normalize_shortens`] where it counted `normalize`'s characters: every
    /// string of up to five characters over a space, a tab, a no-break space, an ideographic space,
    /// a zero-width space (which is no whitespace) and a letter gets the same answer.
    #[test]
    fn normalize_shortens_where_normalize_drops_a_character() {
        let alphabet = [' ', '\t', '\u{a0}', '\u{3000}', '\u{200b}', 'a'];
        let mut level = vec![String::new()];
        let mut strings = level.clone();
        for _ in 0..5 {
            level = level
                .iter()
                .flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}")))
                .collect();
            strings.extend(level.iter().cloned());
        }
        assert_eq!(strings.len(), 1 + 6 + 36 + 216 + 1296 + 7776);
        for s in &strings {
            assert_eq!(
                normalize_shortens(s),
                normalize(s).chars().count() != s.chars().count(),
                "{s:?}"
            );
        }
    }

    fn seg(kind: SegmentKind, start: usize, end: usize, ids: &[&str]) -> Segment {
        Segment {
            kind,
            start,
            end,
            node_ids: ids.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    fn src(start: usize, end: usize) -> Segment {
        seg(SegmentKind::Source, start, end, &["s1"])
    }

    fn syn(start: usize, end: usize) -> Segment {
        seg(SegmentKind::Syntax, start, end, &[])
    }

    // ---------------------------------------------------------------------------------------
    // Law 2 — the map total-tiles the bytes
    // ---------------------------------------------------------------------------------------

    /// The shape the projection actually produces.
    #[test]
    fn a_map_that_tiles_is_accepted() {
        let md = "Hello Ethos\n";
        let m = AnchorMap::new(vec![src(0, 11), syn(11, 12)], md).expect("tiles");
        assert_eq!(m.segments.len(), 2);
    }

    /// **A hole is worse than no map**, because the hole is where an unquotable byte hides.
    #[test]
    fn a_gap_is_refused() {
        let md = "Hello Ethos\n";
        let err = AnchorMap::new(vec![src(0, 5), syn(6, 12)], md).expect_err("gap");
        assert!(format!("{err}").contains("contiguous"), "{err}");
    }

    #[test]
    fn an_overlap_is_refused() {
        let md = "Hello Ethos\n";
        let err = AnchorMap::new(vec![src(0, 8), syn(5, 12)], md).expect_err("overlap");
        assert!(format!("{err}").contains("contiguous"), "{err}");
    }

    #[test]
    fn a_short_map_is_refused() {
        let md = "Hello Ethos\n";
        let err = AnchorMap::new(vec![src(0, 11)], md).expect_err("short");
        assert!(format!("{err}").contains("tile the whole string"), "{err}");
    }

    #[test]
    fn a_map_running_past_the_end_is_refused() {
        let md = "Hi\n";
        let err = AnchorMap::new(vec![src(0, 99)], md).expect_err("past end");
        assert!(format!("{err}").contains("byte(s)"), "{err}");
    }

    #[test]
    fn no_segments_for_a_non_empty_string_is_refused() {
        let err = AnchorMap::new(vec![], "text").expect_err("empty map");
        assert!(format!("{err}").contains("tile the whole string"), "{err}");
    }

    /// An empty document maps to an empty map, which is the one case where zero segments tile.
    #[test]
    fn an_empty_string_takes_an_empty_map() {
        assert!(AnchorMap::new(vec![], "").is_ok());
    }

    /// **A segment that cannot be sliced cannot be quoted.**
    #[test]
    fn a_segment_splitting_a_utf8_character_is_refused() {
        let md = "é\n"; // 'é' is two bytes.
        let err = AnchorMap::new(vec![src(0, 1), syn(1, 3)], md).expect_err("mid-char");
        assert!(format!("{err}").contains("UTF-8"), "{err}");
    }

    // ---------------------------------------------------------------------------------------
    // Law 3 — two kinds, and each says what it can do
    // ---------------------------------------------------------------------------------------

    /// A source segment that cannot say where it came from is not invertible, so it is not source.
    #[test]
    fn a_source_segment_naming_no_node_is_refused() {
        let err = AnchorMap::new(vec![seg(SegmentKind::Source, 0, 2, &[])], "hi")
            .expect_err("no node ids");
        assert!(format!("{err}").contains("not invertible"), "{err}");
    }

    /// Syntax came from no node, so claiming one would be a false address.
    #[test]
    fn a_syntax_segment_naming_a_node_is_refused() {
        let err = AnchorMap::new(vec![seg(SegmentKind::Syntax, 0, 2, &["s1"])], "hi")
            .expect_err("syntax with ids");
        assert!(format!("{err}").contains("came from no node"), "{err}");
    }

    /// **The consumer's rule, mechanically.** A quote inside a source segment inverts; one that
    /// touches invented markup does not.
    #[test]
    fn a_quote_touching_syntax_is_not_invertible() {
        let md = "First line\n\nSecond line\n";
        let m = AnchorMap::new(
            vec![
                src(0, 10),
                syn(10, 12),
                seg(SegmentKind::Source, 12, 23, &["s2"]),
                syn(23, 24),
            ],
            md,
        )
        .expect("tiles");

        assert!(m.is_invertible(0, 10), "a whole source segment inverts");
        assert!(m.is_invertible(2, 6), "and so does part of one");

        // `line\n\nSecond` is real text in the Markdown that the document never drew. This is the
        // string a consumer reading the `.md` alone cannot tell from a sentence on the page.
        let start = md.find("line\n\nSecond").expect("present in the markdown");
        assert!(
            !m.is_invertible(start, start + "line\n\nSecond".len()),
            "a quote spanning the blank line must not invert — the page drew no such bytes"
        );
        assert!(!m.is_invertible(10, 12), "and neither does the join alone");
        assert!(!m.is_invertible(5, 5), "an empty range is not a citation");
    }

    // ---------------------------------------------------------------------------------------
    // Law 4 — the census balances
    // ---------------------------------------------------------------------------------------

    #[test]
    fn an_unbalanced_census_is_refused_on_validate() {
        let mut a = artifact_of(simple_repr());
        a.coverage.source_chars_emitted += 1;
        let err = a.validate().expect_err("must not balance");
        assert!(format!("{err}").contains("in representation"), "{err}");
    }

    // ---------------------------------------------------------------------------------------
    // The whitespace rule
    // ---------------------------------------------------------------------------------------

    /// **The published rule is the one that runs** — the same three clauses `table-gate-v1.md`
    /// pins for the gate, pinned again here because a `source` segment's bytes are the
    /// normalization of `node.text` rather than `node.text` verbatim.
    #[test]
    fn the_published_whitespace_rule_is_the_one_the_projection_runs() {
        assert_eq!(normalize("  padded  "), "padded", "trim");
        assert_eq!(normalize("a\t\tb"), "a b", "collapse to one U+0020");
        assert_eq!(normalize("a\n b"), "a b", "newlines are whitespace too");
        assert_eq!(normalize("a\u{00a0}b"), "a b", "so is NBSP");
        assert_eq!(normalize("keep  inner"), "keep inner");
        assert_eq!(normalize("   "), "", "whitespace-only normalizes away");
        // NOT case folding, NOT punctuation stripping, NOT edit distance.
        assert_eq!(normalize("A,b"), "A,b");
    }

    // ---------------------------------------------------------------------------------------
    // The projection
    // ---------------------------------------------------------------------------------------

    pub(crate) fn payload(nodes: Vec<Node>, pages: Vec<PageRecord>) -> RepresentationPayload {
        payload_with_tables(nodes, pages, Vec::new())
    }

    fn payload_with_tables(
        nodes: Vec<Node>,
        pages: Vec<PageRecord>,
        tables: Vec<crate::TableRecord>,
    ) -> RepresentationPayload {
        let profile = Profile::default();
        let authorized = pages.len() as u32;
        let states: Vec<crate::assurance::PageStateEntry> = pages
            .iter()
            .map(|p| crate::assurance::PageStateEntry {
                index: p.index,
                state: crate::assurance::PageState::Processed,
            })
            .collect();
        RepresentationPayload {
            identity: ArtifactIdentity {
                artifact_type: crate::representation::REPRESENTATION_ARTIFACT_TYPE.into(),
                schema_version: crate::representation::REPRESENTATION_SCHEMA_VERSION.into(),
                parser_version: profile.parser_version.clone(),
                profile_sha256: profile.profile_sha256().unwrap(),
            },
            source: SourceIdentity {
                media_type: "application/pdf".into(),
                sha256: Sha256Hex::parse(format!("sha256:{}", "0".repeat(64))).unwrap(),
            },
            processing_run: ProcessingRun {
                processor: ProcessorIdentity {
                    name: "ethos-parser".into(),
                    version: profile.parser_version.clone(),
                    backend: "lopdf 0.44.0".into(),
                },
                reading_order_rule: profile.reading_order_rule.clone(),
            },
            coordinate_system: CoordinateSystem::V0,
            pages,
            nodes,
            tables,
            outlines: Vec::new(),
            figures: Vec::new(),
            assist: None,
            assurance: Assurance::new(
                Capabilities::V0,
                authorized,
                states,
                vec![Limitation::document(
                    crate::assurance::codes::RESOURCE_LIMIT_PAGES,
                    "test fixture",
                )],
            )
            .unwrap(),
        }
    }

    pub(crate) fn text_node(
        alloc: &mut IdAllocator,
        parent: &NodeId,
        ordinal: u32,
        text: &str,
        role: Option<&str>,
    ) -> Node {
        Node {
            id: alloc.next(IdKind::Span).unwrap(),
            kind: NodeKind::TextRun,
            parent: parent.clone(),
            ordinal,
            text: text.into(),
            native_locator: NativeLocator::Pdf(PdfLocator {
                page: 1,
                origin_x: 7200,
                origin_y: 7200,
                advance: Some(1000),
            }),
            structural_locator: role.map(|r| {
                StructuralLocator::PdfTagged(
                    PdfTaggedLocator {
                        mcid: 0,
                        role_path: vec!["Document".into(), r.into()],
                        standard_role_path: None,
                        element_id: None,
                        block_element: None,
                        derivation: DerivationClass::Extracted,
                    }
                    .into(),
                )
            }),
            derivation: DerivationClass::Extracted,
            attributes: NodeAttributes::TextRun(TextRunAttributes {
                read_beside: None,
                char_codes: text.bytes().map(u32::from).collect(),
                scalar_code_mismatch: false,
                synthesized: Vec::new(),
                findings: Vec::new(),
                font_id: "F1".into(),
                font_size: 2400,
                region: None,
                block: None,
                layout_unit: None,
                inferred_heading: false,
                inferred_heading_level: None,
                bold: false,
                italic: false,
                script: None,
                strikeout: false,
                underline: false,
                furniture: None,
                reading: None,
            }),
        }
    }

    pub(crate) fn repr_of(specs: &[(&str, Option<&str>)]) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 30000,
            height: 14400,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = specs
            .iter()
            .enumerate()
            .map(|(i, (t, role))| text_node(&mut alloc, &page.id, i as u32 + 1, t, *role))
            .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap()
    }

    /// `repr` with the reader's heading flag set on the runs at `indices` — what the reader
    /// produces for a line it read as a heading from its type (decision #29) — resealed, since a
    /// sealed record is not edited in place.
    pub(crate) fn with_inferred_headings(
        repr: DocumentRepresentation,
        indices: &[usize],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for &i in indices {
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[i].attributes {
                a.inferred_heading = true;
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// `repr` with the runs at `bold` and `italic` styled as their fonts would declare it.
    /// `repr` with the run at each index of `scripts` set as that script.
    pub(crate) fn with_scripts(
        repr: DocumentRepresentation,
        scripts: &[(usize, crate::Script)],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.script = scripts.iter().find(|(k, _)| *k == i).map(|(_, s)| *s);
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// `repr`'s runs projected with the faces `fonts` names, by index: `(run, font_id, size)`.
    ///
    /// [`LineSpec`] carries no face, and every builder above draws one document in one font —
    /// which cannot express a raised mark set in a cut of its own, nor **how many runs** carry
    /// that cut, which is what [`pitch_reference`] measures a font by and what decision #185's
    /// second cause turns on.
    pub(crate) fn fonted(
        specs: &[LineSpec<'_>],
        scripts: &[(usize, crate::Script)],
        fonts: &[(usize, &str, i64)],
    ) -> MarkdownArtifact {
        let repr = with_scripts(repr_of_placed(specs), scripts);
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                if let Some((_, id, size)) = fonts.iter().find(|(k, _, _)| *k == i) {
                    a.font_id = (*id).into();
                    a.font_size = *size;
                }
            }
        }
        artifact_of(DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap())
    }

    pub(crate) fn with_styles(
        repr: DocumentRepresentation,
        bold: &[usize],
        italic: &[usize],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.bold = bold.contains(&i);
                a.italic = italic.contains(&i);
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// `repr` with the runs at `struck` struck through and those at `under` underlined.
    pub(crate) fn with_marks(
        repr: DocumentRepresentation,
        struck: &[usize],
        under: &[usize],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.strikeout = struck.contains(&i);
                a.underline = under.contains(&i);
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// One line, one marked-content sequence: `Total revenue rose sharply`, each word and each
    /// space a run of its own.
    pub(crate) fn styled_line() -> DocumentRepresentation {
        repr_of_placed(&[
            ("Total", tagged_at(3), 7200, 7200, Some(1000), None),
            (" ", tagged_at(3), 8200, 7200, Some(200), None),
            ("revenue", tagged_at(3), 8400, 7200, Some(1400), None),
            (" ", tagged_at(3), 9800, 7200, Some(200), None),
            ("rose", tagged_at(3), 10000, 7200, Some(800), None),
            (" ", tagged_at(3), 10800, 7200, Some(200), None),
            ("sharply", tagged_at(3), 11000, 7200, Some(1400), None),
        ])
    }

    /// One line, one marked-content sequence, of `words` set side by side at 200 units a
    /// character — a `" "` is a space run, as in [`styled_line`].
    pub(crate) fn line_of_words(words: &[&str]) -> DocumentRepresentation {
        let mut x = 7200;
        let specs: Vec<LineSpec<'_>> = words
            .iter()
            .map(|word| {
                let width = 200 * word.chars().count() as i64;
                x += width;
                (*word, tagged_at(3), x - width, 7200, Some(width), None)
            })
            .collect();
        repr_of_placed(&specs)
    }

    pub(crate) fn simple_repr() -> DocumentRepresentation {
        repr_of(&[("Hello Ethos", None)])
    }

    /// The same as [`repr_of`], but each run gets **its own baseline** — one run per line.
    ///
    /// `text_node` puts every node at `origin_y: 7200`, which is one line, and that is the right
    /// default for every other test here. The hyphenation join is the one rule that reads the
    /// baseline ([`on_different_lines`]), so it needs a representation whose lines actually
    /// differ, and a test that used `repr_of` would be asserting against a page whose runs the
    /// document drew side by side.
    /// `repr` with each run's `layout_unit` set from `units`, one per node in order.
    pub(crate) fn with_units(
        repr: DocumentRepresentation,
        units: &[Option<u32>],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (node, unit) in payload.nodes.iter_mut().zip(units) {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.layout_unit = *unit;
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    pub(crate) fn repr_of_lines(specs: &[&str]) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 30000,
            height: 14400,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = specs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut n = text_node(&mut alloc, &page.id, i as u32 + 1, t, None);
                n.native_locator = NativeLocator::Pdf(PdfLocator {
                    page: 1,
                    origin_x: 7200,
                    origin_y: 7200 + (i as i64) * 2400,
                    advance: Some(1000),
                });
                n
            })
            .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap()
    }

    /// Re-seal a representation with node `index` marked as **page furniture**.
    ///
    /// `text_node` can only build a `PdfTagged` locator, and the artifact case is exactly the one
    /// no tagged role can express: an artifact is content the page declared to be *outside* the
    /// structure tree, which is why no `heading_level` or `list_role` clause can see it.
    fn mark_artifact(repr: &DocumentRepresentation, index: usize) -> DocumentRepresentation {
        let mut nodes = repr.payload().nodes.clone();
        nodes[index].structural_locator = Some(StructuralLocator::PdfArtifact(
            crate::representation::PdfArtifactLocator { mcid: None },
        ));
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        let pages = repr.payload().pages.clone();
        DocumentRepresentation::seal(payload(nodes, pages), geometry).unwrap()
    }

    /// A node carrying a full role path rather than the one-role shorthand `text_node` takes.
    ///
    /// Lists need the whole chain — `Document/L/LI/LBody` — because depth is the number of `/L`
    /// in it and because an `Lbl` with no `/L` above it is deliberately **not** a list item.
    fn tagged_node(
        alloc: &mut IdAllocator,
        parent: &NodeId,
        ordinal: u32,
        text: &str,
        path: &[&str],
    ) -> Node {
        let mut n = text_node(alloc, parent, ordinal, text, Some("P"));
        n.structural_locator = Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid: ordinal as i64,
                role_path: path.iter().map(|s| (*s).to_string()).collect(),
                standard_role_path: None,
                element_id: None,
                block_element: None,
                derivation: DerivationClass::Extracted,
            }
            .into(),
        ));
        n
    }

    /// A representation whose nodes carry explicit role paths. `None` is an untagged run.
    pub(crate) fn repr_of_paths(specs: &[(&str, Option<&[&str]>)]) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 30000,
            height: 14400,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = specs
            .iter()
            .enumerate()
            .map(|(i, (t, path))| match path {
                Some(p) => tagged_node(&mut alloc, &page.id, i as u32 + 1, t, p),
                None => text_node(&mut alloc, &page.id, i as u32 + 1, t, None),
            })
            .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap()
    }

    /// One cell of a hand-built table: position, spans, and which of the document's runs it holds.
    pub(crate) struct Cell {
        pub(crate) row: u32,
        pub(crate) column: u32,
        pub(crate) rowspan: u32,
        pub(crate) colspan: u32,
        /// Indices into the `texts` given to [`repr_with_table`].
        pub(crate) runs: Vec<usize>,
    }

    pub(crate) fn cell(row: u32, column: u32, runs: &[usize]) -> Cell {
        Cell {
            row,
            column,
            rowspan: 1,
            colspan: 1,
            runs: runs.to_vec(),
        }
    }

    pub(crate) fn spanning(
        row: u32,
        column: u32,
        rowspan: u32,
        colspan: u32,
        runs: &[usize],
    ) -> Cell {
        Cell {
            row,
            column,
            rowspan,
            colspan,
            runs: runs.to_vec(),
        }
    }

    /// A representation with `texts` as untagged runs and one table over the named ones.
    ///
    /// The table's cells name **real node ids**, which is what v1.1-S2 added to the record and
    /// what the projection needs before it can emit a cell as `source` at all.
    pub(crate) fn repr_with_table(
        texts: &[&str],
        rows: u32,
        columns: u32,
        cells: &[Cell],
    ) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 30000,
            height: 14400,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| text_node(&mut alloc, &page.id, i as u32 + 1, t, None))
            .collect();
        repr_of_table(alloc, page, nodes, rows, columns, cells)
    }

    /// [`repr_with_table`] over runs the caller built, so a test can place them.
    pub(crate) fn repr_of_table(
        mut alloc: IdAllocator,
        page: PageRecord,
        nodes: Vec<Node>,
        rows: u32,
        columns: u32,
        cells: &[Cell],
    ) -> DocumentRepresentation {
        let table_id = alloc.next(IdKind::Table).unwrap();
        let records: Vec<crate::TableCellRecord> = cells
            .iter()
            .map(|c| crate::TableCellRecord {
                header: false,
                id: alloc.next(IdKind::Element).unwrap(),
                position: crate::TableCellPosition {
                    row: c.row,
                    column: c.column,
                    rowspan: c.rowspan,
                    colspan: c.colspan,
                    table_id: table_id.clone(),
                },
                geometry: crate::GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
                text: c.runs.iter().map(|i| nodes[*i].text.as_str()).collect(),
                node_ids: c.runs.iter().map(|i| nodes[*i].id.clone()).collect(),
            })
            .collect();
        let table = crate::TableRecord {
            id: table_id,
            page: page.id.clone(),
            geometry: crate::GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            rows,
            columns,
            cells: records,
            derivation: DerivationClass::Computed,
            detection_rule: crate::TABLE_DETECTION_V3.to_string(),
            locator_check: crate::LocatorCheck {
                check_id: crate::LOCATOR_CHECK_V1.into(),
                check_version: "1".into(),
                outcome: crate::CheckStatus::Ok,
            },
            tagged_check: None,
        };
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        DocumentRepresentation::seal(
            payload_with_tables(nodes, vec![page], vec![table]),
            geometry,
        )
        .unwrap()
    }

    /// The count a code carries, or `0` when the projection did not declare it.
    fn erasure(a: &MarkdownArtifact, code: &str) -> usize {
        a.coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == code)
            .map_or(0, |e| e.count)
    }

    /// **An empty box a page draws is written `☐` beside its run, as syntax** (decision #168):
    /// before the run it stands before, after the one it stands after, counted, and inverting to
    /// no node; the run's own text still inverts. HTML writes it the same way.
    #[test]
    fn a_drawn_box_is_written_beside_its_run_as_syntax() {
        let repr = repr_of_lines(&["Yes", "Signature", "Date"]);
        let mut payload = repr.payload().clone();
        let ids: Vec<crate::NodeId> = payload.nodes.iter().map(|n| n.id.clone()).collect();
        payload.pages[0].drawn_boxes = vec![
            crate::DrawnBox {
                rect: QRect::new(5000, 6400, 5900, 7300).unwrap(),
                beside: ids[0].clone(),
                side: crate::BoxSide::Before,
            },
            crate::DrawnBox {
                rect: QRect::new(20000, 8800, 20900, 9700).unwrap(),
                beside: ids[1].clone(),
                side: crate::BoxSide::After,
            },
        ];
        let repr = DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap();
        let a = artifact_of(repr.clone());
        assert!(a.markdown.contains("\u{2610} Yes"), "{}", a.markdown);
        assert!(a.markdown.contains("Signature \u{2610}"), "{}", a.markdown);
        assert_eq!(erasure(&a, DRAWN_BOXES_WRITTEN), 2);
        for (at, _) in a.markdown.match_indices('\u{2610}') {
            assert!(!a.anchor_map.is_invertible(at, at + '\u{2610}'.len_utf8()));
        }
        let yes = a.markdown.find("Yes").unwrap();
        assert!(a.anchor_map.is_invertible(yes, yes + 3));
        assert!(a.coverage.balances());
        let profile = Profile::default();
        let html = crate::html::to_html(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.html_rule,
        )
        .unwrap()
        .html;
        assert!(html.contains("\u{2610} Yes"), "{html}");
        assert!(html.contains("Signature \u{2610}"), "{html}");
        // Review: a box after a run whose next run follows it straight on stands apart from both.
        let joined = line_of_words(&["65%", "Igual"]);
        let mut payload = joined.payload().clone();
        payload.pages[0].drawn_boxes = vec![crate::DrawnBox {
            rect: QRect::new(8000, 6400, 8900, 7300).unwrap(),
            beside: payload.nodes[0].id.clone(),
            side: crate::BoxSide::After,
        }];
        let joined = DocumentRepresentation::seal(payload, joined.geometry().to_vec()).unwrap();
        let m = artifact_of(joined).markdown;
        assert!(m.contains("65% \u{2610} Igual"), "{m}");
        // Review of PR #57: a box before a word joined over its line's end hyphen, and before a
        // cell whose text opens with an escaped pipe.
        let split = repr_of_lines(&["hyphen-", "ated"]);
        let mut payload = split.payload().clone();
        payload.pages[0].drawn_boxes = vec![crate::DrawnBox {
            rect: QRect::new(5000, 6400, 5900, 7300).unwrap(),
            beside: payload.nodes[0].id.clone(),
            side: crate::BoxSide::Before,
        }];
        let split = DocumentRepresentation::seal(payload, split.geometry().to_vec()).unwrap();
        assert_eq!(artifact_of(split).markdown, "\u{2610} hyphenated\n");
        // Second review of PR #57: each half of the joined word with a box after it writes both.
        let split = repr_of_lines(&["hyphen-", "ated"]);
        let mut payload = split.payload().clone();
        let ids: Vec<crate::NodeId> = payload.nodes.iter().map(|n| n.id.clone()).collect();
        payload.pages[0].drawn_boxes = ids
            .iter()
            .map(|id| crate::DrawnBox {
                rect: QRect::new(20000, 6400, 20900, 7300).unwrap(),
                beside: id.clone(),
                side: crate::BoxSide::After,
            })
            .collect();
        let split = DocumentRepresentation::seal(payload, split.geometry().to_vec()).unwrap();
        let both = artifact_of(split);
        assert_eq!(both.markdown, "hyphenated \u{2610} \u{2610}\n");
        assert_eq!(erasure(&both, DRAWN_BOXES_WRITTEN), 2);
        // Third review of PR #57: a box after the first half and one before the second stand
        // either side of the joined word.
        let split = repr_of_lines(&["hyphen-", "ated"]);
        let mut payload = split.payload().clone();
        let ids: Vec<crate::NodeId> = payload.nodes.iter().map(|n| n.id.clone()).collect();
        payload.pages[0].drawn_boxes = vec![
            crate::DrawnBox {
                rect: QRect::new(20000, 6400, 20900, 7300).unwrap(),
                beside: ids[0].clone(),
                side: crate::BoxSide::After,
            },
            crate::DrawnBox {
                rect: QRect::new(5000, 8800, 5900, 9700).unwrap(),
                beside: ids[1].clone(),
                side: crate::BoxSide::Before,
            },
        ];
        let split = DocumentRepresentation::seal(payload, split.geometry().to_vec()).unwrap();
        assert_eq!(
            artifact_of(split).markdown,
            "\u{2610} hyphenated \u{2610}\n"
        );
        let cell = repr_with_table(&["|Yes"], 1, 1, &[cell(0, 0, &[0])]);
        let mut payload = cell.payload().clone();
        payload.pages[0].drawn_boxes = vec![crate::DrawnBox {
            rect: QRect::new(10, 10, 900, 900).unwrap(),
            beside: payload.nodes[0].id.clone(),
            side: crate::BoxSide::Before,
        }];
        let cell = DocumentRepresentation::seal(payload, cell.geometry().to_vec()).unwrap();
        let m = artifact_of(cell).markdown;
        assert!(m.contains("\u{2610} \\|Yes"), "{m}");
        // A page drawing none writes none and counts none.
        assert_eq!(
            erasure(&artifact_of(repr_of_lines(&["Yes"])), DRAWN_BOXES_WRITTEN),
            0
        );
    }

    fn artifact_of(repr: DocumentRepresentation) -> MarkdownArtifact {
        let profile = Profile::default();
        to_markdown(
            &repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.markdown_rule,
        )
        .expect("projects")
    }

    #[test]
    fn one_run_projects_to_one_source_segment_and_a_trailing_newline() {
        let a = artifact_of(simple_repr());
        assert_eq!(a.markdown, "Hello Ethos\n");
        assert_eq!(a.anchor_map.segments.len(), 2);
        assert_eq!(a.anchor_map.segments[0].kind, SegmentKind::Source);
        assert_eq!(a.anchor_map.segments[1].kind, SegmentKind::Syntax);
        assert!(a.coverage.balances());
        assert_eq!(a.coverage.source_chars_emitted, 11);
        assert!(a.coverage.dropped.is_empty());
    }

    // ---------------------------------------------------------------------------------------
    // v1.1-S3 — the hyphenation join, and the line test that keeps it honest
    // ---------------------------------------------------------------------------------------

    /// A hyphen at the end of a **line** is closed up, and the hyphen is counted.
    #[test]
    fn a_hyphen_at_a_line_end_is_joined_and_the_hyphen_is_counted() {
        let a = artifact_of(repr_of_lines(&["hyphen-", "ated"]));
        assert_eq!(a.markdown, "hyphenated\n");

        // One segment over the joined letters, naming both runs — there is no offset inside them
        // at which the first run stops being the answer, because the hyphen that marked it is gone.
        assert_eq!(a.anchor_map.segments.len(), 2);
        assert_eq!(a.anchor_map.segments[0].kind, SegmentKind::Source);
        assert_eq!(a.anchor_map.segments[0].node_ids.len(), 2);

        assert!(a.coverage.balances());
        assert_eq!(a.coverage.source_chars_emitted, 10);
        assert_eq!(a.coverage.source_chars_in_representation, 11);
        let b = a
            .coverage
            .dropped
            .iter()
            .find(|b| b.code == HYPHENATION_REJOIN_DROPPED)
            .expect("the removed hyphen is a named bucket");
        assert_eq!((b.chars, b.nodes), (1, 1));
    }

    /// A running head is **not** the second half of a body word.
    ///
    /// # The one block boundary no other clause can see
    ///
    /// `heading_level` and `list_role` both bail unless the locator is `PdfTagged`, so a
    /// `pdf_artifact` run passes every other tail guard. Before [`is_page_artifact`], a page whose
    /// last body line ended in a soft hyphen and whose footer came next in reading order projected
    /// `Rates may be recalcu-` + `Confidential draft` as **`recalcuConfidential`** — a word on no
    /// page, welded from two streams the document itself declared separate.
    ///
    /// It also broke `to_markdown` rule 1 out loud: artifacts are kept *so a consumer that wants
    /// them gone drops them itself, knowing it did*, and the per-run `source` segment is the only
    /// handle for that. One segment over body text and a footer removes it.
    /// Put two runs in different reading-order regions, keeping everything else joinable.
    fn in_regions(repr: &DocumentRepresentation, regions: &[u32]) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (node, region) in payload.nodes.iter_mut().zip(regions) {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.region = Some(*region);
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// **D4-S3: a column boundary is a block boundary this join could not see.**
    ///
    /// Exactly the defect [`is_page_artifact`] was added for, one boundary over. The bottom of
    /// column one and the top of column two are adjacent in reading order, on the same page, on
    /// different baselines, and neither is a heading, a list item, a cell or page furniture — so
    /// every other clause of [`hyphen_tail`] passes and the two weld together. `recalcu-` at the
    /// foot of the left column and `Confidential` at the head of the right column projected as
    /// **`recalcuConfidential`**, a word the page draws nowhere and that no citation can ground.
    ///
    /// The region says where the cut put each run, so the join can decline. **It is used as a
    /// boundary and never as a role** — nothing here reads a heading, a paragraph or a column
    /// name out of it, which is the line `docs/16-D4-SCOPE.md` §3 draws and P14 forbids crossing.
    #[test]
    fn a_hyphen_is_not_joined_across_a_column_boundary() {
        let repr = in_regions(
            &repr_of_lines(&["Rates may be recalcu-", "Confidential draft"]),
            &[1, 2],
        );
        let a = artifact_of(repr);
        assert!(
            !a.markdown.contains("recalcuConfidential"),
            "a word welded across a column gutter is on no page, got {:?}",
            a.markdown
        );
        assert_eq!(
            a.markdown, "Rates may be recalcu-\n\nConfidential draft\n",
            "each column keeps its own text, and the left column keeps the hyphen the page drew"
        );
        assert!(a.coverage.balances());
    }

    /// The guard is about the *boundary*, not about the field being present.
    ///
    /// Two runs in the SAME region join exactly as they always did — the clause added for the
    /// column boundary must not become a blanket refusal on any document the cut divided.
    #[test]
    fn two_runs_in_one_region_still_join() {
        let a = artifact_of(in_regions(&repr_of_lines(&["hyphen-", "ated"]), &[1, 1]));
        assert!(
            a.markdown.contains("hyphenated"),
            "a hyphen broken within one column still closes up, got {:?}",
            a.markdown
        );
        assert!(a.coverage.balances());
    }

    #[test]
    fn a_page_artifact_is_not_joined_onto_body_text() {
        let repr = repr_of_lines(&["Rates may be recalcu-", "Confidential draft"]);
        let a = artifact_of(mark_artifact(&repr, 1));
        assert_eq!(
            a.markdown, "Rates may be recalcu-\n\nConfidential draft\n",
            "the footer stays its own block, and the body keeps the hyphen the page drew"
        );
        assert!(
            !a.markdown.contains("recalcuConfidential"),
            "a word welded out of body text and page furniture is on no page"
        );
        // Rule 1's promise, mechanically: each run still has its own segment, so a consumer can
        // drop the running head without taking body text with it.
        for s in a
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source)
        {
            assert_eq!(
                s.node_ids.len(),
                1,
                "no segment spans the furniture boundary"
            );
        }
        assert!(a.coverage.balances());
    }

    /// The mirrored case: an artifact head does not swallow the body run after it.
    #[test]
    fn body_text_is_not_joined_onto_a_page_artifact() {
        let repr = repr_of_lines(&["Chapter inter-", "national text"]);
        let a = artifact_of(mark_artifact(&repr, 0));
        assert_eq!(a.markdown, "Chapter inter-\n\nnational text\n");
        assert!(!a.markdown.contains("international"));
    }

    /// Two lines of one running head hyphenate like any paragraph — **equality, not exclusion**.
    #[test]
    fn a_running_head_broken_across_its_own_two_lines_still_joins() {
        let repr = mark_artifact(&repr_of_lines(&["Confiden-", "tial"]), 0);
        let a = artifact_of(mark_artifact(&repr, 1));
        assert_eq!(a.markdown, "Confidential\n");
        assert_eq!(a.anchor_map.segments[0].node_ids.len(), 2);
    }

    /// A hyphen **inside** a line is the author's, and it stays.
    ///
    /// # This is a measurement, not a hypothetical
    ///
    /// Without the baseline test the rule joined any run ending in `-` to the run after it, and
    /// `cfpb-home-loan-toolkit` page 24 is the case that found it: the document draws
    /// `non-escrowed` as a string of tiny runs at one baseline — `non-`, `escr`, `o`, `w` … — so
    /// the rule produced **`nonescr`**, deleting a compound hyphen the author wrote and yielding a
    /// word that is not one. It was the *only* place the rule fired on the whole benchmark corpus,
    /// and it fired wrongly.
    ///
    /// Two runs at the same `origin_y` were drawn side by side. A hyphen between them was never a
    /// line break, so there is nothing for this rule to repair.
    #[test]
    fn a_hyphen_inside_a_line_is_the_authors_and_is_not_joined() {
        // `repr_of` puts every run on one baseline, which is exactly the shape being pinned.
        let a = artifact_of(repr_of(&[("non-", None), ("escr", None)]));
        assert_eq!(
            a.markdown, "non-\n\nescr\n",
            "the hyphen the author wrote survives, and the runs stay two blocks"
        );
        assert!(
            !a.markdown.contains("nonescr"),
            "the join must not invent a word the page never drew"
        );
        assert!(
            a.coverage
                .dropped
                .iter()
                .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
            "nothing was joined, so the bucket is absent rather than reading 0"
        );
        assert!(a.coverage.balances());
    }

    /// A dash standing as its own word is punctuation, not half of one.
    #[test]
    fn a_dangling_dash_at_a_line_end_is_not_joined() {
        let a = artifact_of(repr_of_lines(&["foo -", "bar"]));
        assert_eq!(a.markdown, "foo -\n\nbar\n");
        assert!(a
            .coverage
            .dropped
            .iter()
            .all(|b| b.code != HYPHENATION_REJOIN_DROPPED));
    }

    /// A word broken twice joins its first pair and leaves the second hyphen alone.
    ///
    /// The stated bound of a pairwise rule, pinned so it is a decision rather than a surprise: the
    /// census still balances and the segment still names exactly the runs it came from.
    #[test]
    fn a_word_broken_twice_joins_once_and_says_so_by_leaving_the_second_hyphen() {
        let a = artifact_of(repr_of_lines(&["hy-", "phen-", "ated"]));
        assert_eq!(a.markdown, "hyphen-\n\nated\n");
        let b = a
            .coverage
            .dropped
            .iter()
            .find(|b| b.code == HYPHENATION_REJOIN_DROPPED)
            .expect("one join happened");
        assert_eq!(b.chars, 1, "one hyphen removed, not two");
        assert!(a.coverage.balances());
    }

    /// A run as [`unit_lines`] places it: text, left and right edge and top in points, unit.
    type UnitLine<'a> = (&'a str, i64, i64, i64, u32);

    /// Runs placed as [`unit_lines`] places them, in the marked-content sequences `mcids` names
    /// one a run, as a producer draws a line and its break's hyphen; in none where it names none.
    pub(crate) fn lone_hyphen_lines(
        specs: &[(&str, i64, i64, i64, u32)],
        mcids: &[i64],
    ) -> DocumentRepresentation {
        let repr = unit_lines(specs);
        let mut payload = repr.payload().clone();
        for (node, &mcid) in payload.nodes.iter_mut().zip(mcids) {
            node.structural_locator = Some(StructuralLocator::PdfMcid(mcid));
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// A line's last word broken at its end, the break's hyphen a run of its own, and the next
    /// line going on from the tail along its line.
    pub(crate) const LONE_HYPHEN: &[(&str, i64, i64, i64, u32)] = &[
        ("the observer mod", 72, 140, 50, 1),
        ("-", 140, 143, 50, 1),
        ("el", 72, 80, 65, 1),
        ("s fit the data.", 80, 150, 65, 1),
    ];

    /// A line's last hyphen as a run of its own, then items whose lower-case markers are runs of
    /// their own: the next line opens an item where lists are inferred, and is no word's tail.
    pub(crate) const LONE_HYPHEN_ITEMS: &[(&str, i64, i64, i64, u32)] = &[
        ("the observer mod", 72, 140, 50, 1),
        ("-", 140, 143, 50, 1),
        ("a)", 72, 80, 65, 2),
        ("first", 85, 110, 65, 2),
        ("b)", 72, 80, 80, 3),
        ("second", 85, 115, 80, 3),
    ];

    /// [`LONE_HYPHEN`]'s sequences as a producer sets them: a line, its hyphen, the next line.
    pub(crate) const LONE_HYPHEN_MCIDS: &[i64] = &[1, 2, 3, 3];

    /// **Decision #160: a line's last hyphen drawn as a run of its own closes its word up**, in a
    /// sequence of its own or in none, and is counted as a hyphen in one run is.
    #[test]
    fn a_line_end_hyphen_drawn_as_its_own_run_closes_its_word_up() {
        for mcids in [LONE_HYPHEN_MCIDS, &[]] {
            let repr = lone_hyphen_lines(LONE_HYPHEN, mcids);
            let id = |k: usize| repr.payload().nodes[k].id.as_str().to_string();
            let (hyphen, tail) = (id(1), id(2));
            let a = artifact_of(repr.clone());
            assert_eq!(
                a.markdown, "the observer models fit the data.\n",
                "sequences: {mcids:?}"
            );
            let naming: Vec<_> = a
                .anchor_map
                .segments
                .iter()
                .filter(|s| s.node_ids.contains(&hyphen))
                .collect();
            assert_eq!(naming.len(), 1, "the hyphen is in one segment");
            assert!(naming[0].node_ids.contains(&tail), "with the tail");
            let b = a
                .coverage
                .dropped
                .iter()
                .find(|b| b.code == HYPHENATION_REJOIN_DROPPED)
                .expect("the removed hyphen is a named bucket");
            assert_eq!((b.chars, b.nodes), (1, 1));
            a.validate().expect("tiles and balances");
        }
        // Struck through whole, hyphen and tail alike, it closes up struck.
        let struck = with_marks(lone_hyphen_lines(LONE_HYPHEN, &[]), &[0, 1, 2, 3], &[]);
        assert_eq!(
            artifact_of(struck).markdown,
            "~~the observer models fit the data.~~\n"
        );
        // The word, or the hyphen, in a face the page draws no other run in, so none of its
        // glyphs is measured: the other's face measures the line.
        let in_own_face = |k: usize| {
            let mut own = lone_hyphen_lines(LONE_HYPHEN, &[]).payload().clone();
            if let NodeAttributes::TextRun(a) = &mut own.nodes[k].attributes {
                a.font_id = "F2".into();
            }
            let geometry = lone_hyphen_lines(LONE_HYPHEN, &[]).geometry().to_vec();
            DocumentRepresentation::seal(own, geometry).unwrap()
        };
        // The hyphen set back inside the word's advance, deeper than a glyph, as a justified line
        // pads a letter's advance past where its ink ends, and reaching past it.
        let padded = unit_lines(&[
            ("the observer mod", 72, 140, 50, 1),
            ("-", 133, 141, 50, 1),
            ("el", 72, 80, 65, 1),
            ("s fit the data.", 80, 150, 65, 1),
        ]);
        for (what, repr) in [
            ("word measured once", in_own_face(0)),
            ("hyphen measured once", in_own_face(1)),
            ("padded", padded),
        ] {
            assert_eq!(
                artifact_of(repr).markdown,
                "the observer models fit the data.\n",
                "{what}"
            );
        }
    }

    /// A hyphen run that ends no line's word stays where the page drew it: after a space drawn
    /// in the run or as one, past a gap, inside a line, opening a line, before a number, before a
    /// capital, inside a URL, an email or a `www.` address, after a word holding a hyphen or in
    /// capitals, before a tail struck or underlined where the hyphen is not, drawn with its space
    /// in its own run, drawn back along its line over the word or over its last glyph, and before
    /// a tail going on along a line set skewed; a letter run is no hyphen.
    #[test]
    fn a_hyphen_run_that_breaks_no_word_stays() {
        let cases: [&[UnitLine]; 16] = [
            &[
                ("observer mod ", 72, 134, 50, 1),
                ("-", 134, 137, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                (" ", 131, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                ("-", 136, 139, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
            &[
                ("pseudo", 72, 100, 50, 1),
                ("-", 100, 103, 50, 1),
                ("condition", 103, 140, 50, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                ("-", 72, 75, 65, 1),
                ("el applied", 72, 120, 80, 1),
            ],
            &[
                ("pages mod", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("12 apply", 72, 120, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                ("e", 132, 135, 50, 1),
                ("l applied", 72, 120, 65, 1),
            ],
            &[
                ("a meeting in Dupont", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("Steilacoom today", 72, 150, 65, 1),
            ],
            &[
                ("see https://example.org/supply-use-input", 72, 180, 50, 1),
                ("-", 180, 183, 50, 1),
                ("tables/data.html", 72, 150, 65, 1),
            ],
            &[
                ("write to info@ex", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("ample.org today", 72, 150, 65, 1),
            ],
            &[
                ("visit www.eco", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("ecole.org today", 72, 150, 65, 1),
            ],
            &[
                ("a link's pelo-temporal", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("cjmg9h.html today", 72, 150, 65, 1),
            ],
            &[
                ("passivation in HWCVD", 72, 132, 50, 1),
                ("-", 132, 135, 50, 1),
                ("deposited films", 72, 150, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                (" -", 132, 137, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                ("-", 72, 75, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
            &[
                ("observer mod", 72, 132, 50, 1),
                ("-", 129, 132, 50, 1),
                ("el applied", 72, 120, 65, 1),
            ],
        ];
        // Each case in sequences and in none, then the tail struck through and underlined.
        let mut reprs: Vec<_> = cases
            .iter()
            .flat_map(|specs| [&[1, 2, 3, 4][..], &[]].map(|mcids| lone_hyphen_lines(specs, mcids)))
            .collect();
        reprs.push(with_marks(
            lone_hyphen_lines(LONE_HYPHEN, LONE_HYPHEN_MCIDS),
            &[2, 3],
            &[],
        ));
        reprs.push(with_marks(
            lone_hyphen_lines(LONE_HYPHEN, &[]),
            &[],
            &[2, 3],
        ));
        // The tail three centipoints off the hyphen's baseline: a line set skewed going on, which
        // the paragraph reads as one line ([`same_line`]), not the next line; and so with the
        // hyphen in a face of its own, unmeasured, by the word's; and with all three in faces of
        // their own, where nothing measures the tolerance and the hyphen stays.
        let skewed = repr_of_placed(&[
            ("the observer non", None, 7200, 7200, Some(6800), None),
            ("-", None, 14000, 7200, Some(300), None),
            ("escrowed", None, 14300, 7203, Some(3200), None),
        ]);
        for faces in [&[1][..], &[0, 1, 2]] {
            let mut own = skewed.payload().clone();
            for &k in faces {
                if let NodeAttributes::TextRun(a) = &mut own.nodes[k].attributes {
                    a.font_id = format!("F{}", k + 2);
                }
            }
            reprs.push(DocumentRepresentation::seal(own, skewed.geometry().to_vec()).unwrap());
        }
        reprs.push(skewed);
        for (k, repr) in reprs.into_iter().enumerate() {
            let a = artifact_of(repr);
            assert!(
                a.coverage
                    .dropped
                    .iter()
                    .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
                "representation {k}: {:?}",
                a.markdown
            );
            a.validate().expect("tiles and balances");
        }
    }

    /// `repr` with the runs at `footer` flagged as a footer the reader found
    /// ([`crate::TextRunAttributes::furniture`]).
    fn as_footer(repr: &DocumentRepresentation, footer: &[usize]) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.furniture = footer.contains(&i).then_some(crate::Furniture::Footer);
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// Nor across a block boundary: out of a heading, across a column, or between page furniture
    /// — marked by the page or found by the reader — and body text, where a hyphen in its word's
    /// run does not join either.
    #[test]
    fn a_hyphen_run_does_not_join_across_a_block_boundary() {
        let repr = lone_hyphen_lines(LONE_HYPHEN, LONE_HYPHEN_MCIDS);
        let in_run = unit_lines(&[
            ("Rates may be recalcu-", 72, 160, 50, 1),
            ("lated each year.", 72, 140, 65, 1),
        ]);
        for (what, repr) in [
            ("heading", with_inferred_headings(repr.clone(), &[0])),
            ("column", in_regions(&repr, &[1, 2, 2, 2])),
            ("furniture", mark_artifact(&repr, 0)),
            ("found footer", as_footer(&repr, &[2, 3])),
            ("found footer before", as_footer(&repr, &[0])),
            ("found footer, in its run", as_footer(&in_run, &[1])),
        ] {
            let a = artifact_of(repr);
            assert!(
                a.coverage
                    .dropped
                    .iter()
                    .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
                "{what}: {:?}",
                a.markdown
            );
        }
        // Out of a list item, as `crate::html` has it, which joins onto a paragraph only.
        let item = [
            ("•", 72, 75, 50, 1),
            ("the observer mod", 80, 140, 50, 1),
            ("-", 140, 143, 50, 1),
            ("el", 80, 88, 65, 1),
            ("s fit the data.", 88, 150, 65, 1),
            ("•", 72, 75, 80, 2),
            ("Kept safe.", 80, 125, 80, 2),
        ];
        let a = artifact_with(
            &lone_hyphen_lines(&item, &[1, 2, 3, 4, 4, 5, 6]),
            INFER_LISTS,
        );
        assert!(a.markdown.starts_with("- • "), "{:?}", a.markdown);
        assert!(
            a.coverage
                .dropped
                .iter()
                .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
            "item: {:?}",
            a.markdown
        );
        // Nor into a list item it would open: `a)` in lower case is an item's marker.
        let a = artifact_with(&unit_lines(LONE_HYPHEN_ITEMS), INFER_LISTS);
        assert!(a.markdown.contains("- a) first"), "{:?}", a.markdown);
        assert!(
            a.coverage
                .dropped
                .iter()
                .all(|b| b.code != HYPHENATION_REJOIN_DROPPED),
            "lettered: {:?}",
            a.markdown
        );
    }

    /// **The branch the corpus cannot reach.** No fixture in either corpus carries a heading role,
    /// so the only honest way to prove this path is a hand-built representation.
    #[test]
    fn a_heading_role_from_the_tree_projects_as_a_heading() {
        let a = artifact_of(repr_of(&[
            ("Chapter One", Some("H1")),
            ("Body text", None),
            ("Sub", Some("H3")),
        ]));
        assert_eq!(a.markdown, "# Chapter One\n\nBody text\n\n### Sub\n");

        // The marker is SYNTAX — `# ` is this exporter's rendering of a role, not bytes the page
        // drew — so a quote including it does not invert.
        let hash = a.markdown.find("# Chapter").unwrap();
        assert!(!a.anchor_map.is_invertible(hash, hash + 11));
        let title = a.markdown.find("Chapter One").unwrap();
        assert!(a.anchor_map.is_invertible(title, title + 11));
        assert!(a.coverage.balances());
    }

    /// One ODF block node, whose block kind and stated outline level are the facts under test.
    ///
    /// The sibling of [`epub_node`], built for the same reason it was: without a builder, every
    /// test of the ODF half of `heading_level` would have to go through a real package, and the
    /// two ODF packages in the corpus carry one level between them — `outline-level="1"` in the
    /// text document and a bare `<text:h>` in the presentation. Neither reaches `h2`..`h6`, and
    /// neither reaches a level past the six these formats can express.
    fn odf_node(
        alloc: &mut IdAllocator,
        parent: &NodeId,
        ordinal: u32,
        block: crate::OdfBlockKind,
        level: Option<u32>,
    ) -> Node {
        Node {
            id: alloc.next(IdKind::Span).unwrap(),
            kind: NodeKind::TextRun,
            parent: parent.clone(),
            ordinal,
            text: match level {
                Some(l) => format!("Text at level {l}"),
                None => "Text with no level".to_string(),
            },
            native_locator: NativeLocator::Odt(crate::OdtLocator {
                part: "content.xml".into(),
                paragraph: ordinal,
            }),
            structural_locator: None,
            derivation: DerivationClass::Extracted,
            attributes: NodeAttributes::OfficeParagraph(crate::OfficeParagraphAttributes {
                block,
                outline_level: level,
            }),
        }
    }

    /// A page-less representation of ODF blocks, one per `(kind, level)` pair.
    pub(crate) fn odf_repr_of(
        blocks: &[(crate::OdfBlockKind, Option<u32>)],
    ) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let root = alloc.next(IdKind::Part).unwrap();
        let nodes: Vec<Node> = blocks
            .iter()
            .enumerate()
            .map(|(i, (block, level))| odf_node(&mut alloc, &root, i as u32 + 1, *block, *level))
            .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Absent(crate::GeometryAbsence::NotApplicableToKind),
            })
            .collect();
        let mut payload = payload(nodes, Vec::new());
        payload.source.media_type = "application/vnd.oasis.opendocument.text".into();
        payload.assurance = crate::assurance::Assurance::new(
            Capabilities::V0,
            0,
            Vec::new(),
            vec![Limitation::document(
                crate::assurance::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE,
                "every node here is an ODF block, and an ODF block has no ink box by \
                 construction — `content.xml` states the text and a layout this reader does not \
                 perform would state the boxes.",
            )],
        )
        .unwrap();
        DocumentRepresentation::seal(payload, geometry).unwrap()
    }

    /// One EPUB block node, whose XHTML element name is the fact under test.
    ///
    /// The sibling of [`text_node`], and its absence is why the XHTML half of `heading_level` went
    /// unguarded above level 1: with no builder for an `EpubBlock` node, every test of that
    /// function had to go through a real publication, and the only publication in the corpus
    /// carries nothing but `<h1>`.
    fn epub_node(alloc: &mut IdAllocator, parent: &NodeId, ordinal: u32, element: &str) -> Node {
        Node {
            id: alloc.next(IdKind::Span).unwrap(),
            kind: NodeKind::TextRun,
            parent: parent.clone(),
            ordinal,
            text: format!("Text inside {element}"),
            native_locator: NativeLocator::Epub(crate::EpubLocator {
                part: "text/body.xhtml".into(),
                block: ordinal,
            }),
            structural_locator: None,
            derivation: DerivationClass::Extracted,
            attributes: NodeAttributes::EpubBlock(crate::EpubBlockAttributes {
                element: element.into(),
                linear: true,
            }),
        }
    }

    /// A page-less representation of EPUB blocks, one per element name.
    pub(crate) fn epub_repr_of(elements: &[&str]) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        // **A part, not a page.** `seal` refuses a page-less node parented by a page id, in as
        // many words: *"a page-less node is parented by the part it was read from, never by a
        // page this engine invented for it."* Reaching for `IdKind::Page` here — the reflex, from
        // every other builder in this module — produced exactly that refusal, which is the
        // invariant doing its job on a test that was about to build a document no reader emits.
        let root = alloc.next(IdKind::Part).unwrap();
        let nodes: Vec<Node> = elements
            .iter()
            .enumerate()
            .map(|(i, e)| epub_node(&mut alloc, &root, i as u32 + 1, e))
            .collect();
        // Page-less and box-less: an EPUB has no page and its blocks have no ink box, which is
        // the shape v2-S24 taught the seal to accept. Building it with geometry would be building
        // a document this reader never produces.
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Absent(crate::GeometryAbsence::NotApplicableToKind),
            })
            .collect();
        // The seal requires the payload to DECLARE what the sidecar shows, because the sidecar
        // sits outside the fingerprint: a record whose geometry contradicts its own assurance
        // block is exactly what that check exists to refuse. Two invariants fired while this
        // helper was being written, and both were the seal working rather than in the way.
        let mut payload = payload(nodes, Vec::new());
        payload.source.media_type = "application/epub+zip".into();
        payload.assurance = crate::assurance::Assurance::new(
            Capabilities::V0,
            0,
            Vec::new(),
            vec![Limitation::document(
                crate::assurance::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE,
                "every node here is an EPUB block, and an EPUB block has no ink box by \
                 construction — there is nothing to measure until something lays the publication \
                 out, and laying it out is invented pagination.",
            )],
        )
        .unwrap();
        DocumentRepresentation::seal(payload, geometry).unwrap()
    }

    /// **Every ODF level projects at its own depth, and every way of having no usable level
    /// projects as a paragraph.** The sibling of the XHTML test below, written at the same time as
    /// the arm it guards rather than after it — `heading_level`'s XHTML half shipped unguarded
    /// above level 1 and stayed that way for a release, invisible to a suite of 1380.
    #[test]
    fn every_odf_outline_level_projects_at_its_own_depth() {
        use crate::OdfBlockKind::Heading;
        let a = artifact_of(odf_repr_of(&[
            (Heading, Some(1)),
            (Heading, Some(2)),
            (Heading, Some(3)),
            (Heading, Some(4)),
            (Heading, Some(5)),
            (Heading, Some(6)),
        ]));
        assert_eq!(
            a.markdown,
            "# Text at level 1\n\n\
             ## Text at level 2\n\n\
             ### Text at level 3\n\n\
             #### Text at level 4\n\n\
             ##### Text at level 5\n\n\
             ###### Text at level 6\n"
        );
        assert!(a.coverage.balances());
        assert!(
            a.coverage.structural_erasures.is_empty(),
            "a heading that projected at its own depth flattened nothing: {:?}",
            a.coverage.structural_erasures
        );
    }

    /// The three ways an ODF block is not a heading this projection can write, each of which would
    /// be a false claim if it came out as `#`.
    #[test]
    fn an_odf_block_with_no_usable_level_projects_as_a_paragraph() {
        use crate::OdfBlockKind::{Heading, Paragraph};
        let a = artifact_of(odf_repr_of(&[
            // A `<text:h>` that stated no level. It is a heading, and its depth lives in
            // `styles.xml`, which the reader declares unread — so `#` would be level one on no
            // evidence.
            (Heading, None),
            // A level past the six `#` depths Markdown has. `#######` is not a heading.
            (Heading, Some(7)),
            (Heading, Some(300)),
            // A `<text:p>` is not a heading whatever attribute rides along on it.
            (Paragraph, Some(1)),
        ]));
        assert_eq!(
            a.markdown,
            "Text with no level\n\n\
             Text at level 7\n\n\
             Text at level 300\n\n\
             Text at level 1\n",
            "no `#` anywhere: each of these is a block this projection has the fact of and not a \
             depth it can honestly write"
        );
        assert!(a.coverage.balances());

        // **The silence ends here.** Before v2.4 all four of these flattened a declared heading
        // and the artifact said nothing at all; the `#` that was never written is not a dropped
        // character, so the character census cannot carry it and this second census must.
        assert_eq!(
            erasure(&a, HEADING_LEVEL_UNRESOLVED),
            1,
            "the `<text:h>` that stated no level"
        );
        assert_eq!(
            erasure(&a, HEADING_LEVEL_UNREPRESENTABLE),
            2,
            "levels 7 and 300 — one per block, and `0` would reach this arm too"
        );
        // And the paragraph is not a case: nothing was flattened, because a `<text:p>` was never
        // a heading. Two codes and two only, which is also the sort order a reader sees.
        let codes: Vec<&str> = a
            .coverage
            .structural_erasures
            .iter()
            .map(|e| e.code.as_str())
            .collect();
        assert_eq!(
            codes,
            vec![HEADING_LEVEL_UNREPRESENTABLE, HEADING_LEVEL_UNRESOLVED],
            "sorted by code, and the pair prints adjacent"
        );
    }

    /// **All six XHTML heading levels, and this is a table because a fixture cannot be one**
    /// (v2.2-S4).
    ///
    /// The PDF half of `heading_level` was guarded at every level from the day it shipped, by
    /// `a_heading_role_from_the_tree_projects_as_a_heading` — which is a hand-built
    /// representation for the reason it states: *"no fixture in either corpus carries a heading
    /// role"*. The XHTML half, added at v2.2-S0, got no such test. Its only coverage was one
    /// end-to-end assertion over `fixtures/office/book-spine/book.epub`, and that publication
    /// contains `<h1>` and nothing else.
    ///
    /// So five of the six arms were reached by nothing. **Measured rather than suspected**:
    /// replacing `"h2"`..`"h6"` with `None` and running the whole workspace failed **zero** of
    /// roughly 1 300 tests. Every `<h2>`–`<h6>` in every EPUB could have projected as a paragraph
    /// and the suite would have stayed green — 0.43.0's headline feature, silently half-delivered.
    ///
    /// A fixture cannot close this the way a table can. Covering six levels through a publication
    /// means six headings in a real EPUB, which is a fixture edit, a digest move and a golden
    /// move for a fact that has nothing to do with any of them. The end-to-end path is already
    /// proved at `h1` by `an_epubs_own_heading_element_projects_as_an_h_element`; what was missing
    /// is that the LEVEL follows the element, and that is a mapping, so it is tested as one.
    #[test]
    fn every_xhtml_heading_level_projects_at_its_own_depth() {
        let a = artifact_of(epub_repr_of(&["h1", "h2", "h3", "h4", "h5", "h6"]));
        assert_eq!(
            a.markdown,
            "# Text inside h1\n\n\
             ## Text inside h2\n\n\
             ### Text inside h3\n\n\
             #### Text inside h4\n\n\
             ##### Text inside h5\n\n\
             ###### Text inside h6\n",
            "each level projects at its own depth; before v2.2-S4 only the first was checked"
        );
        assert!(a.coverage.balances());
    }

    /// **The near misses, which are the other half of an exact match** (v2.2-S4).
    ///
    /// `xhtml_heading_level`'s doc comment says the match is exact and not a prefix test, and
    /// names `hgroup` as the reason. Nothing tested that either. XHTML is XML and therefore
    /// case-sensitive, so `H1` is a different element from `h1` and must not become a heading —
    /// and `h7` does not exist in any HTML specification.
    ///
    /// Each of these projects as a paragraph rather than as a guess, which is what the module
    /// header means by *"a heading is a heading because the document said so"*.
    #[test]
    fn an_element_that_merely_looks_like_a_heading_stays_a_paragraph() {
        for element in ["hgroup", "h7", "h0", "H1", "H2", "header", "hr", "h", "h11"] {
            let a = artifact_of(epub_repr_of(&[element]));
            assert_eq!(
                a.markdown,
                format!("Text inside {element}\n"),
                "`{element}` is not one of the six names HTML defines and must not project as a \
                 heading"
            );
            assert!(
                !a.markdown.starts_with('#'),
                "`{element}` produced a heading marker"
            );
        }
    }

    /// **A big font is not a heading where the document declares structure.** Rewritten from
    /// `a_big_font_is_not_a_heading` rather than deleted, because a deleted refusal test is a
    /// refusal nobody can see was reversed — and what decision #29 reversed is narrower than that
    /// name said (`docs/28-HEADINGS-SCOPE.md` §9).
    ///
    /// This projection consults no font size, and where the document declares structure the reader
    /// never sets its heading flag (decision #29's gate). So a 2400-centipoint run with no role and
    /// no flag is exactly what a big font on a tagged document reaches this function as, and it is
    /// a paragraph.
    #[test]
    fn a_big_font_is_not_a_heading_where_the_document_declares_structure() {
        let a = artifact_of(repr_of(&[("Chapter One", None)]));
        assert_eq!(a.markdown, "Chapter One\n");
        assert!(!a.markdown.contains('#'));
    }

    /// **...and it is one where the document declares none.** The same run, flagged by the reader,
    /// is a level-one heading — the flag, never the size, is what this reads — and the `# ` is
    /// syntax: the exporter's rendering of an inference, which no quote may include and invert.
    #[test]
    fn a_run_the_reader_read_as_a_heading_projects_as_one() {
        let a = artifact_of(with_inferred_headings(
            repr_of(&[("Chapter One", None), ("Body text", None)]),
            &[0],
        ));
        assert_eq!(a.markdown, "# Chapter One\n\nBody text\n");
        let hash = a.markdown.find("# Chapter").unwrap();
        assert!(!a.anchor_map.is_invertible(hash, hash + 11));
        let title = a.markdown.find("Chapter One").unwrap();
        assert!(a.anchor_map.is_invertible(title, title + 11));
        assert!(a.coverage.balances());
    }

    /// **A label is no heading either projection writes** (decision #47): a run the reader read at
    /// level 7, below every ranked level, projects as the paragraph it is, and the bold its font
    /// declares is what marks it; the levels a projection writes stop at six.
    #[test]
    fn a_label_projects_as_a_bold_paragraph_and_never_with_a_hash() {
        let base =
            with_inferred_headings(repr_of(&[("Loan terms", None), ("Body text", None)]), &[0]);
        for (level, md, tag) in [
            (7u8, "**Loan terms**\n\nBody text\n", "<p><strong>"),
            (6, "###### Loan terms\n\nBody text\n", "<h6>"),
        ] {
            let mut payload = base.payload().clone();
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[0].attributes {
                a.inferred_heading_level = Some(level);
                a.bold = true;
            }
            let repr = DocumentRepresentation::seal(payload, base.geometry().to_vec()).unwrap();
            let a = artifact_of(repr.clone());
            assert_eq!(a.markdown, md, "level {level}");
            assert!(a.coverage.balances());
            let profile = Profile::default();
            let h = crate::html::to_html(
                &repr,
                &profile.parser_version,
                &profile.profile_sha256().unwrap(),
                &profile.html_rule,
            )
            .expect("projects");
            assert!(h.html.contains(tag), "level {level}: {}", h.html);
        }
    }

    /// **A declared heading wins over the flag**, structurally: the reader never sets both, and
    /// were a hand-edited record to carry both, the document's own `/H2` is what projects.
    #[test]
    fn a_declared_level_wins_over_an_inferred_one() {
        let a = artifact_of(with_inferred_headings(
            repr_of(&[("Section", Some("H2"))]),
            &[0],
        ));
        assert_eq!(a.markdown, "## Section\n");
    }

    /// A role the document wrote that is not a heading stays a paragraph.
    #[test]
    fn a_non_heading_role_stays_a_paragraph() {
        let a = artifact_of(repr_of(&[("Just a para", Some("P"))]));
        assert_eq!(a.markdown, "Just a para\n");
    }

    /// The blank line between blocks is syntax, and the string it creates is not in the document.
    #[test]
    fn the_join_between_two_runs_is_syntax_and_is_not_quotable() {
        let a = artifact_of(repr_of(&[("First line", None), ("Second line", None)]));
        assert_eq!(a.markdown, "First line\n\nSecond line\n");
        let s = a.markdown.find("line\n\nSecond").unwrap();
        assert!(
            !a.anchor_map.is_invertible(s, s + "line\n\nSecond".len()),
            "the page drew no such string"
        );
    }

    /// A whitespace-only run contributes no Markdown and no dropped characters.
    #[test]
    fn a_whitespace_only_run_produces_nothing_and_loses_nothing_countable() {
        let a = artifact_of(repr_of(&[("Real text", None), ("   ", None)]));
        assert_eq!(a.markdown, "Real text\n");
        assert!(a.coverage.balances());
        // The three spaces ARE counted as dropped, in the collapse bucket, rather than vanishing.
        assert_eq!(a.coverage.source_chars_in_representation, 12);
        assert_eq!(a.coverage.source_chars_emitted, 9);
        assert_eq!(a.coverage.source_chars_dropped, 3);
    }

    /// **Collapsed whitespace is a named bucket, not a rounding.**
    #[test]
    fn collapsed_whitespace_is_counted_rather_than_absorbed() {
        let a = artifact_of(repr_of(&[("a   b", None)]));
        assert_eq!(a.markdown, "a b\n");
        assert!(a.coverage.balances());
        let b = a
            .coverage
            .dropped
            .iter()
            .find(|b| b.code == "whitespace-collapsed-v1")
            .expect("the two collapsed spaces are declared");
        assert_eq!(b.chars, 2);
    }

    /// **U+0000 is not written, and it is counted** (review 2026-09-26).
    ///
    /// CommonMark renders it as U+FFFD, so `A\0A` in a `source` segment reads as a string the node
    /// does not hold. Each writer that takes node text is reached: a block's own run, a run joined
    /// into its marked-content sequence, and a word closed up across a line.
    #[test]
    fn a_null_character_is_not_written_and_is_counted() {
        let nulls = |a: &MarkdownArtifact| {
            a.coverage
                .dropped
                .iter()
                .find(|b| b.code == NULL_CHARACTERS_NOT_PROJECTED)
                .map(|b| (b.chars, b.nodes))
        };

        let a = artifact_of(repr_of(&[("A\0\0A", None), ("B\0", None), ("C", None)]));
        assert_eq!(a.markdown, "AA\n\nB\n\nC\n");
        assert_eq!(nulls(&a), Some((3, 2)), "three removed, from two runs");
        assert_eq!(a.coverage.source_chars_emitted, 4);
        assert_eq!(a.coverage.dropped.len(), 1, "and nothing called whitespace");
        a.validate().expect("tiles and balances");

        let a = project_runs(&[
            ("Yarr", tagged_at(3), 7200, Some(1000), None),
            ("o\0w", tagged_at(3), 8200, Some(400), None),
        ]);
        assert_eq!(a.markdown, "Yarrow\n");
        assert_eq!(nulls(&a), Some((1, 1)));

        let a = artifact_of(repr_of_lines(&["hyph\0en-", "ated"]));
        assert_eq!(a.markdown, "hyphenated\n");
        assert_eq!(nulls(&a), Some((1, 1)));

        // A node dropped for its kind is counted whole in its own bucket, U+0000 and all — once.
        let repr = repr_of(&[("A", None), ("note\0", None)]);
        let mut payload = repr.payload().clone();
        payload.nodes[1].kind = NodeKind::Annotation;
        payload.nodes[1].attributes = NodeAttributes::Annotation(crate::AnnotationAttributes {
            subtype: "Text".into(),
            name: None,
            title: None,
            flags: Vec::new(),
            unrecognized_flag_bits: Vec::new(),
        });
        let a =
            artifact_of(DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap());
        assert_eq!(nulls(&a), None);

        assert_eq!(
            nulls(&artifact_of(simple_repr())),
            None,
            "none held, none declared"
        );
    }

    /// Every artifact this module builds validates, on every fixture shape above.
    #[test]
    fn every_projection_tiles_and_balances() {
        for specs in [
            vec![],
            vec![("Only one", None)],
            vec![("a", None), ("b", None), ("c", None)],
            vec![("Head", Some("H2")), ("Body", None)],
            vec![("  spaced  ", None), ("x\t\ty", None)],
            vec![("héllo wörld", None)],
        ] {
            let a = artifact_of(repr_of(&specs));
            a.validate().expect("tiles and balances");
            // Independently: the segments really do reconstruct the string.
            let mut rebuilt = String::new();
            for s in &a.anchor_map.segments {
                rebuilt.push_str(&a.markdown[s.start..s.end]);
            }
            assert_eq!(rebuilt, a.markdown, "{specs:?}");
        }
    }

    /// An empty representation projects to an empty document with an empty map — not to a stray
    /// newline nobody's text produced.
    #[test]
    fn an_empty_representation_projects_to_nothing() {
        let a = artifact_of(repr_of(&[]));
        assert_eq!(a.markdown, "");
        assert!(a.anchor_map.segments.is_empty());
        assert!(a.coverage.balances());
    }

    /// Byte identity across runs — standing rule 6.
    #[test]
    fn two_projections_of_one_representation_are_byte_identical() {
        let repr = repr_of(&[("Alpha", Some("H1")), ("Beta", None)]);
        let a = artifact_of(repr.clone()).to_canonical_bytes().unwrap();
        let b = artifact_of(repr).to_canonical_bytes().unwrap();
        assert_eq!(a, b);
    }

    /// **No node id is minted here.** Every id a segment names already exists upstream.
    #[test]
    fn the_projection_mints_no_identifiers() {
        let repr = repr_of(&[("One", None), ("Two", Some("H1"))]);
        let known: std::collections::BTreeSet<String> = repr
            .payload()
            .nodes
            .iter()
            .map(|n| n.id.as_str().to_string())
            .collect();
        let a = artifact_of(repr);
        for s in &a.anchor_map.segments {
            for id in &s.node_ids {
                assert!(known.contains(id), "{id} is not a representation node");
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // v1.1-S2 — the GFM table
    // ---------------------------------------------------------------------------------------

    /// The shape, and the one property that makes it a projection rather than a copy: **a cell's
    /// characters appear once**.
    #[test]
    fn a_table_projects_as_gfm_and_its_runs_are_not_also_paragraphs() {
        let a = artifact_of(repr_with_table(
            &["Name", "Q1", "Alpha", "10"],
            2,
            2,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[1]),
                cell(1, 0, &[2]),
                cell(1, 1, &[3]),
            ],
        ));
        assert_eq!(a.markdown, "| Name | Q1 |\n| --- | --- |\n| Alpha | 10 |\n");
        for text in ["Name", "Q1", "Alpha", "10"] {
            assert_eq!(
                a.markdown.matches(text).count(),
                1,
                "`{text}` must appear exactly once — a cell emitted as GFM AND as a paragraph \
                 would count one node's characters twice and the census would be arithmetic \
                 about a document nobody has"
            );
        }
        assert!(a.coverage.balances());
        assert_eq!(a.coverage.source_chars_emitted, 13);
    }

    /// The pipes, dashes and spaces are `syntax`; only the cell text is `source`.
    #[test]
    fn table_chrome_is_syntax_and_cell_text_is_source() {
        let a = artifact_of(repr_with_table(
            &["Name", "Q1", "Alpha", "10"],
            2,
            2,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[1]),
                cell(1, 0, &[2]),
                cell(1, 1, &[3]),
            ],
        ));

        let alpha = a.markdown.find("Alpha").unwrap();
        assert!(
            a.anchor_map.is_invertible(alpha, alpha + 5),
            "a quote copied out of a cell must invert to the run that drew it"
        );

        // `| Name | Q1 |` is a plausible-looking string that the page never drew: the document
        // painted ruling lines, not pipes.
        let row = a.markdown.find("| Name").unwrap();
        assert!(
            !a.anchor_map.is_invertible(row, row + "| Name | Q1 |".len()),
            "table chrome is not page text and must not ground as if it were"
        );
        let sep = a.markdown.find("---").unwrap();
        assert!(!a.anchor_map.is_invertible(sep, sep + 3));
    }

    /// **The merge, counted.** GFM has no colspan, so the covered slot comes out empty — and the
    /// artifact says how many slots that cost rather than leaving it to be noticed.
    #[test]
    fn a_merged_cell_is_expanded_and_the_lost_slots_are_counted() {
        let a = artifact_of(repr_with_table(
            &["Beta", "n/a"],
            2,
            3,
            &[
                cell(0, 0, &[0]),
                spanning(1, 0, 1, 3, &[1]),
                cell(0, 1, &[]),
                cell(0, 2, &[]),
            ],
        ));
        assert_eq!(
            a.markdown,
            "| Beta |  |  |\n| --- | --- | --- |\n| n/a |  |  |\n"
        );
        assert_eq!(
            erasure(&a, GFM_SPAN_SLOTS_UNREPRESENTABLE),
            2,
            "a 1x3 cell held three slots and GFM can say one; two were lost"
        );

        // The origin cell's text is still source, and still inverts.
        let at = a.markdown.find("n/a").unwrap();
        assert!(a.anchor_map.is_invertible(at, at + 3));
        assert!(a.coverage.balances());
    }

    /// **Row 0 is claimed as a header the document never declared** — once per table.
    #[test]
    fn the_delimiter_row_declares_the_header_it_asserts() {
        let a = artifact_of(repr_with_table(
            &["A", "B"],
            2,
            1,
            &[cell(0, 0, &[0]), cell(1, 0, &[1])],
        ));
        assert!(a.markdown.contains("\n| --- |\n"));
        assert_eq!(
            erasure(&a, GFM_ROW_ZERO_SEPARATOR),
            1,
            "counted once per TABLE, not once per cell in row 0: the erasure is one claim about \
             one table, and counting its cells would make a wide table look like a worse lie"
        );

        // Pinned: a three-column table still counts 1.
        let wide = artifact_of(repr_with_table(
            &["A", "B", "C"],
            1,
            3,
            &[cell(0, 0, &[0]), cell(0, 1, &[1]), cell(0, 2, &[2])],
        ));
        assert_eq!(erasure(&wide, GFM_ROW_ZERO_SEPARATOR), 1);
    }

    /// **Not where the record declares row 0 its header** (decision #169): the delimiter row then
    /// says what the document said, a hole beside its flagged cells included. A row 0 with a cell
    /// that is no header, or holding no cell, is still claimed; a table joined across pages is
    /// claimed by its first page's row 0; and not a byte of the Markdown moves.
    #[test]
    fn a_header_row_the_record_declares_is_no_erasure() {
        let flagged = |repr: &DocumentRepresentation, cells: &[(usize, usize)]| {
            edited(repr, &|p| {
                for &(t, k) in cells {
                    p.tables[t].cells[k].header = true;
                }
            })
        };
        let grid = repr_with_table(
            &["A", "B", "C", "D"],
            2,
            2,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[1]),
                cell(1, 0, &[2]),
                cell(1, 1, &[3]),
            ],
        );
        let plain = artifact_of(grid.clone());
        for (cells, count) in [
            (&[][..], 1),
            (&[0, 1][..], 0),
            (&[0, 1, 2, 3][..], 0),
            (&[0][..], 1),
            (&[0, 2][..], 1),
        ] {
            let cells: Vec<_> = cells.iter().map(|&k| (0, k)).collect();
            let a = artifact_of(flagged(&grid, &cells));
            assert_eq!(erasure(&a, GFM_ROW_ZERO_SEPARATOR), count, "{cells:?}");
            assert_eq!(a.markdown, plain.markdown, "{cells:?}");
            assert_eq!(a.anchor_map, plain.anchor_map, "{cells:?}");
        }
        let hole = repr_with_table(&["A", "B"], 3, 1, &[cell(1, 0, &[0]), cell(2, 0, &[1])]);
        let a = artifact_of(flagged(&hole, &[(0, 0), (0, 1)]));
        assert_eq!(
            erasure(&a, GFM_ROW_ZERO_SEPARATOR),
            1,
            "a row 0 holding no cell"
        );
        // A hole beside row 0's flagged cell is no cell of it, so row 0 is still declared.
        let hole = repr_with_table(
            &["B", "C", "D"],
            2,
            2,
            &[cell(0, 1, &[0]), cell(1, 0, &[1]), cell(1, 1, &[2])],
        );
        let a = artifact_of(flagged(&hole, &[(0, 0)]));
        assert_eq!(erasure(&a, GFM_ROW_ZERO_SEPARATOR), 0, "a hole in row 0");

        let joined = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        let plain = artifact_of(joined.clone());
        for (cells, count) in [
            (&[(0, 0), (0, 1)][..], 0),
            (&[(0, 0), (0, 1), (1, 0), (1, 1)][..], 0),
            (&[(1, 0), (1, 1)][..], 1),
        ] {
            let a = artifact_of(flagged(&joined, cells));
            assert_eq!(erasure(&a, TABLES_JOINED_ACROSS_PAGES), 1);
            assert_eq!(erasure(&a, GFM_ROW_ZERO_SEPARATOR), count, "{cells:?}");
            assert_eq!(a.markdown, plain.markdown, "{cells:?}");
        }
    }

    /// **Trailing empties stay.** Truncating them is the competitor erasure A14 names: a prettier
    /// table and a different document.
    #[test]
    fn an_empty_trailing_row_and_column_are_not_truncated() {
        let a = artifact_of(repr_with_table(
            &["Only"],
            3,
            3,
            &[
                cell(0, 0, &[0]),
                cell(0, 1, &[]),
                cell(0, 2, &[]),
                cell(1, 0, &[]),
                cell(1, 1, &[]),
                cell(1, 2, &[]),
                cell(2, 0, &[]),
                cell(2, 1, &[]),
                cell(2, 2, &[]),
            ],
        ));
        assert_eq!(
            a.markdown,
            "| Only |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |\n"
        );
        assert_eq!(
            a.markdown.lines().count(),
            4,
            "three declared rows plus the delimiter"
        );
    }

    /// A `|` in the document's own text is escaped, and **the escape is syntax while the pipe is
    /// source** — so a quote containing the pipe still inverts.
    #[test]
    fn a_pipe_in_cell_text_is_escaped_without_claiming_the_document_drew_the_backslash() {
        let a = artifact_of(repr_with_table(&["A|B"], 1, 1, &[cell(0, 0, &[0])]));
        assert_eq!(a.markdown, "| A\\|B |\n| --- |\n");

        let a_at = a.markdown.find("A\\|B").unwrap();
        assert!(
            a.anchor_map.is_invertible(a_at, a_at + 1),
            "the `A` is source"
        );
        let escaped = a_at + 1; // the backslash
        assert!(
            !a.anchor_map.is_invertible(escaped, escaped + 1),
            "the backslash is this exporter's; the page drew no such character"
        );
        assert!(
            a.anchor_map.is_invertible(escaped + 1, escaped + 2),
            "and the pipe it escapes is still the document's own character"
        );

        // The census counts the pipe once and the backslash never: three characters in, three out.
        assert_eq!(a.coverage.source_chars_emitted, 3);
        assert!(a.coverage.balances());

        // A literal backslash is escaped too, or GFM would read the pipe after it as live.
        let b = artifact_of(repr_with_table(&["A\\|B"], 1, 1, &[cell(0, 0, &[0])]));
        assert_eq!(b.markdown, "| A\\\\\\|B |\n| --- |\n");
        assert_eq!(b.coverage.source_chars_emitted, 4);
    }

    /// A run two cells both claim is emitted under the first, and the second claim is counted.
    ///
    /// Reachable: overlapping painted rectangles produce contested lattice faces, which is what
    /// `fixtures/engine/ruled-table-overlap` holds.
    #[test]
    fn a_run_claimed_by_two_cells_is_emitted_once_and_the_second_claim_is_counted() {
        let a = artifact_of(repr_with_table(
            &["Shared"],
            1,
            2,
            &[cell(0, 0, &[0]), cell(0, 1, &[0])],
        ));
        assert_eq!(a.markdown, "| Shared |  |\n| --- | --- |\n");
        assert_eq!(erasure(&a, GFM_CELL_RUN_CLAIMED_TWICE), 1);
        assert_eq!(
            a.coverage.source_chars_emitted, 6,
            "six characters in the representation and six in the Markdown — emitting the run in \
             both cells would report twelve"
        );
        assert!(a.coverage.balances());
    }

    /// A cell with nowhere to go keeps its **text** — it falls through to the linear pass — and
    /// loses only its place in the grid, which is what is counted.
    #[test]
    fn a_cell_outside_the_declared_grid_projects_as_a_paragraph_and_is_counted() {
        let a = artifact_of(repr_with_table(
            &["In", "Out"],
            1,
            1,
            &[cell(0, 0, &[0]), cell(0, 9, &[1])],
        ));
        assert_eq!(a.markdown, "| In |\n| --- |\n\nOut\n");
        assert_eq!(erasure(&a, GFM_CELL_NOT_PLACED), 1);
        assert!(a.coverage.balances());
        assert_eq!(a.coverage.source_chars_emitted, 5);
    }

    /// A table with no grid to draw projects nothing, keeps every character, and says so.
    #[test]
    fn a_table_with_no_columns_is_declared_rather_than_drawn() {
        let a = artifact_of(repr_with_table(&["Text"], 0, 0, &[cell(0, 0, &[0])]));
        assert_eq!(a.markdown, "Text\n", "the run still reaches the Markdown");
        assert_eq!(erasure(&a, GFM_TABLE_NOT_PROJECTED), 1);
        assert!(a.coverage.balances());
    }

    /// **Reading order, not table order.** The grid sits where its first run sits.
    #[test]
    fn a_table_is_emitted_at_its_first_run_rather_than_at_the_end() {
        let a = artifact_of(repr_with_table(
            &["Before", "Cell", "After"],
            1,
            1,
            &[cell(0, 0, &[1])],
        ));
        assert_eq!(a.markdown, "Before\n\n| Cell |\n| --- |\n\nAfter\n");
    }

    /// A table nobody wrote in has no position in reading order, so it goes after the text.
    #[test]
    fn a_table_enclosing_no_run_is_emitted_after_the_body() {
        let a = artifact_of(repr_with_table(
            &["Body"],
            1,
            2,
            &[cell(0, 0, &[]), cell(0, 1, &[])],
        ));
        assert_eq!(a.markdown, "Body\n\n|  |  |\n| --- | --- |\n");
        assert!(a.coverage.balances());
    }

    /// Two runs in one cell are joined by a space **this exporter chose**, so a quote spanning
    /// the join does not invert — exactly like the blank line between two paragraphs.
    #[test]
    fn two_runs_in_one_cell_are_joined_by_syntax() {
        let a = artifact_of(repr_with_table(
            &["Total", "due"],
            1,
            1,
            &[cell(0, 0, &[0, 1])],
        ));
        assert_eq!(a.markdown, "| Total due |\n| --- |\n");
        let join = a.markdown.find("Total due").unwrap();
        assert!(
            !a.anchor_map.is_invertible(join, join + "Total due".len()),
            "the detector concatenates these runs with nothing between them; the space here is \
             this exporter's and a quote spanning it is not a citation"
        );
        assert!(a.anchor_map.is_invertible(join, join + 5));
    }

    // ---------------------------------------------------------------------------------------
    // v1.1-S2 — lists, from the tree or not at all
    // ---------------------------------------------------------------------------------------

    /// The shape: the document's own `/Lbl` text survives beside the marker this exporter added.
    #[test]
    fn a_tagged_list_projects_as_list_items() {
        let a = artifact_of(repr_of_paths(&[
            ("1.", Some(&["Document", "L", "LI", "Lbl"])),
            ("First item", Some(&["Document", "L", "LI", "LBody"])),
            ("2.", Some(&["Document", "L", "LI", "Lbl"])),
            ("Second item", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(a.markdown, "- 1. First item\n- 2. Second item\n");

        // `- ` is syntax; `1.` is the document's own text and inverts.
        let marker = a.markdown.find("- 1.").unwrap();
        assert!(!a.anchor_map.is_invertible(marker, marker + 2));
        assert!(a.anchor_map.is_invertible(marker + 2, marker + 4));
        assert!(a.coverage.balances());
    }

    /// **A hyperlinked list item is still the item** (decision #202). Decision #184's wrapper set
    /// stopped at `/Link`, so a producer that wraps an item's text in one — a reference list whose
    /// author names are links, a list of links — had the item shredded into separate blocks
    /// instead of losing a bullet. `/Div` is **not** in the set and stays out: a census over 4,970
    /// public documents found it stopping the walk on no list item at all, where `/Link` stopped
    /// it on 969 runs in 9 documents.
    /// **A label split across runs opens an item per fragment, and that is older than
    /// decision #202** — recorded here because #202 widens which documents reach it.
    ///
    /// `list_role_at` reads a label's text across runs (decision #128), but `ListRole::continues`
    /// rejects any label run, so a second fragment opens a new item. Raised by CodeRabbit's review
    /// of PR 84 against the `/Lbl`+`/Link` path. The same shape **with no `/Link` at all** writes
    /// the same thing, which is the proof that `/Link` is not the cause: this test asserts the two
    /// are identical rather than asserting the output twice, so a future fix to either moves both
    /// or fails here. Recorded in `OPEN-WORK.md` §6.
    #[test]
    fn a_split_label_opens_an_item_per_fragment_with_or_without_a_link() {
        let linked = artifact_of(repr_of_paths(&[
            ("1", Some(&["Document", "L", "LI", "Lbl", "Link"])),
            ("2.", Some(&["Document", "L", "LI", "Lbl", "Link"])),
            ("Body", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        let plain = artifact_of(repr_of_paths(&[
            ("1", Some(&["Document", "L", "LI", "Lbl"])),
            ("2.", Some(&["Document", "L", "LI", "Lbl"])),
            ("Body", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(
            linked.markdown, plain.markdown,
            "a `/Link` around a split label must not change what the split costs; if these ever \
             differ, decision #202 has become the cause of something it only exposed"
        );
        assert_eq!(
            linked.markdown, "- 1\n- 2. Body\n",
            "the fragments of one label each open an item — wrong, pre-existing, and recorded in \
             OPEN-WORK.md §6 rather than fixed here"
        );

        // Two labels the document really does declare separately must stay two items.
        let two = artifact_of(repr_of_paths(&[
            ("1.", Some(&["Document", "L", "LI", "Lbl", "Link"])),
            ("One", Some(&["Document", "L", "LI", "LBody"])),
            ("2.", Some(&["Document", "L", "LI", "Lbl", "Link"])),
            ("Two", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(two.markdown, "- 1. One\n- 2. Two\n");
    }

    #[test]
    fn a_tagged_list_item_is_read_through_a_link() {
        let a = artifact_of(repr_of_paths(&[
            ("1.", Some(&["Document", "L", "LI", "Lbl"])),
            (
                "Robinson, S.",
                Some(&["Document", "L", "LI", "LBody", "Link"]),
            ),
            ("and others", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(
            a.markdown, "- 1. Robinson, S. and others\n",
            "before decision #202 the linked run stopped the walk, so the item came apart: the \
             label a bullet, the link a paragraph, the tail a second bullet"
        );
        assert!(a.coverage.balances());

        // The link carrying the whole body is one item too, with nothing beside it.
        let whole = artifact_of(repr_of_paths(&[(
            "https://example.invalid/a",
            Some(&["Document", "L", "LI", "LBody", "Link"]),
        )]));
        assert_eq!(whole.markdown, "- https://example.invalid/a\n");

        // What still stops the walk, and must: a role that states structure of its own. `/Div`
        // is refused on the census, not on taste — nothing measured puts an item's text under one.
        for role in ["Div", "TD", "Figure", "Sect"] {
            let other = artifact_of(repr_of_paths(&[(
                "Not an item",
                Some(&["Document", "L", "LI", "LBody", role]),
            )]));
            assert_eq!(
                other.markdown, "Not an item\n",
                "a run under /{role} inside a list item is not the item's own text"
            );
        }
    }

    /// Depth comes from **nested `/L`**, never from an indent or a bullet glyph.
    #[test]
    fn a_nested_list_indents_from_the_tree() {
        let a = artifact_of(repr_of_paths(&[
            ("Outer", Some(&["Document", "L", "LI", "LBody"])),
            (
                "Inner",
                Some(&["Document", "L", "LI", "LBody", "L", "LI", "LBody"]),
            ),
        ]));
        assert_eq!(a.markdown, "- Outer\n  - Inner\n");
    }

    /// **A second body run is a guess, and the artifact says how many it made.**
    #[test]
    fn a_second_body_run_joins_the_open_item_and_is_counted() {
        let a = artifact_of(repr_of_paths(&[
            ("3.", Some(&["Document", "L", "LI", "Lbl"])),
            ("Third item", Some(&["Document", "L", "LI", "LBody"])),
            ("continued", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(a.markdown, "- 3. Third item continued\n");
        assert_eq!(
            erasure(&a, GFM_LIST_ITEM_RUN_JOINS),
            1,
            "the label-to-body pairing is guaranteed by PDF 32000 and is NOT counted; the second \
             body run is the one the role path cannot distinguish from a sibling item"
        );

        // The label's own item is not a join.
        let paired = artifact_of(repr_of_paths(&[
            ("1.", Some(&["Document", "L", "LI", "Lbl"])),
            ("One", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(erasure(&paired, GFM_LIST_ITEM_RUN_JOINS), 0);
    }

    /// **Two bodies the file numbers are two items** (decision #128): sibling `/LI`s share one
    /// role path, and each `/LBody` its own object number. One body's runs stay one item, counted
    /// as the element's join rather than a guess, and a body still joins its own `/Lbl`.
    #[test]
    fn two_numbered_list_bodies_are_two_items() {
        let path = &["Document", "L", "LI", "LBody"];
        let body = |mcid, element| tagged_in(mcid, path, Some(element));
        let label = |mcid, element| tagged_in(mcid, &["Document", "L", "LI", "Lbl"], Some(element));
        let a = project_lines(&[
            ("• First", body(4, 2795), 7200, 7200, Some(1400), None),
            ("• Second", body(8, 2796), 7200, 5800, Some(1600), None),
        ]);
        assert_eq!(a.markdown, "- • First\n- • Second\n");
        assert_eq!(erasure(&a, GFM_LIST_ITEM_RUN_JOINS), 0);

        let one = project_lines(&[
            ("• First", body(4, 2795), 7200, 7200, Some(1400), None),
            ("continued", body(5, 2795), 7200, 5800, Some(1600), None),
        ]);
        assert_eq!(one.markdown, "- • First continued\n");
        assert_eq!(erasure(&one, GFM_LIST_ITEM_RUN_JOINS), 0);
        assert_eq!(erasure(&one, BLOCK_ELEMENT_RUN_JOINS), 1);

        // A body the file does not number stays the guess.
        let bare = tagged_in(5, path, None);
        let unnumbered = project_lines(&[
            ("• First", body(4, 2795), 7200, 7200, Some(1400), None),
            ("continued", bare, 7200, 5800, Some(1600), None),
        ]);
        assert_eq!(unnumbered.markdown, "- • First continued\n");
        assert_eq!(erasure(&unnumbered, GFM_LIST_ITEM_RUN_JOINS), 1);
        assert_eq!(erasure(&unnumbered, BLOCK_ELEMENT_RUN_JOINS), 0);

        let labelled = project_lines(&[
            ("1.", label(3, 2794), 7200, 7200, Some(400), None),
            ("First", body(4, 2795), 7800, 7200, Some(1000), None),
            ("2.", label(5, 2796), 7200, 5800, Some(400), None),
            ("Second", body(6, 2797), 7800, 5800, Some(1200), None),
        ]);
        assert_eq!(labelled.markdown, "- 1. First\n- 2. Second\n");
    }

    /// **A body that reads on goes on in the open item** (decision #128): a bullet a column break
    /// carried to the top of the next column, which a producer tagged as a new `/LBody`. Reading on
    /// is opening lowercase with no label of its own — `b)`, `ii.` drawn a glyph at a time, Word's
    /// `o` — set nowhere below the open run. Counted as the guess. Anything else is the next item:
    /// a body opening with a capital, a bullet, a number or a symbol font's bullet, wherever it is
    /// set, and a lowercase one on the next line down.
    #[test]
    fn a_body_that_reads_on_goes_on_in_the_open_item() {
        let body =
            |mcid, element| tagged_in(mcid, &["Document", "L", "LI", "LBody"], Some(element));
        let top = |first: &'static str, second: &'static str| {
            project_lines(&[
                (first, body(4, 95), 7200, 7200, Some(4000), None),
                (second, body(9, 100), 30000, 2000, Some(3000), None),
            ])
        };
        let a = top("\u{F02A} Observations made from", "a viewing platform.");
        assert_eq!(
            a.markdown,
            "- \u{F02A} Observations made from a viewing platform.\n"
        );
        assert_eq!(erasure(&a, GFM_LIST_ITEM_RUN_JOINS), 1);
        assert_eq!(erasure(&a, BLOCK_ELEMENT_RUN_JOINS), 0);

        for second in [
            "Harvesters shared",
            "\u{F02A} harvesters shared",
            "• harvesters",
            "o added examples",
            "2. second",
            "b) second",
            "[26] second",
        ] {
            assert_eq!(
                top("\u{F02A} First", second).markdown,
                format!("- \u{F02A} First\n- {second}\n"),
                "{second:?}"
            );
        }

        // A label drawn a glyph at a time is a label still.
        let glyphs = project_lines(&[
            ("i. First", body(4, 95), 7200, 7200, Some(1600), None),
            ("i", body(9, 100), 30000, 2000, Some(200), None),
            ("i.", body(9, 100), 30200, 2000, Some(300), None),
            ("second", body(9, 100), 31000, 2000, Some(1400), None),
        ]);
        assert_eq!(glyphs.markdown, "- i. First\n- ii. second\n");

        // On one baseline, a body opening with a capital is an item of its own.
        let beside = project_lines(&[
            ("First", body(4, 95), 7200, 7200, Some(2000), None),
            ("Second", body(9, 100), 30000, 7200, Some(2400), None),
        ]);
        assert_eq!(beside.markdown, "- First\n- Second\n");

        // Stepping down the page, numbered or reading on, each body is an item of its own.
        for (first, second) in [("1. alpha", "2. beta"), ("first item", "second item")] {
            let down = project_lines(&[
                (first, body(4, 95), 7200, 7200, Some(2000), None),
                (second, body(9, 100), 7200, 8600, Some(2400), None),
            ]);
            assert_eq!(down.markdown, format!("- {first}\n- {second}\n"));
        }
    }

    /// **A marker drawn in the `/LI` itself goes on into its body on its line**, as an `/Lbl` does
    /// (decision #128): `/LI`, `/Lbl` and `/LBody` each have a number of their own. Counted as the
    /// guess, since nothing pairs the two the way PDF 32000 pairs a label with its body. A body on
    /// the next line down is the next item.
    #[test]
    fn a_marker_drawn_in_the_item_goes_on_into_its_body() {
        let item = |mcid, element| tagged_in(mcid, &["Document", "L", "LI"], Some(element));
        let body =
            |mcid, element| tagged_in(mcid, &["Document", "L", "LI", "LBody"], Some(element));
        let a = project_lines(&[
            ("•", item(3, 2794), 7200, 7200, Some(400), None),
            ("First", body(4, 2795), 7800, 7200, Some(1000), None),
            ("•", item(5, 2796), 7200, 5800, Some(400), None),
            ("Second", body(6, 2797), 7800, 5800, Some(1200), None),
        ]);
        assert_eq!(a.markdown, "- • First\n- • Second\n");
        assert_eq!(erasure(&a, GFM_LIST_ITEM_RUN_JOINS), 2);

        // A baseline a few centipoints off is one line still, as `same_line` reads one.
        let skewed = project_lines(&[
            ("•", item(3, 2794), 7200, 7200, Some(400), None),
            ("First", body(4, 2795), 7800, 7210, Some(1000), None),
        ]);
        assert_eq!(skewed.markdown, "- • First\n");

        // A whole item drawn in the `/LI`, and the next item's body on the next line down.
        let next = project_lines(&[
            (
                "3. Approval of Minutes",
                item(3, 32),
                7200,
                25180,
                Some(9000),
                None,
            ),
            ("4.", body(4, 38), 7200, 28051, Some(800), None),
            (
                "Financial Report",
                body(5, 38),
                8400,
                28051,
                Some(7000),
                None,
            ),
        ]);
        assert_eq!(
            next.markdown,
            "- 3. Approval of Minutes\n- 4. Financial Report\n"
        );
    }

    /// A run outside the list closes it, and the next block is separated by a blank line.
    #[test]
    fn a_non_list_run_ends_the_list() {
        let a = artifact_of(repr_of_paths(&[
            ("Item", Some(&["Document", "L", "LI", "LBody"])),
            ("Paragraph", None),
            ("Item again", Some(&["Document", "L", "LI", "LBody"])),
        ]));
        assert_eq!(a.markdown, "- Item\n\nParagraph\n\n- Item again\n");
    }

    /// **No list without a tree** — the refusal L29 made about font sizes, which survives here for
    /// lists after decision #29 narrowed it for headings.
    #[test]
    fn an_untagged_bullet_is_not_a_list() {
        let a = artifact_of(repr_of(&[("\u{2022} Looks like a bullet", None)]));
        assert_eq!(a.markdown, "\u{2022} Looks like a bullet\n");
        assert!(
            !a.markdown.starts_with("- "),
            "a bullet glyph is a character the page drew, not a role it declared"
        );

        // And `/Lbl` outside a list — a table of contents entry, a note — is not one either.
        let toc = artifact_of(repr_of_paths(&[(
            "1.",
            Some(&["Document", "TOC", "TOCI", "Lbl"]),
        )]));
        assert_eq!(toc.markdown, "1.\n");
    }

    /// Every S2 shape tiles and balances, and the segments really do rebuild the string.
    #[test]
    fn every_block_projection_tiles_and_balances() {
        let cases = vec![
            repr_with_table(&["A", "B"], 1, 2, &[cell(0, 0, &[0]), cell(0, 1, &[1])]),
            repr_with_table(&["A|B"], 1, 1, &[cell(0, 0, &[0])]),
            repr_with_table(&["M"], 2, 2, &[spanning(0, 0, 2, 2, &[0])]),
            repr_with_table(&["x"], 2, 2, &[cell(0, 0, &[0])]),
            repr_with_table(&["p", "q"], 1, 1, &[cell(0, 0, &[1])]),
            repr_of_paths(&[
                ("1.", Some(&["Document", "L", "LI", "Lbl"])),
                ("a", Some(&["Document", "L", "LI", "LBody"])),
                ("b", Some(&["Document", "L", "LI", "LBody"])),
                ("tail", None),
            ]),
        ];
        for (i, repr) in cases.into_iter().enumerate() {
            let a = artifact_of(repr);
            a.validate().expect("tiles and balances");
            let mut rebuilt = String::new();
            for s in &a.anchor_map.segments {
                rebuilt.push_str(&a.markdown[s.start..s.end]);
            }
            assert_eq!(rebuilt, a.markdown, "case {i}");
            for s in &a.anchor_map.segments {
                match s.kind {
                    SegmentKind::Source => assert!(!s.node_ids.is_empty(), "case {i}"),
                    SegmentKind::Syntax => assert!(s.node_ids.is_empty(), "case {i}"),
                    SegmentKind::Proposed => {
                        panic!("case {i}: an engine-only record proposes nothing")
                    }
                }
            }
        }
    }

    /// **No id is minted for a cell either.** Every id a table segment names is a node upstream.
    #[test]
    fn a_cell_segment_names_a_node_that_already_exists() {
        let repr = repr_with_table(&["A", "B"], 1, 2, &[cell(0, 0, &[0]), cell(0, 1, &[1])]);
        let known: std::collections::BTreeSet<String> = repr
            .payload()
            .nodes
            .iter()
            .map(|n| n.id.as_str().to_string())
            .collect();
        let a = artifact_of(repr);
        let mut source_segments = 0;
        for s in &a.anchor_map.segments {
            for id in &s.node_ids {
                source_segments += 1;
                assert!(known.contains(id), "{id} is not a representation node");
            }
        }
        assert_eq!(source_segments, 2);
    }

    /// A parsed artifact re-runs both laws, so a hand-edited file cannot smuggle a hole past.
    #[test]
    fn a_hand_edited_artifact_is_refused_on_parse() {
        let a = artifact_of(simple_repr());
        let mut v: serde_json::Value =
            serde_json::from_slice(&a.to_canonical_bytes().unwrap()).unwrap();
        // Delete the trailing-newline segment: the map now covers 11 of 12 bytes.
        v["anchor_map"]["segments"].as_array_mut().unwrap().pop();
        let parsed: MarkdownArtifact = serde_json::from_value(v).expect("still parses as JSON");
        let err = parsed.validate().expect_err("but does not validate");
        assert!(format!("{err}").contains("tile the whole string"), "{err}");
    }

    // --------------------------------------------------------------------------------------
    // v2.2-S1 — block assembly
    // --------------------------------------------------------------------------------------

    /// A run whose declaration and geometry the test controls.
    ///
    /// [`text_node`] hard-codes `mcid: 0`, one baseline and one `origin_x`, which is right for
    /// every rule that came before and cannot express any of the cases below.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn placed_run(
        alloc: &mut IdAllocator,
        parent: &crate::ids::NodeId,
        ordinal: u32,
        text: &str,
        loc: Option<StructuralLocator>,
        x: i64,
        y: i64,
        advance: Option<i64>,
        region: Option<u32>,
    ) -> Node {
        Node {
            id: alloc.next(IdKind::Span).unwrap(),
            kind: NodeKind::TextRun,
            parent: parent.clone(),
            ordinal,
            text: text.into(),
            native_locator: NativeLocator::Pdf(PdfLocator {
                page: 1,
                origin_x: x,
                origin_y: y,
                advance,
            }),
            structural_locator: loc,
            derivation: DerivationClass::Extracted,
            attributes: NodeAttributes::TextRun(TextRunAttributes {
                read_beside: None,
                char_codes: text.bytes().map(u32::from).collect(),
                scalar_code_mismatch: false,
                synthesized: Vec::new(),
                findings: Vec::new(),
                font_id: "F1".into(),
                font_size: 2400,
                region,
                block: None,
                layout_unit: None,
                inferred_heading: false,
                inferred_heading_level: None,
                bold: false,
                italic: false,
                script: None,
                strikeout: false,
                underline: false,
                furniture: None,
                reading: None,
            }),
        }
    }

    /// An author's declaration: a `/P` element citing `mcid`, bound `Extracted`.
    pub(crate) fn tagged_at(mcid: i64) -> Option<StructuralLocator> {
        tagged_as(mcid, DerivationClass::Extracted)
    }

    /// An author's declaration under `path`, citing `mcid`, held by the block element numbered
    /// `element` where there is one (decision #84).
    pub(crate) fn tagged_in(
        mcid: i64,
        path: &[&str],
        element: Option<u32>,
    ) -> Option<StructuralLocator> {
        Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid,
                role_path: path.iter().map(|r| (*r).to_string()).collect(),
                standard_role_path: None,
                element_id: None,
                block_element: element.map(|object| crate::PdfObjectNumber {
                    object,
                    generation: 0,
                }),
                derivation: DerivationClass::Extracted,
            }
            .into(),
        ))
    }

    /// A tagged locator of either class (auto-tagging S3). `Computed` is the writer's `/Div`
    /// read back; the role path is the one the writer emits, so the builder is the shape the
    /// projections meet rather than an author's path with a class swapped in.
    pub(crate) fn tagged_as(mcid: i64, derivation: DerivationClass) -> Option<StructuralLocator> {
        let role = match derivation {
            DerivationClass::Computed => "Div",
            _ => "P",
        };
        Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid,
                role_path: vec!["Document".into(), role.into()],
                standard_role_path: None,
                element_id: None,
                block_element: None,
                derivation,
            }
            .into(),
        ))
    }

    type RunSpec<'a> = (
        &'a str,
        Option<StructuralLocator>,
        i64,
        Option<i64>,
        Option<u32>,
    );

    /// A run spec that also names the baseline it was drawn on (v2.2-S5).
    ///
    /// `RunSpec` pins every run at `origin_y = 7200`, which is why no test written before this
    /// slice could express a baseline difference — and why the fallback's refusal to cross one
    /// had no in-unit tripwire. `(text, locator, x, y, advance, region)`.
    pub(crate) type LineSpec<'a> = (
        &'a str,
        Option<StructuralLocator>,
        i64,
        i64,
        Option<i64>,
        Option<u32>,
    );

    pub(crate) fn project_runs(specs: &[RunSpec<'_>]) -> MarkdownArtifact {
        let lines: Vec<LineSpec<'_>> = specs
            .iter()
            .map(|(t, l, x, a, r)| (*t, l.clone(), *x, 7200, *a, *r))
            .collect();
        project_lines(&lines)
    }

    pub(crate) fn project_lines(specs: &[LineSpec<'_>]) -> MarkdownArtifact {
        artifact_of(repr_of_placed(specs))
    }

    /// The sealed representation [`project_lines`] projects — the runs, placed where the caller
    /// put them.
    ///
    /// Split out of `project_lines` for [`crate::locate`]'s tests, which need the representation
    /// and not the Markdown. A second builder beside this one would be a second answer to where
    /// the runs are, and the block rule reads nothing else.
    pub(crate) fn repr_of_placed(specs: &[LineSpec<'_>]) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = specs
            .iter()
            .enumerate()
            .map(|(i, (t, l, x, y, a, r))| {
                placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    t,
                    l.clone(),
                    *x,
                    *y,
                    *a,
                    *r,
                )
            })
            .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap()
    }

    fn blocks_of(a: &MarkdownArtifact) -> Vec<String> {
        a.markdown
            .split("\n\n")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// `repr` with the run at each index of `readings` read as that text (decision #54) —
    /// resealed, since a sealed record is not edited in place.
    pub(crate) fn with_readings(
        repr: DocumentRepresentation,
        readings: &[(usize, &str)],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for &(i, text) in readings {
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[i].attributes {
                a.reading = Some(crate::Reading {
                    text: text.into(),
                    synthesized: Vec::new(),
                });
            }
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// `שלום עולם` as a producer that resolved bidi draws it — `םלוע`, a space, `םולש`, left to
    /// right — in the order the right-to-left rule reads it, each run carrying its reading
    /// (decision #54). `gap` moves `שלום` and the space after it that much further right.
    pub(crate) fn line_read_right_to_left(gap: i64) -> DocumentRepresentation {
        with_readings(
            repr_of_placed(&[
                (
                    "\u{5DD}\u{5D5}\u{5DC}\u{5E9}",
                    None,
                    2500 + gap,
                    7200,
                    Some(1200),
                    None,
                ),
                (" ", None, 2200 + gap, 7200, Some(300), None),
                (
                    "\u{5DD}\u{5DC}\u{5D5}\u{5E2}",
                    None,
                    1000,
                    7200,
                    Some(1200),
                    None,
                ),
            ]),
            &[
                (0, "\u{5E9}\u{5DC}\u{5D5}\u{5DD}"),
                (1, " "),
                (2, "\u{5E2}\u{5D5}\u{5DC}\u{5DD}"),
            ],
        )
    }

    /// **A line read right to left is one block of its runs' readings** (decision #54): the run
    /// read next lies to the left of the one before it, so the joins along a drawn line would
    /// break between every two, and the stretch of ink the page drew joins them instead.
    #[test]
    fn a_line_read_right_to_left_projects_its_readings_as_one_block() {
        let a = artifact_of(line_read_right_to_left(0));
        assert_eq!(
            a.markdown,
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD}\n"
        );
        let named: Vec<&str> = a
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source)
            .map(|s| &a.markdown[s.start..s.end])
            .collect();
        assert_eq!(
            named,
            vec![
                "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
                "\u{5E2}\u{5D5}\u{5DC}\u{5DD}"
            ],
            "each run's bytes are its reading, a source segment of their own"
        );
    }

    /// **Two stretches of ink are two blocks**, read right to left or not: two cells set on one
    /// baseline stay apart.
    #[test]
    fn two_stretches_of_a_line_read_right_to_left_are_two_blocks() {
        let a = artifact_of(line_read_right_to_left(17_500));
        assert_eq!(
            blocks_of(&a),
            vec![
                "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
                "\u{5E2}\u{5D5}\u{5DC}\u{5DD}"
            ]
        );
    }

    /// **Two lines read right to left are two blocks**, as two drawn lines are: a stretch never
    /// reaches past its line's baseline, so the second line's run does not join the first line's
    /// though it starts, a line lower, where that one's ink ends.
    #[test]
    fn two_lines_read_right_to_left_are_two_blocks() {
        let word = "\u{5DD}\u{5D5}\u{5DC}\u{5E9}";
        let read = "\u{5E9}\u{5DC}\u{5D5}\u{5DD}";
        let repr = with_readings(
            repr_of_placed(&[
                (word, None, 1000, 7200, Some(1200), None),
                (word, None, 2200, 9600, Some(1200), None),
            ]),
            &[(0, read), (1, read)],
        );
        assert_eq!(blocks_of(&artifact_of(repr)), vec![read, read]);
    }

    /// **The grounding blocks hold the readings too**, one block for the line.
    #[test]
    fn a_line_read_right_to_left_is_one_geometric_block_of_its_readings() {
        let repr = line_read_right_to_left(0);
        let blocks = geometric_blocks(&repr.payload().nodes, &Default::default());
        assert_eq!(blocks.len(), 1);
        assert_eq!(
            blocks[0].text,
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD}"
        );
    }

    /// **Two runs of one word read right to left abut in a cell**: `אב`'s letters, drawn `א` then
    /// `ב` to its right and read `ב` first, join with no space.
    #[test]
    fn two_runs_of_one_stretch_read_right_to_left_abut() {
        let repr = with_readings(
            repr_of_placed(&[
                ("\u{5D1}", None, 1300, 7200, Some(300), None),
                ("\u{5D0}", None, 1000, 7200, Some(300), None),
            ]),
            &[(0, "\u{5D1}"), (1, "\u{5D0}")],
        );
        let nodes = &repr.payload().nodes;
        let pitch = pitch_reference(nodes);
        let stretches = read_stretches(nodes, &pitch);
        assert!(cell_runs_abut(&nodes[0], &nodes[1], &pitch, &stretches));
        assert!(
            read_stretches(&repr_of_placed(&[]).payload().nodes, &pitch).is_empty(),
            "no run read right to left, no stretch"
        );
    }

    /// **Plain body lines of one unit are one block, keeping their line breaks** (decision #109,
    /// `-v13`): a list set without markers still reads a line at a time, each break is syntax, and
    /// the join is counted. Another unit, or no unit, opens a block.
    #[test]
    fn body_lines_of_one_unit_are_one_block_keeping_their_line_breaks() {
        let repr = with_units(
            repr_of_lines(&["First line of", "the paragraph", "Next paragraph"]),
            &[Some(1), Some(1), Some(2)],
        );
        let a = artifact_of(repr);
        assert_eq!(
            a.markdown,
            "First line of\nthe paragraph\n\nNext paragraph\n"
        );
        assert!(a.coverage.balances());
        let at = a.markdown.find('\n').unwrap();
        assert!(
            !a.anchor_map.is_invertible(at, at + 1),
            "the break is syntax"
        );
        let joins = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == LAYOUT_UNIT_LINE_JOINS)
            .map_or(0, |e| e.count);
        assert_eq!(joins, 1);

        let unitless = artifact_of(repr_of_lines(&["First line of", "the paragraph"]));
        assert_eq!(unitless.markdown, "First line of\n\nthe paragraph\n");

        // Each page numbers its own units, so the next page's unit 1 is another unit.
        let one_page = repr_of_lines(&["Last line of a page", "First line of the next"]);
        let (mut nodes, mut pages) = (
            one_page.payload().nodes.clone(),
            one_page.payload().pages.clone(),
        );
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        alloc.next(IdKind::Page).unwrap();
        pages.push(PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 2,
            ..pages[0].clone()
        });
        nodes[1].parent = pages[1].id.clone();
        nodes[1].ordinal = 1;
        if let NativeLocator::Pdf(at) = &mut nodes[1].native_locator {
            at.page = 2;
        }
        let paged =
            DocumentRepresentation::seal(payload(nodes, pages), one_page.geometry().to_vec())
                .unwrap();
        assert_eq!(
            artifact_of(with_units(paged, &[Some(1), Some(1)])).markdown,
            "Last line of a page\n\nFirst line of the next\n"
        );
    }

    /// **A bold line keeps its own block** (decision #109): a title reads as one only there, so
    /// neither a bold line nor the plain line after it joins across their break.
    #[test]
    fn a_bold_line_is_not_joined_to_the_body_lines_of_its_unit() {
        let repr = with_units(
            with_styles(
                repr_of_lines(&["A title", "Its text", "goes on"]),
                &[0],
                &[],
            ),
            &[Some(1), Some(1), Some(1)],
        );
        assert_eq!(
            artifact_of(repr).markdown,
            "**A title**\n\nIts text\ngoes on\n"
        );
    }

    /// Runs of 24-point `F1`, each `(text, x, y, advance)`.
    fn overprint_of(runs: &[(&'static str, i64, i64, Option<i64>)]) -> DocumentRepresentation {
        let specs: Vec<LineSpec<'static>> = runs
            .iter()
            .map(|&(t, x, y, advance)| (t, None, x, y, advance, None))
            .collect();
        repr_of_placed(&specs)
    }

    /// How many of `nodes` [`overprinted_runs`] leaves out.
    fn copies_in(nodes: &[Node]) -> usize {
        overprinted_runs(
            nodes,
            &Default::default(),
            &Default::default(),
            &pitch_reference(nodes),
        )
        .len()
    }

    /// How many runs of `repr` [`overprinted_runs`] leaves out.
    fn left_out(repr: &DocumentRepresentation) -> usize {
        copies_in(&repr.payload().nodes)
    }

    /// **A run painted over a copy of itself is written once** (decision #110): the copy is counted,
    /// the census balances, and the block goes on from the copy kept.
    #[test]
    fn a_run_painted_over_a_copy_of_itself_is_written_once() {
        let a = artifact_of(overprint_of(&[
            ("The ", 7200, 7200, Some(1600)),
            ("The ", 7230, 7230, Some(1600)),
            ("The ", 7200, 7200, Some(1600)),
            ("end", 8800, 7200, Some(1200)),
            ("Next", 7200, 9600, Some(1600)),
        ]));
        assert_eq!(a.markdown, "The end\n\nNext\n");
        assert!(a.coverage.balances());
        let bucket = a
            .coverage
            .dropped
            .iter()
            .find(|b| b.code == OVERPRINTED_RUN_DROPPED)
            .expect("the copies are counted");
        assert_eq!((bucket.chars, bucket.nodes), (8, 2));
    }

    /// A copy's baseline lies within an eighth of a glyph of what it lies on, as does its start going
    /// right; going left the run's extent ends the reach. A third painting is read against the first.
    #[test]
    fn a_copy_lies_on_its_extent_within_an_eighth_of_a_glyph() {
        // 2400 over six characters: a glyph of 400, a reach of 50.
        let second = |x: i64, y: i64| {
            left_out(&overprint_of(&[
                ("Report", 7200, 7200, Some(2400)),
                ("Report", x, y, Some(2400)),
            ]))
        };
        assert_eq!(second(7250, 7250), 1);
        assert_eq!(second(7250, 7200), 1);
        assert_eq!(second(7251, 7200), 0);
        assert_eq!(second(6851, 7150), 1);
        assert_eq!(second(6850, 7200), 0);
        assert_eq!(second(7200, 7251), 0);
        assert_eq!(second(7200, 7149), 0);
        let three = overprint_of(&[
            ("Report", 7200, 7200, Some(2400)),
            ("Report", 7250, 7250, Some(2400)),
            ("Report", 7200, 7200, Some(2400)),
        ]);
        assert_eq!(left_out(&three), 2);
        assert_eq!(artifact_of(three).markdown, "Report\n");
    }

    /// **The two paintings' run boundaries may fall anywhere**, whichever is the finer, and a space
    /// inside a run or before its first letter is read past. The page that found it paints a title
    /// letter by letter and again with `u h` as one run, and leaving that run read `u h` as a word.
    #[test]
    fn a_copy_may_be_cut_into_other_runs_than_what_it_lies_on() {
        let finer_first = overprint_of(&[
            ("u", 7200, 7200, Some(400)),
            (" ", 7600, 7200, Some(200)),
            ("h", 7800, 7200, Some(400)),
            ("u h", 7200, 7200, Some(1000)),
        ]);
        assert_eq!(left_out(&finer_first), 1);
        let coarser_first = overprint_of(&[
            ("uh", 7200, 7200, Some(800)),
            ("u", 7200, 7200, Some(400)),
            ("h", 7600, 7200, Some(400)),
        ]);
        assert_eq!(left_out(&coarser_first), 2);
        let space_first = overprint_of(&[
            ("c", 7800, 7200, Some(400)),
            ("u", 8200, 7200, Some(400)),
            (" c", 7400, 7200, Some(800)),
            ("u", 8200, 7200, Some(400)),
        ]);
        assert_eq!(left_out(&space_first), 2);
    }

    /// **A run's extent ends where the next run on its baseline starts**, however far its font's
    /// stated advance runs: `THA` advances past the `T` set after it, so a second painting's `THA`
    /// would read `THAT` under it. The same two `l`s under a tight step are two copies, not one over
    /// `ll`.
    #[test]
    fn a_run_s_extent_ends_at_the_next_run_on_its_baseline() {
        let tha = [
            ("THA", 38043, 7200, Some(2761)),
            ("T", 40655, 7200, Some(821)),
        ];
        let twice: Vec<_> = tha.iter().chain(&tha).copied().collect();
        assert_eq!(left_out(&overprint_of(&twice)), 2);
        let ll = [("l", 7200, 7200, Some(490)), ("l", 7440, 7200, Some(490))];
        let twice: Vec<_> = ll.iter().chain(&ll).copied().collect();
        assert_eq!(left_out(&overprint_of(&twice)), 2);
        // A step of a third of the advance is the next glyph, and one under it is not.
        let stepped = |step: i64| {
            let line = [
                ("ab", 7200, 7200, Some(900)),
                ("c", 7200 + step, 7200, Some(300)),
            ];
            let twice: Vec<_> = line.iter().chain(&line).copied().collect();
            left_out(&overprint_of(&twice))
        };
        assert_eq!(stepped(300), 2);
        assert_eq!(stepped(299), 0);
    }

    /// A glyph is the run's own width where the font's measure is wider: narrow runs among wide
    /// ones reach an eighth of their own width, and no further.
    #[test]
    fn a_narrow_run_reaches_an_eighth_of_its_own_width() {
        let second = |x: i64| {
            left_out(&overprint_of(&[
                ("mm", 7200, 2400, Some(1600)),
                ("mm", 7200, 4800, Some(1600)),
                ("mm", 7200, 9600, Some(1600)),
                ("ii", 7200, 7200, Some(400)),
                ("ii", x, 7200, Some(400)),
            ]))
        };
        assert_eq!(second(7225), 1);
        assert_eq!(second(7226), 0);
    }

    /// **A lone character counts only beside another copy**: text set over other text can land a
    /// letter on its twin by chance, and a whole word is not chance.
    #[test]
    fn a_lone_letter_on_its_twin_stands_and_a_lone_copy_beside_another_does_not() {
        let chance = overprint_of(&[
            ("r", 7200, 7200, Some(400)),
            ("x", 7600, 7200, Some(400)),
            ("z", 6800, 7200, Some(400)),
            ("r", 7200, 7200, Some(400)),
            ("y", 7600, 7200, Some(400)),
        ]);
        assert_eq!(left_out(&chance), 0);
        let word = overprint_of(&[
            ("ro", 7200, 7200, Some(800)),
            ("z", 6800, 7200, Some(400)),
            ("ro", 7200, 7200, Some(800)),
            ("y", 8000, 7200, Some(400)),
        ]);
        assert_eq!(left_out(&word), 1);
    }

    /// **The first painting stands**, bold or not: a measured preference for a bold copy gained no
    /// page and cost four.
    #[test]
    fn the_first_painting_stands() {
        let copies = [("Report", 7200, 7200, Some(2400)); 2];
        let a = artifact_of(with_styles(overprint_of(&copies), &[1], &[]));
        assert_eq!(a.markdown, "Report\n");
        let a = artifact_of(with_styles(overprint_of(&copies), &[0], &[]));
        assert_eq!(a.markdown, "**Report**\n");
    }

    /// **Neighbours are not copies, however tight**: a font's stated advance can run past the next
    /// glyph, as `celle`'s two `l`s stand 240 apart under an advance of 490, and `https://`'s second
    /// `/` follows a run whose last `/` is estimated close by. A run stretched across a table's row
    /// reaches no further than its font, so the same row below it is not a copy. And a page of one
    /// letter painted twice finds every twin, however many there are.
    #[test]
    fn neighbours_are_not_copies_and_no_twin_is_too_far_back() {
        let ll = overprint_of(&[("l", 7200, 7200, Some(490)), ("l", 7440, 7200, Some(490))]);
        assert_eq!(left_out(&ll), 0);
        let xx = overprint_of(&[
            ("l", 7200, 7200, Some(490)),
            ("l", 7440, 7200, Some(490)),
            ("l", 7680, 7200, Some(490)),
        ]);
        assert_eq!(left_out(&xx), 0, "no copy beside it, and none is a copy");
        let slash = overprint_of(&[
            ("tps:/", 18170, 7200, Some(2544)),
            ("/", 20374, 7200, Some(735)),
        ]);
        assert_eq!(left_out(&slash), 0);
        let rows = overprint_of(&[
            ("1 2", 7200, 7200, Some(30000)),
            ("1 2", 7200, 8400, Some(30000)),
            ("one", 7200, 12000, Some(900)),
            ("two", 7200, 14400, Some(900)),
            ("six", 7200, 16800, Some(900)),
        ]);
        assert_eq!(left_out(&rows), 0);

        let spots = (0..2000).map(|i| ("e", 7200 + (i % 100) * 500, 7200 + (i / 100) * 1200));
        let spots: Vec<(&'static str, i64, i64)> = spots.collect();
        let twice: Vec<_> = spots
            .iter()
            .chain(&spots)
            .map(|&(t, x, y)| (t, x, y, Some(400)))
            .collect();
        assert_eq!(left_out(&overprint_of(&twice)), 2000);
    }

    /// A run is read against 1024 characters painted under it and no more.
    #[test]
    fn a_run_is_read_against_1024_characters() {
        let copies = |text: &'static str| {
            let advance = Some(100 * text.len() as i64);
            left_out(&overprint_of(&[
                (text, 7200, 7200, advance),
                (text, 7200, 7200, advance),
            ]))
        };
        assert_eq!(copies("x".repeat(1024).leak()), 1);
        assert_eq!(copies("x".repeat(1025).leak()), 0);
    }

    /// **A copy is in its font, at its size, on its page**: the same word at the same place in
    /// another font, at another size or on the next page is the page's own text.
    #[test]
    fn a_copy_is_in_its_font_at_its_size_on_its_page() {
        let base = overprint_of(&[
            ("Report", 7200, 7200, Some(2400)),
            ("Report", 7200, 30000, Some(2400)),
            ("Report", 7200, 7200, Some(2400)),
            ("Report", 7200, 40000, Some(2400)),
        ]);
        let changed = |change: &dyn Fn(&mut TextRunAttributes)| {
            let mut nodes = base.payload().nodes.clone();
            for node in &mut nodes[2..] {
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    change(a);
                }
            }
            copies_in(&nodes)
        };
        assert_eq!(changed(&|_| {}), 1);
        assert_eq!(changed(&|a| a.font_id = "F2".into()), 0);
        assert_eq!(changed(&|a| a.font_size = 1200), 0);

        let mut nodes = base.payload().nodes.clone();
        for node in &mut nodes[2..] {
            if let NativeLocator::Pdf(at) = &mut node.native_locator {
                at.page = 2;
            }
        }
        assert_eq!(copies_in(&nodes), 0);
    }

    /// **What a run lies on is read by place**, across baselines within its reach, whichever baseline
    /// holds which part.
    #[test]
    fn what_a_copy_lies_on_is_read_by_place_across_baselines() {
        let across = overprint_of(&[
            ("Re", 7200, 7230, Some(800)),
            ("port", 8000, 7200, Some(1600)),
            ("Report", 7200, 7200, Some(2400)),
        ]);
        assert_eq!(left_out(&across), 1);
    }

    /// The next run ends a run's extent only on its baseline: a line below that starts inside the
    /// run's width leaves the run its whole extent.
    #[test]
    fn the_next_line_does_not_end_a_run_s_extent() {
        let copies = overprint_of(&[
            ("Report", 7200, 7200, Some(2400)),
            ("Report", 7200, 7200, Some(2400)),
            ("Next", 8400, 9600, Some(1600)),
        ]);
        assert_eq!(left_out(&copies), 1);
    }

    /// A blank run is no copy, so a lone letter on its twin stands beside one.
    #[test]
    fn a_blank_run_is_no_copy_beside_a_lone_letter() {
        let spaced = overprint_of(&[
            ("r", 7200, 7200, Some(400)),
            ("x", 7600, 7200, Some(400)),
            ("r", 7200, 7200, Some(400)),
            (" ", 8000, 7200, Some(400)),
        ]);
        assert_eq!(left_out(&spaced), 0);
    }

    /// A table's runs are its cells' to place: two cells of one text set where a table's runs may
    /// overlap keep their text.
    #[test]
    fn a_table_s_runs_are_not_read_as_copies() {
        let repr = repr_with_table(
            &["Same", "Same"],
            1,
            2,
            &[cell(0, 0, &[0]), cell(0, 1, &[1])],
        );
        let a = artifact_of(repr);
        assert_eq!(a.markdown.matches("Same").count(), 2, "{}", a.markdown);
    }

    /// A word's tail is not its head's copy: the copy is left out, and the hyphen stays rather than
    /// closing up over it.
    #[test]
    fn a_copy_is_no_tail_of_the_word_it_copies() {
        let a = artifact_of(overprint_of(&[
            ("develop-", 7200, 7200, Some(3200)),
            ("develop-", 7200, 7230, Some(3200)),
            ("ment", 7200, 9600, Some(1600)),
        ]));
        assert_eq!(a.markdown, "develop-\n\nment\n");
        assert!(a.coverage.balances());
    }

    /// Runs of one layout unit, each `(text, x, y)` at 200 units a character, with `scripts` set.
    pub(crate) fn unit_with_scripts(
        runs: &[(&'static str, i64, i64)],
        scripts: &[(usize, crate::Script)],
    ) -> DocumentRepresentation {
        let specs: Vec<LineSpec<'static>> = runs
            .iter()
            .map(|&(t, x, y)| (t, None, x, y, Some(200 * t.chars().count() as i64), None))
            .collect();
        let units = vec![Some(1); specs.len()];
        with_scripts(with_units(repr_of_placed(&specs), &units), scripts)
    }

    /// **A raised or lowered mark stays on its line** (decision #131): the run before it and the
    /// run after it go on along the line with no break, and with one space where the page drew
    /// one — in a run's text, or a gap a word gap wide. A line that a mark closes, or that opens on
    /// one, still breaks, and the join is counted as the line break it replaces was.
    #[test]
    fn a_mark_set_on_a_line_stays_on_it() {
        use crate::Script::{Subscript, Superscript};
        let md = |runs: &[(&'static str, i64, i64)], scripts: &[(usize, crate::Script)]| {
            artifact_of(unit_with_scripts(runs, scripts))
        };
        let a = md(
            &[
                ("The rate of interest", 7200, 8600),
                ("1", 11200, 8350),
                (" was revised", 11400, 8600),
                ("Next line", 7200, 10000),
            ],
            &[(1, Superscript)],
        );
        assert_eq!(
            a.markdown,
            "The rate of interest<sup>1</sup> was revised\nNext line\n"
        );
        assert!(a.coverage.balances());
        let joins = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == LAYOUT_UNIT_LINE_JOINS)
            .map_or(0, |e| e.count);
        assert_eq!(joins, 3);

        // A gap a word gap wide is a space the page drew.
        let a = md(
            &[("interest", 7200, 8600), ("1", 9400, 8450)],
            &[(1, Superscript)],
        );
        assert_eq!(a.markdown, "interest <sup>1</sup>\n");

        // A mark closing a line, and a subscript inside a word.
        let a = md(
            &[
                ("notification.", 7200, 8600),
                ("1", 9800, 8450),
                ("H", 7200, 10000),
                ("2", 7400, 10100),
                ("O", 7600, 10000),
            ],
            &[(1, Superscript), (3, Subscript)],
        );
        assert_eq!(a.markdown, "notification.<sup>1</sup>\nH<sub>2</sub>O\n");

        // A mark opening a line, flush with the line above or set in from it.
        let a = md(
            &[
                ("one.", 7200, 8600),
                ("2", 7200, 9850),
                ("Second", 7400, 10000),
                ("continuation flush left", 7200, 11400),
                ("3", 7400, 12250),
                ("Third", 7600, 12400),
            ],
            &[(1, Superscript), (4, Superscript)],
        );
        assert_eq!(
            a.markdown,
            "one.\n<sup>2</sup>Second\ncontinuation flush left\n<sup>3</sup>Third\n"
        );

        // A mark with no reach to read: the next line still opens left of it. And a space drawn
        // as a run of its own, however narrow, is a space.
        let of = |specs: &[LineSpec<'static>], mark: usize| {
            let units = vec![Some(1); specs.len()];
            let repr = with_units(repr_of_placed(specs), &units);
            artifact_of(with_scripts(repr, &[(mark, Superscript)])).markdown
        };
        assert_eq!(
            of(
                &[
                    ("notification.", None, 7200, 8600, Some(2600), None),
                    ("1", None, 9800, 8450, None, None),
                    ("issued", None, 7200, 10000, Some(1200), None),
                ],
                1
            ),
            "notification.<sup>1</sup>\nissued\n"
        );
        assert_eq!(
            of(
                &[
                    ("x", None, 7200, 8600, Some(200), None),
                    (" ", None, 7400, 8600, Some(0), None),
                    ("2", None, 7400, 8450, Some(200), None),
                ],
                2
            ),
            "x <sup>2</sup>\n"
        );
        assert_eq!(
            of(
                &[
                    ("x ", None, 7200, 8600, Some(400), None),
                    ("2", None, 7600, 8450, Some(200), None),
                ],
                1
            ),
            "x <sup>2</sup>\n"
        );

        // A mark in a unit of its own, as a footnote's below the text, keeps its block.
        let specs: [LineSpec<'static>; 2] = [
            ("1", None, 7200, 70800, Some(200), None),
            ("Notification", None, 7400, 70900, Some(2400), None),
        ];
        let repr = with_units(repr_of_placed(&specs), &[Some(1), Some(2)]);
        assert_eq!(
            artifact_of(with_scripts(repr, &[(0, Superscript)])).markdown,
            "<sup>1</sup>\n\nNotification\n"
        );

        // A line set at a size of its own has no measure to read its reach by: a mark opening the
        // next line, set right of where it starts and within a glyph of its baseline, is drawn
        // over it, not after it.
        let sized = |repr: DocumentRepresentation, at: usize, size: i64| {
            let mut payload = repr.payload().clone();
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[at].attributes {
                a.font_size = size;
            }
            artifact_of(DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap())
        };
        let repr = unit_with_scripts(
            &[
                ("A line set at a size of its own", 7200, 8600),
                ("2", 7600, 8750),
                ("Line opening", 7800, 8900),
            ],
            &[(1, Superscript)],
        );
        assert_eq!(
            sized(repr, 0, 2500).markdown,
            "A line set at a size of its own\n<sup>2</sup>Line opening\n"
        );
        // A mark at a size of its own goes on to a run drawn past the whole of its advance.
        let repr = unit_with_scripts(
            &[
                ("The rate of interest", 7200, 8600),
                ("1", 11200, 8450),
                (" was revised", 11400, 8600),
            ],
            &[(1, Superscript)],
        );
        assert_eq!(
            sized(repr, 1, 1400).markdown,
            "The rate of interest<sup>1</sup> was revised\n"
        );
        // A page that sets `Tf` 1 and its size in the text matrix: the em is the glyphs' own.
        let repr = unit_with_scripts(
            &[
                ("The rate of interest", 7200, 8600),
                ("1", 11200, 8450),
                (" was revised", 11400, 8600),
            ],
            &[(1, Superscript)],
        );
        let mut payload = repr.payload().clone();
        for node in &mut payload.nodes {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.font_size = 100;
            }
        }
        let repr = DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap();
        assert_eq!(
            artifact_of(repr).markdown,
            "The rate of interest<sup>1</sup> was revised\n"
        );

        // A mark within a glyph of a line's baseline, drawn back over its ink, is not after it.
        assert_eq!(
            md(
                &[("continuation flush left", 7200, 8600), ("3", 7400, 8750)],
                &[(1, Superscript)]
            )
            .markdown,
            "continuation flush left\n<sup>3</sup>\n"
        );
        // A glyph set below another and just right of it is two glyphs or more off its line.
        assert_eq!(
            md(&[("H", 7200, 8600), ("2", 7400, 9800)], &[(1, Subscript)]).markdown,
            "H\n<sub>2</sub>\n"
        );
        // An index set under a power, at its x, is drawn over it, not after it.
        assert_eq!(
            md(
                &[("S", 7200, 8600), ("n", 7400, 8500), ("i", 7400, 8650)],
                &[(1, Superscript), (2, Subscript)]
            )
            .markdown,
            "S<sup>n</sup>\n<sub>i</sub>\n"
        );
    }

    /// **A raised mark holds its line on an untagged page even where a run is bold** (decision
    /// #186). Decision #131 kept a mark on its line on a page that declares no structure, and
    /// #185 did the same inside a tagged element; between them sat a page that declares no
    /// structure *and* sets one of the three runs bold, where the mark still broke its line.
    ///
    /// Two causes, as in #185, and either alone still breaks it:
    ///
    /// 1. [`script_continues`] asked [`body_line_continues`], whose unit filter excludes **bold**,
    ///    so a bold run could not be half of a mark pair. That filter is about whether two *lines*
    ///    are one block — a bold line keeps its own, decision #47's label tier — and these two runs
    ///    are one line with a mark off its baseline. [`mark_pair_shares_a_unit`] dropped the bold
    ///    clause here; decision #200 dropped the heading one too, for the same kind of reason.
    /// 2. `script_continues`'s own `glyph` read **0** where [`pitch_reference`] had no entry, which
    ///    collapsed the two-glyph bound to zero. Here *all three* runs can be the only one in their
    ///    `(font, size)` pair — bold digits, a smaller raised cut, a plain clause — so unlike #185
    ///    there is no measured neighbour to borrow from, and the glyph is measured from the run's
    ///    own advance over the codes it draws.
    ///
    /// The last case below is the guard that this did not reach decision #109: two bold body lines
    /// with no mark between them are still two blocks.
    #[test]
    fn a_raised_mark_on_an_untagged_page_holds_a_bold_line() {
        let page = |specs: &[LineSpec<'static>],
                    scripts: &[(usize, crate::Script)],
                    fonts: &[(usize, &'static str, i64)],
                    bold: &[usize]| {
            let repr = with_scripts(
                with_units(repr_of_placed(specs), &vec![Some(1); specs.len()]),
                scripts,
            );
            let mut payload = repr.payload().clone();
            for (i, node) in payload.nodes.iter_mut().enumerate() {
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.bold = bold.contains(&i);
                    if let Some((_, id, size)) = fonts.iter().find(|(k, _, _)| *k == i) {
                        a.font_id = (*id).into();
                        a.font_size = *size;
                    }
                }
            }
            artifact_of(DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap())
        };
        let clause = " from Example Board with 58% aggregate.";
        let runs: &[LineSpec<'static>] = &[
            ("12", None, 7200, 9200, Some(1223), None),
            ("th", None, 8423, 8800, Some(584), None),
            (clause, None, 9007, 9200, Some(20665), None),
        ];
        let sup = &[(1, crate::Script::Superscript)];

        // Only the digits bold, and every run the only one in its own face: the shape that needed
        // both causes closed.
        let a = page(
            runs,
            sup,
            &[(0, "F2", 1100), (1, "F3", 800), (2, "F1", 1100)],
            &[0],
        );
        assert_eq!(
            a.markdown, "**12**<sup>th</sup> from Example Board with 58% aggregate.\n",
            "the mark and the clause after it were stranded on blocks of their own"
        );
        assert!(a.coverage.balances());

        // All three bold, one face each.
        let a = page(
            runs,
            sup,
            &[(0, "F2", 1100), (1, "F2", 800), (2, "F2", 1100)],
            &[0, 1, 2],
        );
        assert_eq!(
            a.markdown, "**12<sup>th</sup>** **from Example Board with 58% aggregate.**\n",
            "one line; the two spans are a cosmetic limit, not a break"
        );

        // Nothing bold — decision #131's own case, unchanged.
        let a = page(
            runs,
            sup,
            &[(0, "F1", 1100), (1, "F3", 800), (2, "F1", 1100)],
            &[],
        );
        assert_eq!(
            a.markdown,
            "12<sup>th</sup> from Example Board with 58% aggregate.\n"
        );

        // **Decision #109 is untouched**: two bold body lines of one unit, no mark between them,
        // are still two blocks. `body_line_continues` keeps its bold clause; only the mark pair
        // stopped asking it.
        let a = page(
            &[
                ("Loan terms", None, 7200, 9200, Some(4000), None),
                ("Interest only", None, 7200, 8000, Some(5000), None),
            ],
            &[],
            &[(0, "F2", 1100), (1, "F2", 1100)],
            &[0, 1],
        );
        assert_eq!(a.markdown, "**Loan terms**\n\n**Interest only**\n");
    }

    /// **A mark holds its line inside an inferred heading too** (decision #200).
    ///
    /// Decision #131 excluded a heading run from a mark pair, on the reading that a mark set
    /// beside a heading shares the heading's unit and is no line of it, and decision #186 kept that
    /// exclusion while dropping the bold one. The effect was never a mark kept off a heading: the
    /// **heading was cut in two**, and the lone caller became a heading of its own.
    ///
    /// The ground truth joins the caller to the heading's own text — opendataloader-bench
    /// `01030000000199` heads a section `Upstage universal OCR model E2E performance evaluation1`,
    /// caller and all, where this engine wrote `## evaluation` and then a spurious `### 1`.
    ///
    /// The caller reads as a bare `1` rather than `<sup>1</sup>` because **a heading opens no
    /// span** — `emphasis_stops_at_headings_cells_and_blocks` has pinned that since decision #154,
    /// and nothing here changes it. Which is also the shape the ground truth writes: `evaluation1`,
    /// not `evaluation<sup>1</sup>`.
    ///
    /// The second case is the guard: two heading lines with no mark between them are still two
    /// headings, so this did not weld a heading onto the one below it.
    #[test]
    fn a_raised_mark_holds_an_inferred_headings_line() {
        let page = |specs: &[LineSpec<'static>],
                    scripts: &[(usize, crate::Script)],
                    headings: &[usize],
                    units: &[Option<u32>]| {
            let repr = with_scripts(with_units(repr_of_placed(specs), units), scripts);
            let mut payload = repr.payload().clone();
            for (i, node) in payload.nodes.iter_mut().enumerate() {
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.inferred_heading = headings.contains(&i);
                    a.bold = headings.contains(&i);
                }
            }
            artifact_of(DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap())
        };

        // `Results` / a raised `1` / ` and Discussion`, the caller inside the heading.
        let one: &[LineSpec<'static>] = &[
            ("Results", None, 7200, 9200, Some(5057), None),
            ("1", None, 12257, 9600, Some(389), None),
            (" and Discussion", None, 12646, 9200, Some(10400), None),
        ];
        let a = page(
            one,
            &[(1, crate::Script::Superscript)],
            &[0, 2],
            &[Some(1), Some(1), Some(1)],
        );
        assert_eq!(
            a.markdown, "# Results1 and Discussion\n",
            "the caller cut the heading in two"
        );
        assert!(a.coverage.balances());

        // The guard: two heading lines in **units of their own** and no mark between them are
        // still two headings. Two headings in ONE unit are a wrapped heading and do join, which is
        // decision #38's layout unit doing its job and is not what this test is about.
        let two: &[LineSpec<'static>] = &[
            ("Results", None, 7200, 9200, Some(5057), None),
            ("Discussion", None, 7200, 8800, Some(7000), None),
        ];
        let b = page(two, &[], &[0, 1], &[Some(1), Some(2)]);
        assert_eq!(
            b.markdown, "# Results\n\n# Discussion\n",
            "two heading lines were welded into one"
        );
    }

    /// **A raised mark holds its line where the page declares its own structure** (decision
    /// #185), the tagged-path counterpart to [`a_mark_set_on_a_line_stays_on_it`]. Decision #131
    /// settled the untagged path; [`sequence_join`]'s same-element branch had two separate holes
    /// that broke an element mid-line at a raised mark, and each needs its own case because
    /// either one alone still breaks the line.
    ///
    /// **Cause 2, here: the mark's font is one the document draws once.** [`pitch_reference`]
    /// measures a `(font, size)` pair only where two runs carry it, so the small cut a single
    /// ordinal is set in has no measure, and the branch refused on the `?` before reading any
    /// geometry — closing the block, so the mark kept its line and every run after it was
    /// stranded. One ordinal is the whole reproduction: a resume writing `12th` once draws that
    /// cut once.
    #[test]
    fn a_raised_mark_in_a_face_drawn_once_holds_its_line() {
        let body = |mcid| tagged_in(mcid, &["Document", "P"], Some(29));
        let clause = " from Marrowgate Board with 58% aggregate.";
        // `F5` is the body face, carried by two runs, so it is measured. `F6` is the raised cut,
        // carried by one, so it is not — and it is `prev` for the pair that was refused.
        let a = fonted(
            &[
                ("12", body(4), 7200, 8600, Some(1200), None),
                ("th", body(5), 8400, 8225, Some(500), None),
                (clause, body(6), 8900, 8600, Some(25200), None),
            ],
            &[(1, crate::Script::Superscript)],
            &[(0, "F5", 1200), (1, "F6", 1000), (2, "F5", 1200)],
        );
        assert_eq!(
            a.markdown, "12<sup>th</sup> from Marrowgate Board with 58% aggregate.\n",
            "the clause after the mark was stranded on a block of its own while the mark kept \
             the line"
        );
        assert!(a.coverage.balances());
    }

    /// **Cause 1: the mark's font is measured, and the rise falls between the two tests the
    /// branch had** (decision #185). With the cut measured the branch reads geometry and still
    /// refused the line: `same_line` tolerates a **tenth** of the font's median glyph and
    /// `stepped` calls a **whole** glyph the next line, and a mark's rise sits between them, so
    /// the pair was read as a new line inside the element rather than the line it is drawn on.
    /// The rise was measured against the raised cut's own glyph, which is the wrong scale for the
    /// line it rides on; the bound is two glyphs of the larger of the two runs, as
    /// [`script_continues`] measures the same rise on the untagged path.
    ///
    /// The document here is the one above with a **second** ordinal line, which is all it takes
    /// to carry the raised cut over [`pitch_reference`]'s two-run bar — so the line refused above
    /// for want of a measure is refused here by the geometry, and a reader who closed only the
    /// first cause would see this document still break.
    #[test]
    fn a_raised_marks_rise_is_not_a_new_line_inside_its_element() {
        let first = |mcid| tagged_in(mcid, &["Document", "P"], Some(29));
        let second = |mcid| tagged_in(mcid, &["Document", "P"], Some(30));
        let clause = " from Marrowgate Board with 58% aggregate.";
        let a = fonted(
            &[
                ("12", first(4), 7200, 8600, Some(1200), None),
                ("th", first(5), 8400, 8225, Some(500), None),
                (clause, first(6), 8900, 8600, Some(25200), None),
                ("10", second(7), 7200, 7000, Some(1200), None),
                ("th", second(8), 8400, 6625, Some(500), None),
                (clause, second(9), 8900, 7000, Some(25200), None),
            ],
            &[
                (1, crate::Script::Superscript),
                (4, crate::Script::Superscript),
            ],
            &[
                (0, "F5", 1200),
                (1, "F6", 1000),
                (2, "F5", 1200),
                (3, "F5", 1200),
                (4, "F6", 1000),
                (5, "F5", 1200),
            ],
        );
        assert_eq!(
            a.markdown,
            "12<sup>th</sup> from Marrowgate Board with 58% aggregate.\n\n\
             10<sup>th</sup> from Marrowgate Board with 58% aggregate.\n",
            "each ordinal's clause follows it along its own line, and the two elements stay two \
             blocks"
        );
        assert!(a.coverage.balances());
    }

    /// **Emphasis stays open where only the script changes** (decision #131): an italic letter
    /// and its italic index, drawn together, are one span, `*U<sub>t</sub>*`; closing and opening
    /// it wrote `*U**<sub>t</sub>*`, which CommonMark reads with the asterisks as text. Where a
    /// space comes between, each run keeps a span of its own.
    #[test]
    fn emphasis_stays_open_where_only_the_script_changes() {
        let a = artifact_of(italic_index());
        assert_eq!(a.markdown, "The state *U<sub>t</sub>* at time\n");
        assert!(a.coverage.balances());
        let spaced = with_styles(
            with_scripts(
                line_of_words(&["U", " ", "t"]),
                &[(2, crate::Script::Subscript)],
            ),
            &[],
            &[0, 2],
        );
        assert_eq!(artifact_of(spaced).markdown, "*U* *<sub>t</sub>*\n");
    }

    /// `The state ` then an italic `U` with its italic index `t` drawn against it, in one unit.
    pub(crate) fn italic_index() -> DocumentRepresentation {
        let runs = [
            ("The state ", 7200, 8600),
            ("U", 9200, 8600),
            ("t", 9400, 8700),
            (" at time", 9600, 8600),
        ];
        let repr = unit_with_scripts(&runs, &[(2, crate::Script::Subscript)]);
        with_styles(repr, &[], &[1, 2])
    }

    /// **A heading is not joined to a plain line of its unit** (decision #109): a mark set beside a
    /// heading shares its unit, and neither reads as the other's next line.
    #[test]
    fn a_heading_is_not_joined_to_a_plain_line_of_its_unit() {
        let of = |lines: &[&str], heading: usize| {
            let repr = with_inferred_headings(repr_of_lines(lines), &[heading]);
            artifact_of(with_units(repr, &[Some(1), Some(1)])).markdown
        };
        assert_eq!(of(&["A title", "1"], 0), "# A title\n\n1\n");
        assert_eq!(of(&["A line", "A title"], 1), "A line\n\n# A title\n");
    }

    /// **A word its line broke closes up inside the block** (decision #109), and the next line goes
    /// on from the tail: the hyphen is counted as dropped, and the block is not cut there.
    #[test]
    fn a_word_a_line_broke_closes_up_inside_the_block() {
        let repr = with_units(
            repr_of_lines(&["The develop-", "ment of a", "long word", "Next"]),
            &[Some(1), Some(1), Some(1), Some(2)],
        );
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "The development of a\nlong word\n\nNext\n");
        assert!(a.coverage.balances());
        assert!(a
            .coverage
            .dropped
            .iter()
            .any(|b| b.code == HYPHENATION_REJOIN_DROPPED && b.nodes == 1));

        // The same, on a line that does not open its block.
        let repr = with_units(
            repr_of_lines(&["A first line", "the develop-", "ment of a", "long word"]),
            &[Some(1), Some(1), Some(1), Some(1)],
        );
        assert_eq!(
            artifact_of(repr).markdown,
            "A first line\nthe development of a\nlong word\n"
        );

        // The tail's unit is the one the block goes on in, whichever line opened the block.
        let repr = with_units(
            repr_of_lines(&["The develop-", "ment of a", "long word"]),
            &[Some(1), Some(2), Some(2)],
        );
        assert_eq!(
            artifact_of(repr).markdown,
            "The development of a\nlong word\n"
        );
        let repr = with_units(
            repr_of_lines(&["A first line", "the develop-", "ment of a", "long word"]),
            &[Some(1), Some(1), Some(2), Some(2)],
        );
        assert_eq!(
            artifact_of(repr).markdown,
            "A first line\nthe development of a\nlong word\n"
        );
    }

    /// **A label keeps its lines, in one block** (decisions #47 and #65): two labels set one under
    /// the other in one unit, in a column with room for the second's first word after the first,
    /// are two bold lines, never joined into one as a heading set on two lines is — and one block,
    /// where `-v12` before decision #65 set a blank line between them.
    #[test]
    fn two_labels_in_one_unit_keep_their_lines() {
        let base = with_inferred_headings(
            repr_of_lines(&["ARTICLE 11", "DIVIDENDS", "Body text"]),
            &[0, 1],
        );
        let base = with_units(base, &[Some(1), Some(1), Some(2)]);
        let boxes = [
            (2000, 1000, 5000, 2000),
            (2000, 2100, 4800, 3100),
            (2000, 3300, 28000, 4300),
        ];
        let geometry: Vec<NodeGeometry> = base
            .geometry()
            .iter()
            .zip(boxes)
            .map(|(g, b)| NodeGeometry {
                node: g.node.clone(),
                presence: GeometryPresence::Measured(QRect::new(b.0, b.1, b.2, b.3).unwrap()),
            })
            .collect();
        for (level, want, joined) in [
            (7u8, "**ARTICLE 11**\n**DIVIDENDS**\n\nBody text\n", true),
            (6, "###### ARTICLE 11 DIVIDENDS\n\nBody text\n", true),
        ] {
            let mut payload = base.payload().clone();
            for node in payload.nodes.iter_mut().take(2) {
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.inferred_heading_level = Some(level);
                    a.bold = true;
                }
            }
            let repr = DocumentRepresentation::seal(payload, geometry.clone()).unwrap();
            if level == 7 {
                let profile = Profile::default();
                let h = crate::html::to_html(
                    &repr,
                    &profile.parser_version,
                    &profile.profile_sha256().unwrap(),
                    &profile.html_rule,
                )
                .expect("projects");
                assert!(
                    h.html
                        .contains("<p><strong>ARTICLE 11</strong>\n<strong>DIVIDENDS</strong></p>"),
                    "{}",
                    h.html
                );
            }
            let a = artifact_of(repr);
            assert_eq!(a.markdown, want, "level {level}");
            assert_eq!(
                a.coverage
                    .structural_erasures
                    .iter()
                    .any(|e| e.code == LAYOUT_UNIT_LINE_JOINS),
                joined,
                "level {level}"
            );
        }
    }

    /// **A section number set beside its title takes it, whatever their sizes** (decision #98): a
    /// bold `5` before a heading `Fund Type`, a display `2.1` before a smaller heading and a heading
    /// `7` before a plain `PENYULUHAN` are one line in both projections, counted under
    /// [`HEADING_NUMBER_JOINS`]. A title opening past three of the number's heights, before its
    /// middle, or with its baseline outside its box stays apart, as do a plain number before a
    /// heading and a bold number before plain text.
    #[test]
    fn a_number_set_beside_its_title_takes_it() {
        // (text, x, baseline, height, level, bold, unit)
        type Run<'a> = (&'a str, i64, i64, i64, Option<u8>, bool, u32);
        let project = |runs: &[Run<'_>]| {
            let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
            let page = PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index: 1,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            };
            let mut nodes = Vec::new();
            let mut geometry = Vec::new();
            for (i, &(text, x, y, height, level, bold, unit)) in runs.iter().enumerate() {
                let width = 600 * text.chars().count() as i64;
                let mut node = placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    text,
                    None,
                    x,
                    y,
                    Some(width),
                    None,
                );
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.inferred_heading = level.is_some();
                    a.inferred_heading_level = level.filter(|&l| l > 1);
                    a.bold = bold;
                    a.layout_unit = Some(unit);
                }
                geometry.push(NodeGeometry {
                    node: node.id.clone(),
                    presence: GeometryPresence::Measured(
                        QRect::new(x, y - height, x + width, y).unwrap(),
                    ),
                });
                nodes.push(node);
            }
            let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
            let profile = Profile::default();
            let html = crate::html::to_html(
                &repr,
                &profile.parser_version,
                &profile.profile_sha256().unwrap(),
                &profile.html_rule,
            )
            .expect("projects");
            let a = artifact_of(repr);
            let joins = a
                .coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == HEADING_NUMBER_JOINS)
                .map_or(0, |e| e.count);
            (a.markdown, html.html, joins)
        };
        let body: Run<'_> = ("Body text set under it", 2000, 14000, 1000, None, false, 90);
        // `5`, 600 wide and 1000 tall, boxed 2000..2600 across and 7000..8000 down.
        let fund = |x: i64, y: i64| -> [Run<'_>; 3] {
            [
                ("5", 2000, 8000, 1000, None, true, 1),
                ("Fund Type", x, y, 1250, Some(2), true, 2),
                body,
            ]
        };
        let (md, html, joins) = project(&fund(4000, 7990));
        assert_eq!(md, "**5 Fund Type**\n\nBody text set under it\n");
        assert!(html.contains("<strong>5 Fund Type</strong>"), "{html}");
        assert_eq!(joins, 1);
        let (md, html, joins) = project(&[
            ("2.1", 2000, 8000, 4000, Some(1), false, 3),
            ("WATERLOO", 5000, 6500, 1500, Some(3), false, 4),
            body,
        ]);
        assert_eq!(md, "# 2.1 WATERLOO\n\nBody text set under it\n");
        assert!(html.contains("<h1>2.1 WATERLOO</h1>"), "{html}");
        assert_eq!(joins, 1);
        let (md, _, joins) = project(&[
            ("7", 2000, 8000, 1800, Some(4), false, 5),
            ("PENYULUHAN", 3700, 7990, 1100, None, false, 6),
            body,
        ]);
        assert_eq!(md, "#### 7 PENYULUHAN\n\nBody text set under it\n");
        assert_eq!(joins, 1);
        // Where the title opens, by the display `2.1` boxed 2000..3800 across and 4000..8000 down:
        // from its middle, 2900, to three of its heights past its right edge, 15800; its baseline
        // from the box's top to its bottom.
        let display = |x: i64, y: i64| -> [Run<'_>; 3] {
            [
                ("2.1", 2000, 8000, 4000, Some(1), false, 3),
                ("WATERLOO", x, y, 1500, Some(3), false, 4),
                body,
            ]
        };
        for (x, y) in [(2900, 6500), (15800, 6500), (5000, 4000), (5000, 8000)] {
            assert_eq!(
                project(&display(x, y)).2,
                1,
                "a title opening at ({x}, {y})"
            );
        }
        for (x, y) in [(2899, 6500), (15801, 6500), (5000, 3999), (5000, 8001)] {
            let (md, _, joins) = project(&display(x, y));
            assert_eq!(joins, 0, "a title opening at ({x}, {y})");
            assert_eq!(
                md, "# 2.1\n\n### WATERLOO\n\nBody text set under it\n",
                "a title opening at ({x}, {y})"
            );
        }
        // A number written in two runs the ink joins is measured from its last: `1` ends at 3800,
        // three heights short of the title, where `2.` ends 600 further from it.
        let (md, html, joins) = project(&[
            ("2.", 2000, 8000, 1000, None, true, 9),
            ("1", 3200, 8000, 1000, None, true, 9),
            ("Fund Type", 6800, 7990, 1250, Some(2), true, 2),
            body,
        ]);
        assert_eq!(md, "**2.1 Fund Type**\n\nBody text set under it\n");
        assert!(html.contains("<strong>2.1 Fund Type</strong>"), "{html}");
        assert_eq!(joins, 1);
        // A plain number before a heading, and a bold number before plain text, stand out too
        // little to be one heading line.
        let (md, _, joins) = project(&[
            ("5", 2000, 8000, 1000, None, false, 1),
            ("Fund Type", 4000, 7990, 1250, Some(2), true, 2),
            body,
        ]);
        assert_eq!(md, "5\n\n## Fund Type\n\nBody text set under it\n");
        assert_eq!(joins, 0);
        let (md, _, joins) = project(&[
            ("1", 2000, 8000, 1000, None, true, 7),
            ("Note text", 4000, 7990, 1000, None, false, 8),
            body,
        ]);
        assert_eq!(md, "**1**\n\nNote text\n\nBody text set under it\n");
        assert_eq!(joins, 0);
        // Either side's emphasis is enough on the title's side: a heading title not set bold, and
        // a bold title that is no heading.
        let (md, _, _) = project(&[
            ("5", 2000, 8000, 1000, None, true, 1),
            ("Fund Type", 4000, 7990, 1250, Some(2), false, 2),
            body,
        ]);
        assert_eq!(md, "**5** Fund Type\n\nBody text set under it\n");
        let (md, _, _) = project(&[
            ("1.", 2000, 8000, 1000, None, true, 7),
            ("CONTEXT", 4000, 7990, 1000, None, true, 8),
            body,
        ]);
        assert_eq!(md, "**1. CONTEXT**\n\nBody text set under it\n");
    }

    /// **A heading's section number takes the title it opens, across the gap between them**
    /// (decision #65): `2.1` and `Methods` on one line, a tab apart, are one heading in both
    /// projections, counted under [`HEADING_NUMBER_JOINS`]. Each change below parts them: no
    /// number, a number with no title after it, a title drawn before its number, or two lines —
    /// and two levels did until decision #98 read a number set beside its title as its own.
    #[test]
    fn a_heading_number_and_its_title_are_one_line() {
        let project = |runs: &[(&str, i64, i64, Option<u8>, u32)]| {
            let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
            let page = PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index: 1,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            };
            let mut nodes = Vec::new();
            let mut geometry = Vec::new();
            for (i, &(text, x, y, level, unit)) in runs.iter().enumerate() {
                let width = 600 * text.chars().count() as i64;
                let mut node = placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    text,
                    None,
                    x,
                    y,
                    Some(width),
                    None,
                );
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.inferred_heading = level.is_some();
                    a.inferred_heading_level = level.filter(|&l| l > 1);
                    a.bold = level == Some(7);
                    a.layout_unit = Some(unit);
                }
                geometry.push(NodeGeometry {
                    node: node.id.clone(),
                    presence: GeometryPresence::Measured(
                        QRect::new(x, y - 2400, x + width, y).unwrap(),
                    ),
                });
                nodes.push(node);
            }
            let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
            let profile = Profile::default();
            let html = crate::html::to_html(
                &repr,
                &profile.parser_version,
                &profile.profile_sha256().unwrap(),
                &profile.html_rule,
            )
            .expect("projects");
            let a = artifact_of(repr);
            let joins = a
                .coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == HEADING_NUMBER_JOINS)
                .map_or(0, |e| e.count);
            (a.markdown, html.html, joins)
        };
        let body = ("Body text set under it", 2000, 12000, None, 11);
        let (md, html, joins) = project(&[
            ("Text set above it", 2000, 4000, None, 12),
            ("2.1", 2000, 8000, Some(2), 13),
            ("Methods", 9000, 8000, Some(2), 14),
            body,
        ]);
        assert_eq!(
            md,
            "Text set above it\n\n## 2.1 Methods\n\nBody text set under it\n"
        );
        assert!(html.contains("<h2>2.1 Methods</h2>"), "{html}");
        assert_eq!(joins, 1);
        // The number has its title already: the next heading across a gap is a heading of its own.
        let (md, _, joins) = project(&[
            ("2.1 ", 2000, 8000, Some(2), 15),
            ("Methods", 4400, 8000, Some(2), 16),
            ("Overview", 30000, 8000, Some(2), 17),
            body,
        ]);
        assert_eq!(
            md,
            "## 2.1 Methods\n\n## Overview\n\nBody text set under it\n"
        );
        assert_eq!(joins, 0);
        let (md, html, _) = project(&[
            ("I.", 2000, 8000, Some(7), 18),
            ("The Story", 9000, 8000, Some(7), 19),
            body,
        ]);
        assert_eq!(md, "**I. The Story**\n\nBody text set under it\n");
        assert!(html.contains("<strong>I. The Story</strong>"), "{html}");
        // Labels: one unit's next line continues the block; another unit's, or one on the same
        // line, does not.
        let (md, _, _) = project(&[
            ("Loan terms", 2000, 8000, Some(7), 30),
            ("and conditions", 2000, 10000, Some(7), 30),
            body,
        ]);
        assert_eq!(
            md,
            "**Loan terms**\n**and conditions**\n\nBody text set under it\n"
        );
        // A heading over a label of its unit: the heading is no label, and ends its block.
        let (md, _, _) = project(&[
            ("Chapter", 2000, 8000, Some(2), 30),
            ("Loan terms", 2000, 10000, Some(7), 30),
            body,
        ]);
        assert_eq!(
            md,
            "## Chapter\n\n**Loan terms**\n\nBody text set under it\n"
        );
        let (md, _, _) = project(&[
            ("Loan terms", 2000, 8000, Some(7), 30),
            ("and conditions", 2000, 10000, Some(7), 31),
            body,
        ]);
        assert_eq!(
            md, "**Loan terms**\n\n**and conditions**\n\nBody text set under it\n",
            "another unit"
        );
        // One unit's labels on one line are the gap join's (decision #68), not a line join.
        let (md, _, _) = project(&[
            ("Loan terms", 2000, 8000, Some(7), 30),
            ("and conditions", 30000, 8000, Some(7), 30),
            body,
        ]);
        assert_eq!(
            md,
            "**Loan terms and conditions**\n\nBody text set under it\n"
        );
        // One line takes a gap of any width: a title set far along the number's line, past where a
        // number set beside its title reaches (decision #98), is still the number's.
        let (md, _, joins) = project(&[
            ("2.1", 2000, 8000, Some(2), 40),
            ("Methods", 30000, 8000, Some(2), 41),
            body,
        ]);
        assert_eq!(md, "## 2.1 Methods\n\nBody text set under it\n");
        assert_eq!(joins, 1);
        // Two levels, since decision #98: a number set beside its title takes it whatever their
        // sizes, at the number's level.
        let (md, _, joins) = project(&[
            ("2.1", 2000, 8000, Some(2), 24),
            ("Methods", 9000, 8000, Some(3), 25),
            body,
        ]);
        assert_eq!(md, "## 2.1 Methods\n\nBody text set under it\n");
        assert_eq!(joins, 1);
        for (runs, why) in [
            (
                [
                    ("Revenue", 2000, 8000, Some(2), 20),
                    ("Costs", 30000, 8000, Some(2), 21),
                ],
                "no number",
            ),
            (
                [
                    ("6", 2000, 8000, Some(2), 22),
                    ("7", 30000, 8000, Some(2), 23),
                ],
                "no title",
            ),
            (
                [
                    ("2.1", 9000, 8000, Some(2), 26),
                    ("Methods", 2000, 8000, Some(2), 27),
                ],
                "drawn before",
            ),
            (
                [
                    ("2.1", 2000, 8000, Some(2), 28),
                    ("Methods", 9000, 10000, Some(2), 29),
                ],
                "two lines",
            ),
        ] {
            let (md, _, joins) = project(&[runs[0], runs[1], body]);
            assert_eq!(joins, 0, "{why}: {md}");
            assert_eq!(md.matches("\n\n").count(), 2, "{why}: {md}");
        }
    }

    /// **A run with no reach goes on along its line from a space it ends with** (decision #111): a
    /// font without widths gives a run no reach, and a page of such runs was a block a word. A run
    /// ending in no space is left apart, since it may be part of a word, and so is one on another
    /// baseline, in another unit, in no unit, or not to the right of it. The only run of a font and
    /// size has a width and no measure, so no reach either.
    #[test]
    fn a_run_with_no_reach_goes_on_from_a_space_it_ends_with() {
        let md = |head: &'static str, x: i64, y: i64, units: [Option<u32>; 2]| {
            let repr = repr_of_placed(&[
                (head, None, 7200, 7200, None, None),
                ("Report", None, x, y, None, None),
            ]);
            artifact_of(with_units(repr, &units)).markdown
        };
        let one = [Some(1), Some(1)];
        assert_eq!(md("Annual ", 9000, 7200, one), "Annual Report\n");
        assert_eq!(md("Annual", 9000, 7200, one), "Annual\n\nReport\n");
        assert_eq!(md("Annual ", 9000, 7201, one), "Annual\nReport\n");
        assert_eq!(md("Annual ", 7200, 7200, one), "Annual\n\nReport\n");
        assert_eq!(md("Annual ", 7199, 7200, one), "Annual\n\nReport\n");
        let two = [Some(1), Some(2)];
        assert_eq!(md("Annual ", 9000, 7200, two), "Annual\n\nReport\n");
        let none = [None, None];
        assert_eq!(md("Annual ", 9000, 7200, none), "Annual\n\nReport\n");
        let regions = repr_of_placed(&[
            ("Annual ", None, 7200, 7200, None, Some(1)),
            ("Report", None, 9000, 7200, None, Some(2)),
        ]);
        assert_eq!(
            artifact_of(with_units(regions, &one)).markdown,
            "Annual\n\nReport\n"
        );
        let lone = |head: &'static str| {
            let repr = repr_of_placed(&[
                (head, None, 7200, 7200, Some(1400), None),
                ("Report", None, 9000, 7200, Some(1200), None),
            ]);
            let mut payload = repr.payload().clone();
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[0].attributes {
                a.font_id = "F2".into();
            }
            let repr = DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap();
            artifact_of(with_units(repr, &one)).markdown
        };
        assert_eq!(lone("Annual "), "Annual Report\n");
        assert_eq!(lone("Annual"), "Annual\n\nReport\n");
    }

    /// **Words a page set apart by moving its pen are one block** (decision #68): runs of one layout
    /// unit on one line, with no space drawn between them, join with one space in both projections,
    /// counted, across a tab as across a word gap; another unit's, another line's, one drawn before,
    /// one set over it, and a run with no unit each stay a block of their own.
    #[test]
    fn words_a_page_set_apart_by_position_are_one_block() {
        // A run: its text, its origin, its heading level and its layout unit.
        type Run<'a> = (&'a str, i64, i64, Option<u8>, Option<u32>);
        let project = |runs: &[Run<'_>]| {
            let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
            let page = PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index: 1,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            };
            let mut nodes = Vec::new();
            let mut geometry = Vec::new();
            for (i, &(text, x, y, level, unit)) in runs.iter().enumerate() {
                let width = 600 * text.chars().count() as i64;
                let mut node = placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    text,
                    None,
                    x,
                    y,
                    Some(width),
                    None,
                );
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.inferred_heading = level.is_some();
                    a.inferred_heading_level = level.filter(|&l| l > 1);
                    a.layout_unit = unit;
                }
                geometry.push(NodeGeometry {
                    node: node.id.clone(),
                    presence: GeometryPresence::Measured(
                        QRect::new(x, y - 2400, x + width, y).unwrap(),
                    ),
                });
                nodes.push(node);
            }
            let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
            let profile = Profile::default();
            let html = crate::html::to_html(
                &repr,
                &profile.parser_version,
                &profile.profile_sha256().unwrap(),
                &profile.html_rule,
            )
            .expect("projects");
            let a = artifact_of(repr);
            let joins = a
                .coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == LAYOUT_UNIT_GAP_JOINS)
                .map_or(0, |e| e.count);
            (a.markdown, html.html, joins)
        };
        // Six glyphs of 600 end `Annual` at 5600; `Report` opens 300 on, past this font's word gap
        // of a quarter glyph, so the ink joins break there.
        let (md, html, joins) = project(&[
            ("Annual", 2000, 8000, None, Some(1)),
            ("Report", 5900, 8000, None, Some(1)),
        ]);
        assert_eq!(md, "Annual Report\n");
        assert!(html.contains("<p>Annual Report</p>"), "{html}");
        assert_eq!(joins, 1);
        let (md, html, _) = project(&[
            ("Annual", 2000, 8000, Some(2), Some(1)),
            ("Report", 5900, 8000, Some(2), Some(1)),
        ]);
        assert_eq!(md, "## Annual Report\n");
        assert!(html.contains("<h2>Annual Report</h2>"), "{html}");
        // A word broken across the line keeps first refusal: its head opens a block, so the two
        // halves close up, as before the join.
        let (md, _, _) = project(&[
            ("Annual", 2000, 8000, None, Some(1)),
            ("Re-", 5900, 8000, None, Some(1)),
            ("port", 2000, 10500, None, Some(1)),
        ]);
        assert_eq!(md, "Annual\n\nReport\n");
        // A run drawn at the origin of a one-glyph run is set over it, not after it, though it
        // overlaps by no more than that glyph: the ink joins refuse an overprint too.
        let (md, _, joins) = project(&[
            ("I", 2000, 8000, None, Some(1)),
            ("J", 2000, 8000, None, Some(1)),
        ]);
        assert_eq!((md.as_str(), joins), ("I\n\nJ\n", 0));
        // A tab within the unit joins too: `Item 1.` and `Business` are one heading's.
        let (md, _, _) = project(&[
            ("Annual", 2000, 8000, None, Some(1)),
            ("Report", 30000, 8000, None, Some(1)),
        ]);
        assert_eq!(md, "Annual Report\n");
        // Another line of the unit is no gap to join: decision #109 keeps the break.
        let (md, _, joins) = project(&[
            ("Annual", 2000, 8000, None, Some(1)),
            ("Report", 5900, 8100, None, Some(1)),
        ]);
        assert_eq!((md.as_str(), joins), ("Annual\nReport\n", 0));
        for (second, why) in [
            (("Report", 5900, 8000, None, Some(2)), "another unit"),
            (("Report", 5900, 8000, None, None), "no unit"),
            (("Report", 1000, 8000, None, Some(1)), "drawn before"),
            (("Report", 4900, 8000, None, Some(1)), "set over it"),
        ] {
            let first = ("Annual", 2000, 8000, None, second.4.map(|_| 1));
            let (md, _, joins) = project(&[first, second]);
            assert_eq!(joins, 0, "{why}: {md}");
            assert_eq!(md.matches("\n\n").count(), 1, "{why}: {md}");
        }
    }

    /// **A heading the reader set on two lines is one heading line**, never run into the text,
    /// and the line break it erased is counted.
    #[test]
    fn a_heading_set_on_two_lines_is_one_heading_line() {
        let repr =
            with_inferred_headings(repr_of_lines(&["Annual", "Report", "Body text"]), &[0, 1]);
        let repr = with_units(repr, &[Some(1), Some(1), Some(2)]);
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "# Annual Report\n\nBody text\n");
        let joins = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == LAYOUT_UNIT_LINE_JOINS)
            .map_or(0, |e| e.count);
        assert_eq!(joins, 1);
    }

    /// **A run whose font declares itself bold or italic is emphasised, and a span covers the runs
    /// that share a style** (decision #38). The spaces between runs are this exporter's and sit
    /// outside a closing marker, where CommonMark reads it; every marker is `syntax`.
    #[test]
    fn bold_and_italic_runs_are_emphasised_in_spans() {
        let a = artifact_of(with_styles(styled_line(), &[0, 2], &[6]));
        assert_eq!(a.markdown, "**Total revenue** rose *sharply*\n");
        let at = |needle: &str| a.markdown.find(needle).unwrap();
        assert!(a.anchor_map.is_invertible(at("Total"), at("Total") + 5));
        assert!(
            !a.anchor_map.is_invertible(0, 2),
            "the opening marker is syntax"
        );
        assert!(a.coverage.balances());

        let both = artifact_of(with_styles(styled_line(), &[6], &[6]));
        assert_eq!(both.markdown, "Total revenue rose ***sharply***\n");
    }

    /// **A run a drawn line strikes through is `~~`, one it underlines is `<u>`** (decision #154):
    /// a span covers the runs that share the mark, a space the reader marked with them included;
    /// the markers are syntax, outside any emphasis; and in a heading, where no emphasis opens,
    /// both still do.
    #[test]
    fn struck_and_underlined_runs_are_marked() {
        let a = artifact_of(with_marks(styled_line(), &[0, 1, 2], &[6]));
        assert_eq!(a.markdown, "~~Total revenue~~ rose <u>sharply</u>\n");
        let at = |needle: &str| a.markdown.find(needle).unwrap();
        assert!(a.anchor_map.is_invertible(at("Total"), at("Total") + 5));
        assert!(!a.anchor_map.is_invertible(0, 2), "the marker is syntax");
        assert!(a.coverage.balances());

        let all = artifact_of(with_styles(
            with_marks(styled_line(), &[6], &[6]),
            &[6],
            &[],
        ));
        assert_eq!(all.markdown, "Total revenue rose <u>~~**sharply**~~</u>\n");

        let heading = artifact_of(with_marks(
            with_styles(
                with_inferred_headings(repr_of_lines(&["Title", "Body"]), &[0]),
                &[0],
                &[],
            ),
            &[],
            &[0],
        ));
        assert_eq!(heading.markdown, "# <u>Title</u>\n\nBody\n");

        // A run struck between two set right against it, as a redline replaces a date's part.
        let date = artifact_of(with_marks(
            line_of_words(&["2024-", "02-27", "07-09"]),
            &[1],
            &[],
        ));
        assert_eq!(date.markdown, "2024-~~02-27~~07-09\n");

        // A hyphen struck alone between two letters: GFM opens no `~~` there, so it is not struck.
        let hyphen = artifact_of(with_marks(
            line_of_words(&["cost", "-", "effective"]),
            &[1],
            &[],
        ));
        assert_eq!(hyphen.markdown, "cost-effective\n");
    }

    /// **A strikeout stays one span where only the emphasis inside it changes** (review of
    /// decision #154): `~~~~` is no strikeout. A mark the line strikes stays in its span; one it
    /// does not stays out of it. A struck run holding a `~` is not written struck, since its
    /// tilde could close the span or open a fence.
    #[test]
    fn a_strike_span_stays_whole_and_holds_only_what_is_struck() {
        let words = |w: &[&str], struck: &[usize], bold: &[usize]| {
            artifact_of(with_styles(
                with_marks(line_of_words(w), struck, &[]),
                bold,
                &[],
            ))
            .markdown
        };
        assert_eq!(
            words(&["old", "Act", "now"], &[0, 1, 2], &[1]),
            "~~old**Act**now~~\n"
        );
        assert_eq!(
            words(&["necessary", "?"], &[0, 1], &[0]),
            "~~**necessary**?~~\n"
        );
        assert_eq!(
            words(&["necessary", "?"], &[0], &[0]),
            "~~**necessary**~~?\n"
        );
        assert_eq!(words(&["~5", "km"], &[0], &[]), "~5km\n");
        assert_eq!(words(&["~", "5 km"], &[0, 1], &[]), "~5 km\n");
        assert_eq!(words(&["500", "~"], &[0], &[]), "500~\n");
    }

    /// **A whole line in bold and underlined alone is `**<u>X</u>**`** (decision #171): the
    /// same markers, the bold outside, so a reader taking a line that opens and closes with `**`
    /// for a bold title takes it. The text keeps its anchors and the markers are syntax. Part of
    /// a line, a line whose bold stops short of its underline, a strikeout, an underline without
    /// bold, unstyled text and HTML keep what they wrote.
    #[test]
    fn a_whole_bold_underlined_line_has_its_bold_outside() {
        let lines = |bold: &[usize], italic: &[usize], struck: &[usize], under: &[usize]| {
            with_marks(
                with_styles(repr_of_lines(&["Title", "Body"]), bold, italic),
                struck,
                under,
            )
        };
        let a = artifact_of(lines(&[0], &[], &[], &[0]));
        assert_eq!(a.markdown, "**<u>Title</u>**\n\nBody\n");
        assert!(a.anchor_map.is_invertible(5, 10), "the text is source");
        assert!(!a.anchor_map.is_invertible(0, 5), "the marker is syntax");
        assert!(!a.anchor_map.is_invertible(10, 16), "the marker is syntax");
        assert!(a.coverage.balances());
        let md = |r| artifact_of(r).markdown;
        assert_eq!(
            md(lines(&[1], &[1], &[], &[1])),
            "Title\n\n***<u>Body</u>***\n"
        );
        assert_eq!(
            md(lines(&[0], &[], &[0], &[0])),
            "<u>~~**Title**~~</u>\n\nBody\n"
        );
        assert_eq!(md(lines(&[], &[0], &[], &[0])), "<u>*Title*</u>\n\nBody\n");
        assert_eq!(md(lines(&[], &[], &[], &[0])), "<u>Title</u>\n\nBody\n");

        // A `*` in the text would pair with the outer `**`, a closing `\` escape `</u>`.
        let edge = |text: &str, italic: &[usize]| {
            md(with_marks(
                with_styles(repr_of_lines(&[text, "Body"]), &[0], italic),
                &[],
                &[0],
            ))
        };
        assert_eq!(edge("Notice*", &[]), "<u>**Notice***</u>\n\nBody\n");
        assert_eq!(edge("*Required", &[]), "<u>***Required**</u>\n\nBody\n");
        assert_eq!(edge("Notice*", &[0]), "<u>***Notice****</u>\n\nBody\n");
        assert_eq!(edge("*Required", &[0]), "<u>****Required***</u>\n\nBody\n");
        assert_eq!(edge("Total \\", &[]), "<u>**Total \\**</u>\n\nBody\n");
        assert_eq!(edge("No*te", &[]), "<u>**No*te**</u>\n\nBody\n");
        assert_eq!(
            edge("(*Required fields)", &[]),
            "<u>**(*Required fields)**</u>\n\nBody\n"
        );
        assert_eq!(
            edge("Fees (*excl. VAT).", &[]),
            "<u>**Fees (*excl. VAT).**</u>\n\nBody\n"
        );
        assert_eq!(edge("(see note*)", &[]), "<u>**(see note*)**</u>\n\nBody\n");
        // A script changing inside the line leaves it whole.
        assert_eq!(
            md(with_scripts(
                with_marks(
                    with_styles(line_of_words(&["Revenue", "1"]), &[0, 1], &[]),
                    &[],
                    &[0, 1],
                ),
                &[(1, crate::Script::Superscript)],
            )),
            "**<u>Revenue<sup>1</sup></u>**\n"
        );

        let line = |bold: &[usize], under: &[usize]| {
            md(with_marks(
                with_styles(styled_line(), bold, &[]),
                &[],
                under,
            ))
        };
        assert_eq!(line(&[6], &[6]), "Total revenue rose <u>**sharply**</u>\n");
        assert_eq!(line(&[0], &[0]), "<u>**Total**</u> revenue rose sharply\n");
        assert_eq!(
            line(&[0], &[0, 1, 2, 3, 4, 5, 6]),
            "<u>**Total** revenue rose sharply</u>\n"
        );
        // Emphasis changing inside the underline drops the line itself, not through the `*` guard:
        // a last character of several bytes would otherwise be cut through.
        assert_eq!(
            md(with_marks(
                with_styles(line_of_words(&["Total", " ", "“sharply”"]), &[0], &[]),
                &[],
                &[0, 1, 2],
            )),
            "<u>**Total** “sharply”</u>\n"
        );

        // Unstyled text writes neither order, and keeps the styled text's segments.
        let repr = lines(&[0], &[], &[], &[0]);
        let plain = artifact_with(
            &repr,
            ProjectionOptions {
                unstyled: true,
                ..ProjectionOptions::default()
            },
        );
        assert_eq!(plain.markdown, "Title\n\nBody\n");
        let sources = |a: &MarkdownArtifact| -> Vec<Vec<String>> {
            let source = a.anchor_map.segments.iter();
            source
                .filter(|s| s.kind == SegmentKind::Source)
                .map(|s| s.node_ids.clone())
                .collect()
        };
        assert_eq!(sources(&plain), sources(&a));
        let html = crate::html::to_html(
            &repr,
            &Profile::default().parser_version,
            &Profile::default().profile_sha256().unwrap(),
            &Profile::default().html_rule,
        )
        .unwrap()
        .html;
        assert!(html.contains("<u><strong>Title</strong></u>"), "{html}");

        // The projection's end ends the line; other syntax after the span does not.
        let nodes = &repr.payload().nodes;
        let mut e = Emit::with_emphasis(nodes, Markup::Markdown);
        e.source("Title", nodes[0].id.as_str());
        e.finish();
        assert_eq!(e.markdown, "**<u>Title</u>**");
        let mut e = Emit::with_emphasis(nodes, Markup::Markdown);
        e.source("Title", nodes[0].id.as_str());
        e.syntax("|\n");
        assert_eq!(e.markdown, "<u>**Title**</u>|\n");
        // A line after a single line break, inside a block, opens its line too.
        let mut e = Emit::with_emphasis(nodes, Markup::Markdown);
        e.source("Body", nodes[1].id.as_str());
        e.syntax("\n");
        e.source("Title", nodes[0].id.as_str());
        e.syntax("\n");
        e.finish();
        assert_eq!(e.markdown, "Body\n**<u>Title</u>**\n");
    }

    /// **A run set as a superscript or a subscript is written `<sup>` or `<sub>`** (decision
    /// #40), inside any emphasis over it, and the tags are syntax: the text is the run's.
    #[test]
    fn superscript_and_subscript_runs_are_written_as_elements() {
        use crate::Script::{Subscript, Superscript};
        let a = artifact_of(with_scripts(
            styled_line(),
            &[(2, Superscript), (6, Subscript)],
        ));
        assert_eq!(
            a.markdown,
            "Total <sup>revenue</sup> rose <sub>sharply</sub>\n"
        );
        let at = |needle: &str| a.markdown.find(needle).unwrap();
        assert!(a.anchor_map.is_invertible(at("revenue"), at("revenue") + 7));
        assert!(
            !a.anchor_map.is_invertible(at("<sup>"), at("<sup>") + 5),
            "the tag is syntax"
        );
        assert!(a.coverage.balances());

        let bold = artifact_of(with_scripts(
            with_styles(styled_line(), &[0, 1, 2], &[]),
            &[(2, Superscript)],
        ));
        assert_eq!(
            bold.markdown,
            "**Total** **<sup>revenue</sup>** rose sharply\n"
        );
    }

    /// **A mark set right after a bold run stays inside its span** (decision #83): punctuation
    /// alone, in no style of its own, before a space, the line's end, more punctuation or more of
    /// the span. Where a letter follows it directly the span closes before it, since CommonMark
    /// reads no closing marker between punctuation and a letter. Nothing moves after an italic
    /// span or a script, nor a mark in a style of its own, with a space in it, or a `\`, which
    /// would escape the closing marker.
    #[test]
    fn a_mark_after_a_bold_run_stays_in_its_span() {
        use crate::Script::Superscript;
        let md = |words: &[&str], bold: &[usize], italic: &[usize]| {
            artifact_of(with_styles(line_of_words(words), bold, italic)).markdown
        };
        assert_eq!(
            md(&["Total", "?", " ", "rose"], &[0], &[]),
            "**Total?** rose\n"
        );
        assert_eq!(
            md(&["Total", " ", "\u{2013}", " ", "rose"], &[0], &[]),
            "**Total \u{2013}** rose\n"
        );
        assert_eq!(md(&["Total", ")", "."], &[0], &[]), "**Total).**\n");
        assert_eq!(
            md(&["Total", "-", "rose"], &[0, 2], &[]),
            "**Total-rose**\n"
        );
        assert_eq!(md(&["Total", "-", "rose"], &[0], &[]), "**Total**-rose\n");
        assert_eq!(
            md(&["Total", "?", " ", "rose"], &[], &[0]),
            "*Total*? rose\n"
        );
        assert_eq!(
            md(&["Total", " ", "?", " ", "rose"], &[0], &[2]),
            "**Total** *?* rose\n"
        );
        assert_eq!(
            md(&["Total", " ", "- -", " ", "rose"], &[0], &[]),
            "**Total** - - rose\n"
        );
        assert_eq!(
            md(&["Total", "\\", " ", "rose"], &[0], &[]),
            "**Total**\\ rose\n"
        );
        let script = with_scripts(
            with_styles(
                line_of_words(&["Total", " ", "2", ",", " ", "rose"]),
                &[2],
                &[],
            ),
            &[(2, Superscript)],
        );
        assert_eq!(
            artifact_of(script).markdown,
            "Total **<sup>2</sup>**, rose\n"
        );

        let a = artifact_of(with_styles(
            line_of_words(&["Total", "?", " ", "rose"]),
            &[0],
            &[],
        ));
        let at = a.markdown.find('?').unwrap();
        let held = a.anchor_map.segments_touching(at, at + 1);
        assert!(
            held.iter().all(|s| s.kind == SegmentKind::Source),
            "the mark is source"
        );
        assert!(a.coverage.balances());

        // Held to the end, or to a table, the mark is still written, and inside.
        let repr = with_styles(line_of_words(&["Total", "?"]), &[0], &[]);
        let nodes = &repr.payload().nodes;
        let (total, mark) = (nodes[0].id.as_str(), nodes[1].id.as_str());
        let mut e = Emit::with_emphasis(nodes, Markup::Markdown);
        e.source("Total", total);
        e.source("?", mark);
        e.finish();
        assert_eq!(e.markdown, "**Total?**");
        assert_eq!(e.emitted_chars, 6);
        let mut e = Emit::with_emphasis(nodes, Markup::Markdown);
        e.source("Total", total);
        e.source("?", mark);
        e.table(true);
        e.syntax("|");
        assert_eq!(e.markdown, "**Total?**|");
    }

    /// **No emphasis inside a heading or a table cell, and none across a block.** A heading is
    /// marked already, a cell is a grid slot, and a span that crossed a blank line would be read by
    /// nobody.
    #[test]
    fn emphasis_stops_at_headings_cells_and_blocks() {
        let heading = artifact_of(with_styles(
            with_inferred_headings(repr_of_lines(&["Title", "Body"]), &[0]),
            &[0, 1],
            &[],
        ));
        assert_eq!(heading.markdown, "# Title\n\n**Body**\n");

        let table = artifact_of(with_styles(
            repr_with_table(
                &["Total", "due"],
                1,
                2,
                &[cell(0, 0, &[0]), cell(0, 1, &[1])],
            ),
            &[0, 1],
            &[],
        ));
        assert_eq!(table.markdown, "| Total | due |\n| --- | --- |\n");
    }

    /// **A whitespace-only run between two joined runs is the space the page drew.**
    ///
    /// Kills the mutant that reads only the two joined runs' own bytes. `markdown.rs`'s empty-text
    /// `continue` drops whitespace-only runs before any join state sees them, and on `irs-fw9`
    /// that turns `...subject to backup` + ` ` + `withholding` into **`backupwithholding`** — 3 292
    /// word-boundary welds on `nist-sp-800-207` alone.
    #[test]
    fn a_skipped_whitespace_run_is_the_space_the_page_drew() {
        let a = project_runs(&[
            ("backup", tagged_at(7), 7200, Some(1000), None),
            (" ", tagged_at(7), 8200, Some(200), None),
            ("withholding", tagged_at(7), 8400, Some(2000), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["backup withholding"]);
    }

    /// **Ink-contiguous runs join with no separator and become ONE source segment.**
    ///
    /// Two fragments of one word. The segment names both runs, which is the signal a consumer
    /// reads to know the quote spans them — `node_ids.len() > 1`, exactly as the hyphen join has
    /// carried since v1.1-S3.
    #[test]
    fn ink_contiguous_runs_become_one_block_and_one_segment() {
        let a = project_runs(&[
            ("Yarr", tagged_at(3), 7200, Some(1000), None),
            ("ow", tagged_at(3), 8200, Some(400), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["Yarrow"]);
        let multi: Vec<_> = a
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source && s.node_ids.len() > 1)
            .collect();
        assert_eq!(
            multi.len(),
            1,
            "one segment naming both runs: {:?}",
            a.anchor_map.segments
        );
    }

    /// **A visible gap with no whitespace anywhere BREAKS the block.**
    ///
    /// The default is to break, and this is the clause that makes it so. A rule that joined here
    /// would invent a word wherever the page drew its space by positioning rather than by a glyph
    /// — 467 word boundaries on `nist-sp-800-171r3`, and `SynthesisReason::TjGap` fires **zero**
    /// times on four of the five gate documents, so nothing else catches them.
    #[test]
    fn a_drawn_gap_with_no_whitespace_breaks_the_block() {
        let a = project_runs(&[
            ("is", tagged_at(9), 7200, Some(1000), None),
            ("separate", tagged_at(9), 10000, Some(2000), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["is", "separate"]);
    }

    /// **Different marked-content ids join only where an untagged line's runs would** (decision
    /// #84): along one line, as children of one kind of element, and never across a baseline.
    /// Until #84 they never joined, whatever the geometry said, and a page that opens a sequence
    /// at every change of style projected a block per change.
    #[test]
    fn different_mcids_join_only_along_one_line() {
        let a = project_runs(&[
            ("first", tagged_at(1), 7200, Some(1000), None),
            ("second", tagged_at(2), 8200, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["firstsecond"]);
        let apart = project_lines(&[
            ("first", tagged_at(1), 7200, 7200, Some(1000), None),
            ("second", tagged_at(2), 7200, 5800, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&apart), vec!["first", "second"]);
    }

    /// **Absence is not a group, but a baseline is a line** (v2.2-S5).
    ///
    /// Until this slice a run the document did not mark joined with nothing, and on an untagged
    /// PDF every run became its own block — a median of two characters per block over the 981
    /// documents of a corpus. Absence is still never a *group*: what licenses the join is not
    /// the missing declaration but the ink, drawn next along one baseline.
    ///
    /// **Both halves are asserted here on purpose.** The second is the sole in-unit guard for the
    /// welding disaster `group_key` was written against, and dropping it for brevity would leave
    /// a mutant that ignores `LineKey::baseline` alive.
    #[test]
    fn runs_with_no_declaration_join_only_along_one_baseline() {
        let joined = project_lines(&[
            ("first", None, 7200, 7200, Some(1000), None),
            ("second", None, 8200, 7200, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&joined), vec!["firstsecond"]);

        // The same runs, one baseline apart. The x clause still passes — 8200 - (7200 + 1000) is
        // 0 — so `LineKey::baseline` is the only thing that can refuse, which is what puts it
        // under test rather than merely present.
        let apart = project_lines(&[
            ("first", None, 7200, 7200, Some(1000), None),
            ("second", None, 8200, 9600, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&apart), vec!["first", "second"]);
    }

    /// **A line set skewed is still one line**: each run's baseline a few centipoints off the one
    /// before joins, each step under a tenth of the font's median glyph — and a run raised a third
    /// of a glyph, as a superscript sits, still does not.
    #[test]
    fn a_skewed_line_joins_and_a_raised_run_does_not() {
        let skewed = project_lines(&[
            ("open", None, 7200, 7200, Some(1000), None),
            ("par", None, 8200, 7203, Some(1000), None),
            ("ish", None, 9200, 7206, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&skewed), vec!["openparish"]);
        let raised = project_lines(&[
            ("open", None, 7200, 7200, Some(1000), None),
            ("par", None, 8200, 7300, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&raised), vec!["open", "par"]);
    }

    /// **A page artifact with no `mcid` is not a group either** — the case above, on the locator
    /// whose `mcid` is documented as usually absent and is absent on all 4 826 artifact runs of
    /// `nist-sp-800-207`.
    #[test]
    fn artifacts_without_an_mcid_join_only_along_one_baseline() {
        let art = || {
            Some(StructuralLocator::PdfArtifact(
                crate::representation::PdfArtifactLocator { mcid: None },
            ))
        };
        // **Ink-contiguous on purpose.** Placed apart, the gap clause would break them and this
        // test would pass without the key ever being consulted — it did, and a mutant making
        // `mcid: None` a group survived it. Adjacent on one baseline they are one run of ink and
        // v2.2-S5 joins them; the claim that matters is the one below.
        let a = project_lines(&[
            ("NIST SP 800-207", art(), 7200, 7200, Some(1000), None),
            ("ZERO TRUST", art(), 8200, 7200, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["NIST SP 800-207ZERO TRUST"]);

        // A page artifact and body text sharing a baseline are still two streams the document
        // itself declared separate — `LineKey::artifact`. Corpus-wide this field refuses only
        // about ten pairs, so no measurement would catch a mutant that dropped it.
        let mixed = project_lines(&[
            ("NIST SP 800-207", art(), 7200, 7200, Some(1000), None),
            ("body", None, 8200, 7200, Some(1000), None),
        ]);
        assert_eq!(blocks_of(&mixed), vec!["NIST SP 800-207", "body"]);
    }

    /// **A column boundary breaks a block even inside one marked-content sequence.**
    ///
    /// `region` is in the key for the reason `hyphen_tail` needed it at D4-S3: 58 of 974 groups on
    /// `nist-sp-800-207` span two regions, and joining across one welds text over a gutter.
    #[test]
    fn a_region_boundary_breaks_the_block() {
        let a = project_runs(&[
            ("left", tagged_at(5), 7200, Some(1000), Some(1)),
            ("right", tagged_at(5), 8200, Some(1000), Some(2)),
        ]);
        assert_eq!(blocks_of(&a), vec!["left", "right"]);
    }

    /// **Every join is counted.** Declaring 14 863 list-item joins while committing 78 233 prose
    /// joins in silence was the asymmetry that made this code mandatory rather than optional.
    #[test]
    fn joins_are_declared_in_the_census() {
        let a = project_runs(&[
            ("Yarr", tagged_at(3), 7200, Some(1000), None),
            ("ow", tagged_at(3), 8200, Some(400), None),
        ]);
        let n = a
            .coverage
            .structural_erasures
            .iter()
            .find(|e| e.code == MCID_RUN_JOINS)
            .map(|e| e.count)
            .unwrap_or(0);
        assert_eq!(n, 1, "erasures: {:?}", a.coverage.structural_erasures);
    }

    // -----------------------------------------------------------------------------------
    // v2.2-S5 — the undeclared fallback
    //
    // Every test here builds the geometry so the clause under test is the DECIDING one. That
    // discipline is not decoration: at v2.2-S1 a mutant survived because the fixture placed its
    // runs 224 pt apart, so the gap clause broke them and the key was never consulted.
    // -----------------------------------------------------------------------------------

    /// `n` runs of one font, so the pitch reference exists.
    ///
    /// [`ink_reach`] refuses a font it has seen once, so a bare two-run fixture would refuse for
    /// that reason rather than the one under test. Placed on their own baselines, far to the
    /// right, so they are their own blocks and disturb nothing.
    fn corroborating(n: u32) -> Vec<LineSpec<'static>> {
        (0..n)
            .map(|i| {
                (
                    "ab",
                    None,
                    40000,
                    40000 + i64::from(i) * 2400,
                    Some(660),
                    None,
                )
            })
            .collect()
    }

    fn joined_block(specs: &[LineSpec<'_>], needle: &str) -> bool {
        blocks_of(&project_lines(specs))
            .iter()
            .any(|b| b.contains(needle))
    }

    /// **The vertical margin stamp, in the geometry the page draws it** (disaster 1).
    ///
    /// `nist-sp-800-207` sets "This publication is available free of charge from: …" down the
    /// margin of every page as page artifacts with no `mcid`, one fragment per baseline at a
    /// constant `origin_x`. An earlier draft read `mcid: None` as a group and welded them into
    /// `Thispublicationisavailable…` across 156 pt of white space, 59 times per document.
    #[test]
    fn an_artifact_stamp_down_the_margin_is_never_welded_into_one_block() {
        let art = || {
            Some(StructuralLocator::PdfArtifact(
                crate::representation::PdfArtifactLocator { mcid: None },
            ))
        };
        let a = project_lines(&[
            ("T", art(), 1968, 23274, Some(500), None),
            ("hi", art(), 1968, 23826, Some(500), None),
            ("s", art(), 1968, 24522, Some(500), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["T", "hi", "s"]);
    }

    /// **A run a shade wider than the font's median glyph keeps its join.**
    ///
    /// The cap in [`ink_reach`] is `(glyphs + 1) × reference`, and it read `glyphs × reference`
    /// until this was measured. `reference` is a **median**, so half of all runs exceed
    /// `glyphs × reference` by construction, and the epsilon is 12 centipoints — a fraction of one
    /// percent over the median was enough to truncate a run's reach past the epsilon and split a
    /// word in half.
    ///
    /// From a chemistry page, in the corroborating font's
    /// units: `coordi` advances 2 000 over 6 glyphs where the median is 330, so the old cap of
    /// 1 980 put its reach 20 centipoints short, turning a true 8-centipoint gap into 28 and
    /// emitting `coordi` and `nation` as two blocks. That page projected one word per block and
    /// scored a flat 1.0 on text edit distance.
    #[test]
    fn a_run_wider_than_the_median_glyph_still_joins() {
        let mut specs = corroborating(6);
        specs.push(("coordi", None, 7200, 7200, Some(2000), None));
        specs.push(("nation", None, 9208, 7200, Some(1980), None));
        assert!(
            joined_block(&specs, "coordination"),
            "a run 1% over the median glyph lost its join to the cap"
        );
    }

    /// **A run of wide glyphs keeps its join** (`-v12`). ParseBench's `text_multilang__turkish2`
    /// draws `onom` at 549 a glyph in a font whose median is under 439, so the one-glyph slack
    /// put its reach short of `ik` and `ekonomik` came out as two blocks. The cap is twice the
    /// median a glyph; the cell-pitch run below is still refused, at nine times it.
    #[test]
    fn a_run_of_wide_glyphs_still_joins() {
        let mut specs = corroborating(6);
        specs.push(("onom", None, 7200, 7200, Some(2196), None));
        specs.push(("ik", None, 9380, 7200, Some(660), None));
        assert!(
            joined_block(&specs, "onomik"),
            "a run 1.66 times the median glyph lost its join to the cap"
        );
    }

    /// **A font that draws no space alone still joins across kerning, and not across a word
    /// gap** (`-v12`). The corroborating font's median glyph is 330 and no run of it is
    /// whitespace, so its word gap is a quarter of that, 82: ParseBench's `text_simple__endnote`
    /// kerns by position at 13 to 21 centipoints and projected one fragment per block.
    #[test]
    fn a_font_with_no_lone_space_joins_across_kerning_only() {
        let mut kerned = corroborating(6);
        kerned.push(("sc", None, 7200, 7200, Some(660), None));
        kerned.push(("arcity", None, 7881, 7200, Some(1980), None));
        assert!(joined_block(&kerned, "scarcity"), "a 21-centipoint gap");

        let mut spaced = corroborating(6);
        spaced.push(("of", None, 7200, 7200, Some(660), None));
        spaced.push(("antimony", None, 7942, 7200, Some(2640), None));
        assert!(!joined_block(&spaced, "ofantimony"), "an 82-centipoint gap");
    }

    /// **Two runs of one marked-content sequence join across a kerning gap** (`-v12`).
    /// ParseBench's `text_simple__minutes` leaves 24 centipoints between `th` and `e` inside one
    /// `/P`, and the declared path, which read the 12-centipoint epsilon alone, opened a block
    /// there: 22 116 such pairs on 102 of that corpus's 506 text documents. A gap as wide as a
    /// word gap in the font, with no whitespace drawn, still breaks.
    #[test]
    fn a_declared_pair_joins_across_a_kerning_gap_and_not_a_word_gap() {
        // Two glyphs in 400 is a median of 200, so a word gap of 50.
        let kerned = project_runs(&[
            ("th", tagged_at(3), 7200, Some(400), None),
            ("em", tagged_at(3), 7624, Some(400), None),
        ]);
        assert_eq!(blocks_of(&kerned), vec!["them"]);

        let spaced = project_runs(&[
            ("th", tagged_at(3), 7200, Some(400), None),
            ("em", tagged_at(3), 7650, Some(400), None),
        ]);
        assert_eq!(blocks_of(&spaced), vec!["th", "em"]);
    }

    /// **Abutting runs of one table cell, and of one list item, join with no space** (`-v12`).
    /// A producer that draws a glyph a run projected a cell as `M I S S I O N` and a list item
    /// as `re ga rding`, neither of which the page draws. A run across a word gap keeps the
    /// space this exporter writes.
    #[test]
    fn abutting_runs_in_a_cell_and_in_a_list_item_join_without_a_space() {
        let build = |locator: Option<StructuralLocator>| {
            let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
            let page = PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index: 1,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            };
            // Median glyph 250, so a word gap of 62: `M` and `ission` abut, `ready` is 300 on.
            let nodes: Vec<Node> = [
                ("M", 7200, 300),
                ("ission", 7500, 1500),
                ("ready", 9300, 1000),
            ]
            .iter()
            .enumerate()
            .map(|(i, (t, x, a))| {
                let ordinal = i as u32 + 1;
                placed_run(
                    &mut alloc,
                    &page.id,
                    ordinal,
                    t,
                    locator.clone(),
                    *x,
                    7200,
                    Some(*a),
                    None,
                )
            })
            .collect();
            (alloc, page, nodes)
        };

        let (alloc, page, nodes) = build(None);
        let a = artifact_of(repr_of_table(
            alloc,
            page,
            nodes,
            1,
            1,
            &[cell(0, 0, &[0, 1, 2])],
        ));
        assert_eq!(a.markdown, "| Mission ready |\n| --- |\n");

        let body = Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid: 1,
                role_path: ["Document", "L", "LI", "LBody"].map(String::from).to_vec(),
                standard_role_path: None,
                element_id: None,
                block_element: None,
                derivation: DerivationClass::Extracted,
            }
            .into(),
        ));
        let (_, page, nodes) = build(body);
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        let list = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
        assert_eq!(artifact_of(list).markdown, "- Mission ready\n");
    }

    /// **A run left out does not decide whether the runs around it abut** (CodeRabbit on PR #89).
    ///
    /// The `-v12` list-item rule asks whether this run abuts the one before it, and it asked
    /// `payload.nodes[i - 1]` — the previous node in the RECORD, dropped or not. So a run the
    /// projection left out still decided the separator for the run after it, and two fragments of
    /// one word that abut came out with a space between them. **Coverage cannot catch this**: the
    /// space is `syntax`, so the census balances either way, which is why four corpora and four
    /// reviews missed it. The same lookup is in `crate::html` and moved with this one.
    #[test]
    fn a_run_left_out_does_not_decide_whether_its_neighbours_abut() {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let body = Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid: 1,
                role_path: ["Document", "L", "LI", "LBody"].map(String::from).to_vec(),
                standard_role_path: None,
                element_id: None,
                block_element: None,
                derivation: DerivationClass::Extracted,
            }
            .into(),
        ));
        // `M` ends at 7500 and `ission` starts there: two fragments of one word. Between them in
        // the record sits a run the document drew off the page entirely.
        let nodes: Vec<Node> = [
            ("M", 7200, 300),
            ("ELSEWHERE", 70000, 2700),
            ("ission", 7500, 1500),
        ]
        .iter()
        .enumerate()
        .map(|(i, (t, x, a))| {
            placed_run(
                &mut alloc,
                &page.id,
                i as u32 + 1,
                t,
                body.clone(),
                *x,
                7200,
                Some(*a),
                None,
            )
        })
        .collect();
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        let measured = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
        // `off_page_at` also declares the limitation the seal requires beside an absent box.
        let a = artifact_of(off_page_at(&measured, &[1]));
        assert_eq!(
            a.markdown, "- Mission\n",
            "the run left out must not put a space between two fragments that abut"
        );
        assert!(a.coverage.balances());
    }

    /// The cross-page list fixture: `First` ending at 8200 on page 1, `word` starting at 8200 on
    /// page 2 with the same baseline, and an omitted off-page run between them. Shared, because
    /// `-v12` requires both projections to move together and the HTML half of the guard was
    /// otherwise untested (CodeRabbit on PR #89).
    pub(crate) fn cross_page_list_repr() -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = |alloc: &mut IdAllocator, index: u32| PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let (p1, p2) = (page(&mut alloc, 1), page(&mut alloc, 2));
        let body = Some(StructuralLocator::PdfTagged(
            PdfTaggedLocator {
                mcid: 1,
                role_path: ["Document", "L", "LI", "LBody"].map(String::from).to_vec(),
                standard_role_path: None,
                element_id: None,
                block_element: None,
                derivation: DerivationClass::Extracted,
            }
            .into(),
        ));
        // `First` ends at 8200 on page 1 and `word` starts at 8200 on page 2, same baseline, so
        // the coordinates line up across the boundary. The off-page run sits between them.
        let mut nodes = vec![
            placed_run(
                &mut alloc,
                &p1.id,
                1,
                "First",
                body.clone(),
                7200,
                7200,
                Some(1000),
                None,
            ),
            placed_run(
                &mut alloc,
                &p2.id,
                1,
                "ELSEWHERE",
                body.clone(),
                70000,
                7200,
                Some(2700),
                None,
            ),
            placed_run(
                &mut alloc,
                &p2.id,
                2,
                "word",
                body.clone(),
                8200,
                7200,
                Some(800),
                None,
            ),
        ];
        // `placed_run` hardcodes `PdfLocator { page: 1 }` and `parent` was already `p2.id`, so
        // without this the runs share a locator page: the test passed under a `parent` guard and
        // FAILED under the one that shipped. It discriminated, in the wrong direction. Moving
        // both, as the repo's own multi-page fixture does, pins the behaviour under either
        // notion — and so distinguishes neither, which is the open question, not a settled one.
        for n in &mut nodes[1..] {
            if let NativeLocator::Pdf(at) = &mut n.native_locator {
                at.page = 2;
            }
        }
        let geometry = nodes
            .iter()
            .map(|n| NodeGeometry {
                node: n.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
            })
            .collect();
        let measured =
            DocumentRepresentation::seal(payload(nodes, vec![p1, p2]), geometry).unwrap();
        off_page_at(&measured, &[1])
    }

    /// **Two runs on DIFFERENT pages never abut** (CodeRabbit on PR #89, against the fix above).
    ///
    /// `cell_runs_abut`'s geometric clauses compare page-RELATIVE origins and never ask which
    /// page, so two runs whose coordinates line up either side of a page boundary join with no
    /// space.
    ///
    /// **This PREDATES the predecessor change, and an earlier draft of this comment said it did
    /// not.** With nothing dropped between them `prev_kept` IS `nodes[i - 1]`, which at a
    /// boundary is already the last run of the page before, and the join already fired. Reaching
    /// back past a dropped run widens the reach; it did not create the hole.
    ///
    /// **Which page is asked, and the limit of what this test proves.** The locator's, because
    /// the origins it guards are stated in that frame. An earlier draft said "as every other
    /// geometric comparison here asks it" and that was FALSE: the pairwise join predicates above
    /// — `body_line_continues`, `unit_gap_continues`, `label_line_continues` — all gate on
    /// `parent`, and only the key builders use `loc.page`. The choice is unobservable in
    /// practice, because `represent.rs` sets a run's `parent` and its `PdfLocator::page` from the
    /// same page, so the two cannot disagree on a record this engine wrote. **The fixture below
    /// moves both, so it pins "different pages" under either notion and distinguishes neither.**
    #[test]
    fn two_runs_on_different_pages_do_not_abut() {
        let a = artifact_of(cross_page_list_repr());
        assert_eq!(
            a.markdown, "- First word\n",
            "runs on different pages must not join as one word, and the item must survive"
        );
        assert!(a.coverage.balances());
    }

    /// **A run whose advance is the column pitch is not joined onto the next cell** — the test
    /// this rule is shaped around.
    ///
    /// `advance` is not an ink width. A chemistry paper draws a
    /// table row's `AC` at `origin_x` 31 181 with an advance of 12 053 — 6 026 per glyph against
    /// a font median of ~330 — so `origin_x + advance` lands inside the *next cell* and a
    /// one-sided gap test reads ~0 across 120 pt of white space, emitting `ACAA`. Capping the
    /// reach at `glyphs × the document's own reference` is the only clause that refuses it: the
    /// pair is ink-contiguous under [`ink_contiguous`], and it also passes a bound scaled by the
    /// run's *own* pitch, because an inflated advance loosens that bound in step.
    #[test]
    fn a_run_whose_advance_is_the_column_pitch_is_not_joined() {
        let mut specs = corroborating(6);
        specs.push(("AC", None, 31181, 7200, Some(12053), None));
        specs.push(("AA", None, 43229, 7200, Some(660), None));
        assert!(
            !joined_block(&specs, "ACAA"),
            "the cell pitch was read as an ink width"
        );
    }

    /// **A run drawn at the same origin is drawn over, not after.** 103 such pairs occur in 153
    /// corpus documents and 98 are byte-identical duplicates — an overprinted bold effect.
    #[test]
    fn a_run_drawn_at_the_same_origin_is_not_joined() {
        let mut specs = corroborating(2);
        specs.push(("图说", None, 7200, 7200, Some(660), None));
        specs.push(("图说", None, 7200, 7200, Some(660), None));
        assert!(!joined_block(&specs, "图说图说"));
    }

    /// **A run drawn to the left of the open one is a backward jump, not the next ink.**
    #[test]
    fn a_run_drawn_to_the_left_is_not_joined() {
        let mut specs = corroborating(2);
        specs.push(("Diversified", None, 27000, 7200, Some(660), None));
        specs.push(("Fast", None, 7407, 7200, Some(660), None));
        assert!(!joined_block(&specs, "DiversifiedFast"));
    }

    /// **A hyphen inside a line is the author's, and a geometric join keeps it** (disaster 4).
    ///
    /// `cfpb-home-loan-toolkit` p24 draws `non-escrowed` as `non-`, `escr`, `o`, `w` … at one
    /// baseline, and the hyphen rule produced `nonescr`. The fallback concatenates verbatim, so
    /// the only way it can fail is by deleting a character it was never asked to touch.
    #[test]
    fn a_hyphen_inside_a_line_is_kept_when_geometry_joins() {
        let mut specs = corroborating(2);
        specs.push(("non-", None, 7200, 7200, Some(660), None));
        specs.push(("escr", None, 7860, 7200, Some(660), None));
        assert!(joined_block(&specs, "non-escr"), "the hyphen was dropped");
    }

    /// **A space the page drew as its own run is still the space the page drew** (disaster 3).
    ///
    /// The whitespace-only run is skipped before any join state sees it, which is how an earlier
    /// draft produced `backupwithholding` on `irs-fw9`. Here the three runs carry no declaration
    /// at all, so the fallback must carry `pending_space` across the skip — and must carry the
    /// *reach* across it too, or the block breaks at every drawn space.
    #[test]
    fn a_skipped_whitespace_run_is_the_space_the_page_drew_here_too() {
        let mut specs = corroborating(2);
        specs.push(("backup", None, 7200, 7200, Some(660), None));
        specs.push((" ", None, 7860, 7200, Some(200), None));
        specs.push(("withholding", None, 8060, 7200, Some(660), None));
        assert!(joined_block(&specs, "backup withholding"));
    }

    /// **A space drawn in a font that draws nothing else still carries the line** (folded into
    /// `-v12`), as Word draws them: `FUTURE` and `AGENDA` in `F1`, the space between them in `G6`.
    /// One space in such a font corroborates nothing, so the line still breaks at it.
    #[test]
    fn a_space_in_a_font_of_spaces_alone_carries_the_line() {
        let project = |spaces_in_g6: usize| {
            let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
            let page = PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index: 1,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            };
            let mut specs = corroborating(2);
            specs.push(("FUTURE", None, 7200, 7200, Some(4930), None));
            specs.push((" ", None, 12130, 7200, Some(290), None));
            specs.push(("AGENDA", None, 12420, 7200, Some(5594), None));
            specs.push((" ", None, 40000, 50000, Some(290), None));
            let mut nodes: Vec<Node> = specs
                .iter()
                .enumerate()
                .map(|(i, (t, l, x, y, a, r))| {
                    placed_run(
                        &mut alloc,
                        &page.id,
                        i as u32 + 1,
                        t,
                        l.clone(),
                        *x,
                        *y,
                        *a,
                        *r,
                    )
                })
                .collect();
            for node in nodes
                .iter_mut()
                .filter(|n| n.text == " ")
                .take(spaces_in_g6)
            {
                if let NodeAttributes::TextRun(a) = &mut node.attributes {
                    a.font_id = "G6".into();
                }
            }
            let line = geometric_blocks(&nodes, &std::collections::BTreeSet::new())
                .into_iter()
                .any(|b| b.text == "FUTURE AGENDA");
            let geometry = nodes
                .iter()
                .map(|n| NodeGeometry {
                    node: n.id.clone(),
                    presence: GeometryPresence::Measured(QRect::new(0, 0, 100, 100).unwrap()),
                })
                .collect();
            let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
            let md = blocks_of(&artifact_of(repr)).contains(&"FUTURE AGENDA".to_string());
            (line, md)
        };
        assert_eq!(project(2), (true, true), "two spaces in G6 measure it");
        assert_eq!(project(1), (false, false), "one space corroborates nothing");
    }

    /// One line of [`project_label_lines`]: its text, its box `x0, y0, x1, y1`, and its level.
    type LabelLine<'a> = (&'a str, (i64, i64, i64, i64), Option<u8>);

    /// Lines, one run each, projected: the labels (level 7) one layout unit, a ranked heading
    /// another, and the rest body text, as `type-size-v5` records them.
    fn project_label_lines(lines: &[LabelLine<'_>]) -> Vec<String> {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let mut nodes = Vec::new();
        let mut geometry = Vec::new();
        for (i, (text, b, level)) in lines.iter().enumerate() {
            let mut node = placed_run(
                &mut alloc,
                &page.id,
                i as u32 + 1,
                text,
                None,
                b.0,
                b.3,
                Some(b.2 - b.0),
                None,
            );
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.inferred_heading = level.is_some();
                a.inferred_heading_level = *level;
                a.layout_unit = Some(match level {
                    Some(7) => 1,
                    Some(_) => 3,
                    None => 2,
                });
            }
            geometry.push(NodeGeometry {
                node: node.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(b.0, b.1, b.2, b.3).unwrap()),
            });
            nodes.push(node);
        }
        let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
        blocks_of(&artifact_of(repr))
    }

    /// A line, one run, for [`project_bold_lines`]: its text, its box, whether it is set bold, and
    /// its layout unit.
    type BoldLine<'a> = (&'a str, (i64, i64, i64, i64), bool, u32);

    /// Lines, one run each, projected as body text set bold or not, each in the layout unit given:
    /// the bold lines one paragraph, the rest the text below it that measures its column.
    fn project_bold_lines(lines: &[BoldLine<'_>]) -> Vec<String> {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let mut nodes = Vec::new();
        let mut geometry = Vec::new();
        for (i, (text, b, bold, unit)) in lines.iter().enumerate() {
            let mut node = placed_run(
                &mut alloc,
                &page.id,
                i as u32 + 1,
                text,
                None,
                b.0,
                b.3,
                Some(b.2 - b.0),
                None,
            );
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.bold = *bold;
                a.layout_unit = Some(*unit);
            }
            geometry.push(NodeGeometry {
                node: node.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(b.0, b.1, b.2, b.3).unwrap()),
            });
            nodes.push(node);
        }
        let repr = DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap();
        blocks_of(&artifact_of(repr))
    }

    /// A tagged line, one run, for [`project_tagged_lines`]: its text, its box, whether it is set
    /// bold, and the structure-tree path its element sits on.
    type TaggedLine<'a> = (&'a str, (i64, i64, i64, i64), bool, &'a [&'a str]);

    /// Lines, one run each, each tagged as an element of its own under `path` and carrying no
    /// layout unit, as a producer that tags every line of a title writes them (decision #85).
    pub(crate) fn tagged_lines_repr(lines: &[TaggedLine<'_>]) -> DocumentRepresentation {
        tagged_lines_with(lines, |_, _| {})
    }

    /// [`tagged_lines_repr`], with `set` given each line's index and run attributes to amend.
    fn tagged_lines_with(
        lines: &[TaggedLine<'_>],
        set: impl Fn(usize, &mut crate::TextRunAttributes),
    ) -> DocumentRepresentation {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let mut nodes = Vec::new();
        let mut geometry = Vec::new();
        for (i, (text, b, bold, path)) in lines.iter().enumerate() {
            let element = u32::try_from(i).unwrap() + 100;
            let mut node = placed_run(
                &mut alloc,
                &page.id,
                i as u32 + 1,
                text,
                tagged_in(i64::from(element), path, Some(element)),
                b.0,
                b.3,
                Some(b.2 - b.0),
                None,
            );
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.bold = *bold;
                set(i, a);
            }
            geometry.push(NodeGeometry {
                node: node.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(b.0, b.1, b.2, b.3).unwrap()),
            });
            nodes.push(node);
        }
        DocumentRepresentation::seal(payload(nodes, vec![page]), geometry).unwrap()
    }

    fn project_tagged_lines(lines: &[TaggedLine<'_>]) -> Vec<String> {
        blocks_of(&artifact_of(tagged_lines_repr(lines)))
    }

    /// **A tagged title's lines read on where the next opens lowercase or its column wrapped it**
    /// (decision #85): a producer that tags every line of a title as an element of its own leaves
    /// no layout unit for #81's test, so the bold lines in a row stand for the unit and the body
    /// lines straight below measure the column. A line opening in capitals with room for its first
    /// word above keeps its line, as do lines under another kind of parent, a line not set bold,
    /// and a line after a sentence's end; a broken word still closes up.
    #[test]
    fn a_tagged_titles_lines_read_on() {
        const P: &[&str] = &["Document", "Sect", "P"];
        let body = |column: i64| -> Vec<TaggedLine<'static>> {
            vec![
                (
                    "Cushioning the effects of",
                    (7200, 9600, column, 10600),
                    false,
                    P,
                ),
                (
                    "such volatility and loss",
                    (7200, 10700, column - 400, 11700),
                    false,
                    P,
                ),
            ]
        };
        let title = |lines: &[TaggedLine<'static>], column: i64| {
            let mut all = lines.to_vec();
            all.extend(body(column));
            project_tagged_lines(&all)
        };
        let three = title(
            &[
                ("Building resilience", (7200, 6300, 15000, 7300), true, P),
                ("across markets", (7200, 7400, 13000, 8400), true, P),
                ("and society", (7200, 8500, 11000, 9500), true, P),
            ],
            40000,
        );
        assert_eq!(
            three[0], "**Building resilience across markets and society**",
            "{three:?}"
        );
        let pair =
            |second: &'static str, column: i64, path: &'static [&'static str], bold: bool| {
                title(
                    &[
                        ("Notice of a public", (7200, 6300, 19000, 7300), true, P),
                        (second, (7200, 7400, 12000, 8400), bold, path),
                    ],
                    column,
                )
            };
        assert_eq!(
            pair("Hearing held", 40000, P, true)[0],
            "**Notice of a public**"
        );
        assert_eq!(
            pair("Hearing held", 19500, P, true)[0],
            "**Notice of a public Hearing held**"
        );
        assert_eq!(
            pair("hearing held", 40000, &["Document", "Div", "P"], true)[0],
            "**Notice of a public**"
        );
        assert_eq!(
            pair("hearing held", 40000, P, false)[0],
            "**Notice of a public**"
        );
        let ended = title(
            &[
                ("Notice of a public.", (7200, 6300, 19000, 7300), true, P),
                ("hearing held", (7200, 7400, 12000, 8400), true, P),
            ],
            40000,
        );
        assert_eq!(ended[0], "**Notice of a public.**");

        // The column is the body straight below, not a wider line further down the page.
        let mut far = vec![
            ("Notice of a public", (7200, 6300, 19000, 7300), true, P),
            ("Hearing held", (7200, 7400, 12000, 8400), true, P),
        ];
        far.extend(body(19500));
        far.push((
            "Elsewhere on the page",
            (30000, 12000, 40000, 13000),
            false,
            P,
        ));
        far.push((
            "A line set across the whole page width",
            (7200, 14000, 50000, 15000),
            false,
            P,
        ));
        assert_eq!(
            project_tagged_lines(&far)[0],
            "**Notice of a public Hearing held**"
        );

        let broken = title(
            &[
                ("Building resilience", (7200, 6300, 15000, 7300), true, P),
                ("perfor-", (7200, 7400, 10000, 8400), true, P),
                ("mance and", (7200, 8500, 11000, 9500), true, P),
            ],
            40000,
        );
        assert_eq!(
            &broken[..2],
            ["**Building resilience**", "**performance and**"],
            "{broken:?}"
        );

        let joins = artifact_of(tagged_lines_repr(&[
            ("Building resilience", (7200, 6300, 15000, 7300), true, P),
            ("across markets", (7200, 7400, 13000, 8400), true, P),
        ]))
        .coverage
        .structural_erasures
        .iter()
        .find(|e| e.code == LAYOUT_UNIT_LINE_JOINS)
        .map_or(0, |e| e.count);
        assert_eq!(joins, 1);
    }

    /// **A heading the rule read on a tagged page is one heading across the lines it is set on**
    /// (decision #94): the next line of its level under one parent element, straight below it
    /// within its height and over it, continues it. A line after a sentence's end or a colon, a
    /// line opening with a number, another level, another parent, a gap wider than a line, a line
    /// beside it rather than below, and capitals over a line that is not keep their lines; and
    /// labels there join under one parent element only.
    #[test]
    fn a_tagged_headings_lines_are_one_heading() {
        const P: &[&str] = &["Document", "Sect", "P"];
        let project = |lines: &[TaggedLine<'_>], levels: &[u8]| {
            let levels = levels.to_vec();
            blocks_of(&artifact_of(tagged_lines_with(lines, |i, a| {
                if let Some(&level) = levels.get(i) {
                    a.inferred_heading = true;
                    a.inferred_heading_level = (level > 1).then_some(level);
                }
            })))
        };
        let two = |first: &'static str, second: &'static str| -> Vec<TaggedLine<'static>> {
            vec![
                (first, (7200, 6300, 30000, 8300), false, P),
                (second, (7200, 8500, 20000, 10500), false, P),
            ]
        };
        assert_eq!(
            project(&two("The 2026 State of AI", "Agents Report"), &[1, 1]),
            ["# The 2026 State of AI Agents Report"]
        );
        for (first, second) in [
            ("Press contacts:", "Jean-Baptiste Froville"),
            ("The state of the report.", "Agents Report"),
            ("Is this the state?", "Agents Report"),
            ("The state of AI!", "Agents Report"),
            ("The state of AI-", "Agents Report"),
            ("The 2026 State of AI", "2. Agents Report"),
            ("THE 2026 STATE OF AI", "Agents Report"),
        ] {
            assert_eq!(
                project(&two(first, second), &[1, 1]).len(),
                2,
                "{first} / {second}"
            );
        }
        assert_eq!(
            project(&two("The 2026 State of AI", "Agents Report"), &[1, 2]),
            ["# The 2026 State of AI", "## Agents Report"]
        );
        let mut parents = two("The 2026 State of AI", "Agents Report");
        parents[1].3 = &["Document", "Div", "P"];
        assert_eq!(project(&parents, &[1, 1]).len(), 2);
        let mut apart = two("The 2026 State of AI", "Agents Report");
        apart[1].1 = (7200, 10600, 20000, 12600);
        assert_eq!(project(&apart, &[1, 1]).len(), 2, "a gap wider than a line");
        let mut beside = two("The 2026 State of AI", "Agents Report");
        beside[1].1 = (31000, 8500, 45000, 10500);
        assert_eq!(project(&beside, &[1, 1]).len(), 2, "beside, not below");
        let mut left = two("The 2026 State of AI", "Agents Report");
        left[1].1 = (1000, 8500, 7000, 10500);
        assert_eq!(project(&left, &[1, 1]).len(), 2, "left of it, not below");
        let mut above = two("The 2026 State of AI", "Agents Report");
        above[1].1 = (7200, 4100, 20000, 6100);
        assert_eq!(project(&above, &[1, 1]).len(), 2, "above, not below");
        // The next page's line set where this one's would be is on another page.
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let pages: Vec<PageRecord> = (1..=2)
            .map(|index| PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index,
                width: 61200,
                height: 79200,
                rotation: 0,
                turn: 0,
                visible: None,
                drawn_boxes: Vec::new(),
            })
            .collect();
        let (mut nodes, mut geometry) = (Vec::new(), Vec::new());
        for (i, (text, b, _, path)) in two("The 2026 State of AI", "Agents Report")
            .iter()
            .enumerate()
        {
            let element = u32::try_from(i).unwrap() + 100;
            let mut node = placed_run(
                &mut alloc,
                &pages[i].id,
                1,
                text,
                tagged_in(i64::from(element), path, Some(element)),
                b.0,
                b.3,
                Some(b.2 - b.0),
                None,
            );
            if let NativeLocator::Pdf(at) = &mut node.native_locator {
                at.page = pages[i].index;
            }
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.inferred_heading = true;
            }
            geometry.push(NodeGeometry {
                node: node.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(b.0, b.1, b.2, b.3).unwrap()),
            });
            nodes.push(node);
        }
        let paged = DocumentRepresentation::seal(payload(nodes, pages), geometry).unwrap();
        assert_eq!(blocks_of(&artifact_of(paged)).len(), 2, "another page");

        let labels = |path: &'static [&'static str]| {
            project(
                &[
                    ("Select Board Meeting", (7200, 6300, 19000, 7300), true, P),
                    (
                        "Tuesday, April 22, 2025",
                        (7200, 7400, 12000, 8400),
                        true,
                        path,
                    ),
                    ("The board met", (7200, 9600, 19500, 10600), false, P),
                ],
                &[7, 7],
            )
        };
        assert_eq!(
            labels(&["Document", "Div", "P"])[0],
            "**Select Board Meeting**"
        );
        // Labels straight below one another under one parent keep their lines where the column did
        // not wrap them: a heading's join is no label's.
        let stacked = project(
            &[
                ("Select Board Meeting", (7200, 6300, 19000, 7300), true, P),
                (
                    "Tuesday, April 22, 2025",
                    (7200, 7400, 12000, 8400),
                    true,
                    P,
                ),
                (
                    "The board met in its usual room",
                    (7200, 9600, 40000, 10600),
                    false,
                    P,
                ),
            ],
            &[7, 7],
        );
        assert_eq!(
            &stacked[..2],
            ["**Select Board Meeting**", "**Tuesday, April 22, 2025**"],
            "{stacked:?}"
        );
    }

    /// **A bold line its column wrapped is one span; bold lines set one under the other keep
    /// theirs** (decision #81, folded into `-v12`): a bold sentence's first line ends a point short
    /// of the column the text below it is set in, where its next line's first word would not fit.
    #[test]
    fn a_bold_line_its_column_wrapped_is_one_span() {
        let project = |first: &str, second: &str, column: i64| {
            project_bold_lines(&[
                (first, (7200, 7200, 19000, 8200), true, 1),
                (second, (7200, 8300, 12000, 9300), true, 1),
                (
                    "A Public Hearing will be",
                    (7200, 9500, column, 10500),
                    false,
                    2,
                ),
                (
                    "held during the Meeting",
                    (7200, 10600, column - 500, 11600),
                    false,
                    2,
                ),
            ])
        };
        let one = |blocks: &[String], text: &str| blocks.iter().any(|b| b == text);
        let wrapped = project("Notice of a public", "hearing held", 19500);
        assert!(
            one(&wrapped, "**Notice of a public hearing held**"),
            "{wrapped:?}"
        );
        // The column leaves room for its next word: its author broke the line.
        let broken = project("Notice of a public", "hearing held", 40000);
        assert!(one(&broken, "**Notice of a public**"), "{broken:?}");
        // A line in capitals over one that is not is a heading over its text.
        let caps = project("NOTICE OF A PUBLIC", "Hearing held today", 19500);
        assert!(one(&caps, "**NOTICE OF A PUBLIC**"), "{caps:?}");
        // A line ending in a hyphen — drawn as a run of its own, which no word closes up across —
        // is read across no space the page never set.
        let hyphen = project_bold_lines(&[
            ("Notice of a Dupont", (7200, 7200, 18700, 8200), true, 1),
            ("-", (18700, 7200, 19000, 8200), true, 1),
            ("Steilacoom hearing", (7200, 8300, 12000, 9300), true, 1),
            (
                "A Public Hearing will be",
                (7200, 9500, 19500, 10500),
                false,
                2,
            ),
        ]);
        assert!(
            !hyphen.iter().any(|b| b.contains("Dupont- Steilacoom")),
            "{hyphen:?}"
        );
        assert!(one(&hyphen, "**Notice of a Dupont-**"), "{hyphen:?}");
        // A next line set bold only in part keeps its line: only a line set bold throughout is
        // one of the bold paragraph's.
        let part = project_bold_lines(&[
            ("Notice of a public", (7200, 7200, 19000, 8200), true, 1),
            ("hearing", (7200, 8300, 10000, 9300), true, 1),
            ("held", (10200, 8300, 12000, 9300), false, 1),
            (
                "A Public Hearing will be",
                (7200, 9500, 19500, 10500),
                false,
                2,
            ),
        ]);
        assert!(one(&part, "**Notice of a public**"), "{part:?}");
        // Body text not set bold keeps its line breaks, wrapped or not (decision #109).
        let plain = project_bold_lines(&[
            ("Notice of a public", (7200, 7200, 19000, 8200), false, 1),
            ("hearing held", (7200, 8300, 12000, 9300), false, 1),
            (
                "A Public Hearing will be",
                (7200, 9500, 19500, 10500),
                false,
                2,
            ),
        ]);
        assert!(one(&plain, "Notice of a public\nhearing held"), "{plain:?}");
    }

    /// **A label its column wrapped is one line; a label its author broke keeps its lines**
    /// (decision #48, folded into `-v12`). `NOTICE OF PUBLIC` ends a point short of the column
    /// its text is set in, where `HEARING` would not fit; each change below parts them.
    #[test]
    fn a_label_its_column_wrapped_is_one_line() {
        let project = |first: &str, second: &str, x: i64, column: i64| {
            project_label_lines(&[
                (first, (7200, 7200, 19000, 8200), Some(7)),
                (second, (x, 8300, x + 4800, 9300), Some(7)),
                (
                    "A Public Hearing will be",
                    (7200, 9500, column, 10500),
                    None,
                ),
                (
                    "held during the Meeting",
                    (7200, 10600, column - 500, 11600),
                    None,
                ),
                (
                    "A line of the next column",
                    (30000, 9500, 60000, 10500),
                    None,
                ),
            ])
        };
        let joined = |blocks: &[String]| blocks.iter().any(|b| b == "NOTICE OF PUBLIC HEARING");
        assert!(joined(&project("NOTICE OF PUBLIC", "HEARING", 7200, 19500)));
        // The column leaves room for `HEARING`: its author broke the line.
        assert!(!joined(&project(
            "NOTICE OF PUBLIC",
            "HEARING",
            7200,
            40000
        )));
        // The first line runs past the column it heads: it is set to another.
        assert!(!joined(&project(
            "NOTICE OF PUBLIC",
            "HEARING",
            7200,
            17900
        )));
        // The second line starts elsewhere, as a centred one does.
        assert!(!joined(&project(
            "NOTICE OF PUBLIC",
            "HEARING",
            8300,
            19500
        )));
        // The second line opens with a number; the first ends a sentence.
        let numbered = project("NOTICE OF PUBLIC", "2 HEARING", 7200, 19500);
        assert!(
            !numbered.iter().any(|b| b.contains("PUBLIC 2")),
            "{numbered:?}"
        );
        let ended = project("NOTICE OF PUBLIC?", "HEARING", 7200, 19500);
        assert!(
            !ended.iter().any(|b| b.contains("PUBLIC? HEARING")),
            "{ended:?}"
        );
        // No text below it, or a heading before any: nothing measures the column.
        let label = [
            ("NOTICE OF PUBLIC", (7200, 7200, 19000, 8200), Some(7)),
            ("HEARING", (7200, 8300, 12000, 9300), Some(7)),
        ];
        let alone = project_label_lines(&label);
        assert!(!joined(&alone), "{alone:?}");
        let headed = project_label_lines(
            &[
                &label[..],
                &[
                    ("Schedule", (7200, 9500, 19500, 10500), Some(1)),
                    (
                        "A Public Hearing will be",
                        (7200, 10600, 19500, 11600),
                        None,
                    ),
                ],
            ]
            .concat(),
        );
        assert!(!joined(&headed), "{headed:?}");
    }

    /// What opens a heading or an item of its own: a number, a roman numeral or a letter closed by
    /// `.` or `)`, or a bullet — and never a word that happens to be one letter.
    #[test]
    fn a_number_or_a_marker_opens_a_label() {
        for text in [
            "2 Scope",
            "3.1. Methods",
            "(4) Terms",
            "IV. Annex",
            "a) Fees",
            "• Item",
        ] {
            assert!(opens_with_label(text), "{text}");
        }
        for text in [
            "A Public Hearing",
            "Abc. Def",
            "HEARING",
            "2024Report",
            "I. ",
        ] {
            assert_eq!(opens_with_label(text), text == "I. ", "{text}");
        }
    }

    /// A font measured by its glyphs keeps that measure: the spaces it also draws state its word
    /// gap, never its pitch.
    #[test]
    fn a_font_with_glyphs_is_measured_by_its_glyphs_not_its_spaces() {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = alloc.next(IdKind::Page).unwrap();
        let nodes: Vec<Node> = [("ab", 660), ("ab", 660), (" ", 290), (" ", 290)]
            .iter()
            .enumerate()
            .map(|(i, (t, a))| {
                placed_run(
                    &mut alloc,
                    &page,
                    i as u32 + 1,
                    t,
                    None,
                    7200,
                    7200,
                    Some(*a),
                    None,
                )
            })
            .collect();
        assert_eq!(
            pitch_reference(&nodes)[&("F1", 2400)],
            FontMeasure {
                pitch: 330,
                space: Some(290)
            }
        );
    }

    /// **A declared run never joins an undeclared one, in either order.** The fallback arm
    /// matches only when both sides carry no key; no corpus measurement exercises this.
    #[test]
    fn a_declared_run_never_joins_an_undeclared_one() {
        let mut fwd = corroborating(2);
        fwd.push(("left", None, 7200, 7200, Some(660), None));
        fwd.push(("right", tagged_at(1), 7860, 7200, Some(660), None));
        assert!(!joined_block(&fwd, "leftright"));

        let mut back = corroborating(2);
        back.push(("left", tagged_at(1), 7200, 7200, Some(660), None));
        back.push(("right", None, 7860, 7200, Some(660), None));
        assert!(!joined_block(&back, "leftright"));
    }

    /// **A visible gap breaks an undeclared block, and no advance is not contiguity.**
    #[test]
    fn a_visible_gap_breaks_an_undeclared_block() {
        let mut gap = corroborating(2);
        gap.push(("left", None, 7200, 7200, Some(660), None));
        gap.push(("right", None, 20000, 7200, Some(660), None));
        assert!(!joined_block(&gap, "leftright"));

        let mut none = corroborating(2);
        none.push(("left", None, 7200, 7200, None, None));
        none.push(("right", None, 7860, 7200, Some(660), None));
        assert!(!joined_block(&none, "leftright"));
    }

    /// **Geometric joins are declared under their own codes, never pooled with declared ones.**
    #[test]
    fn geometric_joins_are_declared_under_their_own_code() {
        let count = |a: &MarkdownArtifact, code: &str| {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map(|e| e.count)
                .unwrap_or(0)
        };
        let abutted = project_lines(&[
            ("Yarr", None, 7200, 7200, Some(1000), None),
            ("ow", None, 8200, 7200, Some(400), None),
        ]);
        assert_eq!(count(&abutted, BASELINE_RUN_JOINS_ABUTTED), 1);
        assert_eq!(count(&abutted, BASELINE_RUN_JOINS_SPACED), 0);
        assert_eq!(count(&abutted, MCID_RUN_JOINS), 0);

        // Corroborated, like every other fixture here: without it the reference pitch is a
        // median of the three runs under test, and the space's own advance is capped below its
        // width by the run it is supposed to be measured against.
        let mut runs = corroborating(2);
        runs.push(("backup", None, 7200, 7200, Some(660), None));
        runs.push((" ", None, 7860, 7200, Some(200), None));
        runs.push(("withholding", None, 8060, 7200, Some(660), None));
        let spaced = project_lines(&runs);
        assert_eq!(count(&spaced, BASELINE_RUN_JOINS_SPACED), 1);
        assert_eq!(count(&spaced, BASELINE_RUN_JOINS_ABUTTED), 0);
    }

    /// **A geometric join never puts two nodes in one segment.** The fallback calls `source`, not
    /// `source_continuing`, so the seam between two runs *this engine* joined stays addressable
    /// to the byte — which is the whole difference between a producer's join and a measured one.
    #[test]
    fn a_geometric_join_never_puts_two_nodes_in_one_segment() {
        let a = project_lines(&[
            ("Yarr", None, 7200, 7200, Some(1000), None),
            ("ow", None, 8200, 7200, Some(400), None),
        ]);
        assert_eq!(blocks_of(&a), vec!["Yarrow"]);
        for seg in a
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source)
        {
            assert_eq!(
                seg.node_ids.len(),
                1,
                "segments: {:?}",
                a.anchor_map.segments
            );
        }
    }

    /// **One element's runs are one block across its marked-content sequences** (decision #84):
    /// Word's export changes sequence at every change of style and at every line, and the element
    /// citing them is the paragraph the document declared. Along a line a run joins where the page
    /// drew a space or no gap, and never drawn back over the run before it — a heading drawn twice
    /// to thicken it stays two lines; onto the next line on a line of its own (decision #126),
    /// where the baseline moved at least a glyph and the line does not end in a hyphen. Two
    /// elements stay two blocks, and so does each half of a page break, a column or a region.
    #[test]
    fn one_elements_runs_are_one_block_across_sequences() {
        let p = |mcid, element| tagged_in(mcid, &["Document", "P"], Some(element));
        let count = |a: &MarkdownArtifact, code: &str| {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map_or(0, |e| e.count)
        };
        let one = project_lines(&[
            ("Total", p(1, 9), 7200, 7200, Some(1000), None),
            (" ", p(2, 9), 8200, 7200, Some(200), None),
            ("revenue", p(3, 9), 8400, 7200, Some(1400), None),
            ("rose", p(4, 9), 7200, 5800, Some(800), None),
        ]);
        assert_eq!(one.markdown, "Total revenue\nrose\n");
        assert_eq!(count(&one, BLOCK_ELEMENT_RUN_JOINS), 2);
        assert_eq!(count(&one, MCID_RUN_JOINS), 0);
        assert!(one.coverage.balances());

        let two = project_lines(&[
            ("Total", p(1, 9), 7200, 7200, Some(1000), None),
            (" ", p(2, 9), 8200, 7200, Some(200), None),
            ("revenue", p(3, 9), 8400, 7200, Some(1400), None),
            ("rose", p(4, 10), 7200, 5800, Some(800), None),
        ]);
        assert_eq!(two.markdown, "Total revenue\n\nrose\n");

        let line = |second: LineSpec<'static>| {
            project_lines(&[("Title", p(1, 9), 7200, 7200, Some(1000), None), second]).markdown
        };
        // Set over it, on the line or just off it: two lines, as the page has them.
        assert_eq!(
            line(("Other", p(2, 9), 7210, 7200, Some(1000), None)),
            "Title\n\nOther\n"
        );
        assert_eq!(
            line(("Other", p(2, 9), 7200, 7150, Some(1000), None)),
            "Title\n\nOther\n"
        );
        // A gap the page drew, with no space in it.
        assert_eq!(
            line(("rose", p(2, 9), 9000, 7200, Some(800), None)),
            "Title\n\nrose\n"
        );
        // Abutting: one word, and the seam between the two runs still addressable.
        let word = project_lines(&[
            ("Tot", p(1, 9), 7200, 7200, Some(600), None),
            ("al", p(2, 9), 7800, 7200, Some(400), None),
            ("rose", p(3, 9), 7200, 5800, Some(800), None),
        ]);
        assert_eq!(word.markdown, "Total\nrose\n");
        let sources = word
            .anchor_map
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Source);
        assert!(
            sources.clone().all(|s| s.node_ids.len() == 1),
            "{:?}",
            word.anchor_map.segments
        );
        assert_eq!(sources.count(), 3);
        // Another region, as a column the reading order reads apart.
        assert_eq!(
            line(("rose", p(2, 9), 7200, 5800, Some(800), Some(2))),
            "Title\n\nrose\n"
        );

        // A line ending in a hyphen keeps its line; one sequence across a line break joins as
        // one sequence always has.
        let hyphen = |mcid| {
            project_lines(&[
                ("Total", p(1, 9), 7200, 7200, Some(1000), None),
                (" ", p(2, 9), 8200, 7200, Some(200), None),
                ("perfor-", p(3, 9), 8400, 7200, Some(1400), None),
                ("mance", p(mcid, 9), 7200, 5800, Some(1000), None),
            ])
            .markdown
        };
        assert_eq!(hyphen(4), "Total perfor-\n\nmance\n");
        assert_eq!(hyphen(3), "Total perfor- mance\n");

        let blocks = |specs: &[LineSpec<'_>]| {
            geometric_blocks(&repr_of_placed(specs).payload().nodes, &Default::default()).len()
        };
        assert_eq!(
            blocks(&[
                ("Total", p(1, 9), 7200, 7200, Some(1000), None),
                (" ", p(2, 9), 8200, 7200, Some(200), None),
                ("revenue", p(3, 9), 8400, 7200, Some(1400), None),
                ("rose", p(4, 9), 7200, 5800, Some(800), None),
            ]),
            1
        );
        assert_eq!(
            blocks(&[
                ("Title", p(1, 9), 7200, 7200, Some(1000), None),
                ("Title", p(2, 9), 7210, 7200, Some(1000), None),
            ]),
            2
        );
        // A space the run's own text ends in, before a gap: one block, as one sequence's.
        assert_eq!(
            blocks(&[
                ("Total ", p(1, 9), 7200, 7200, Some(1200), None),
                ("revenue", p(2, 9), 8600, 7200, Some(1400), None),
                ("rose", p(3, 10), 7200, 5800, Some(800), None),
            ]),
            2
        );
    }

    /// **An element's next line keeps its line break** (decision #126): Chromium's export opens a
    /// sequence at every line of a paragraph, so a field set a line at a time read as one line,
    /// `Designation: **Relationship Manager** Company: ICICI Bank`. A heading stays on one line,
    /// as an ATX heading must; a bold line its column wrapped stays one span; and a line CommonMark
    /// would read as a block of its own, `- Led a team`, stays on the line above.
    #[test]
    fn an_elements_next_line_keeps_its_line_break() {
        let p = |mcid| tagged_in(mcid, &["Document", "P"], Some(9));
        let styled = |specs: &[LineSpec<'_>], bold: &[usize]| {
            artifact_of(with_styles(repr_of_placed(specs), bold, &[])).markdown
        };
        let resume = artifact_of(with_styles(
            repr_of_placed(&[
                ("Designation: ", p(12), 7200, 7200, Some(1300), None),
                ("Relationship Manager", p(13), 8500, 7200, Some(2200), None),
                ("Company: ICICI Bank", p(14), 7200, 5800, Some(2000), None),
            ]),
            &[1],
            &[],
        ));
        assert_eq!(
            resume.markdown,
            "Designation: **Relationship Manager**\nCompany: ICICI Bank\n"
        );
        assert!(resume.coverage.balances());
        // A plain line onto a bold one keeps its break, and so does a bold line onto a bold label.
        let two = |a: &'static str, b: &'static str, bold: &[usize]| {
            styled(
                &[
                    (a, p(1), 7200, 7200, Some(2000), None),
                    (b, p(2), 7200, 5800, Some(2000), None),
                ],
                bold,
            )
        };
        assert_eq!(
            two("Company: ICICI Bank", "Relationship Manager", &[1]),
            "Company: ICICI Bank\n**Relationship Manager**\n"
        );
        assert_eq!(
            styled(
                &[
                    ("Designation: ", p(1), 7200, 7200, Some(1300), None),
                    ("Relationship Manager", p(2), 8500, 7200, Some(2200), None),
                    ("Duration:", p(3), 7200, 5800, Some(900), None),
                    (" 2019", p(4), 8100, 5800, Some(1000), None),
                ],
                &[1, 2],
            ),
            "Designation: **Relationship Manager**\n**Duration:** 2019\n"
        );
        // A line CommonMark reads as a block of its own, or as an underline, stays on the line
        // above, as HTML's one `<p>` holds it.
        for marker in [
            "- Led a team",
            "+ Led a team",
            "* Led a team",
            "> 5 years",
            "# 1",
            "1. Led",
            "1) Led",
            "===",
            "---",
            "```",
            "~~~",
            "<div>",
        ] {
            assert_eq!(
                two("Experience", marker, &[]),
                format!("Experience {marker}\n"),
                "{marker}"
            );
        }
        // Not a marker: a line that only opens with the character keeps its break.
        assert_eq!(two("Experience", "-5 years", &[]), "Experience\n-5 years\n");
        // A marker its runs cut along the line, `1` and `. Led a team`, in one sequence or two, is
        // read whole; and only along the line, so `===` is not read with the next line's word
        // (review of decision #126).
        let split = |second| {
            styled(
                &[
                    ("Experience", p(1), 7200, 7200, Some(2000), None),
                    ("1", p(2), 7200, 5800, Some(500), None),
                    (". Led a team", p(second), 7700, 5800, Some(2000), None),
                ],
                &[],
            )
        };
        assert_eq!(split(3), "Experience 1. Led a team\n");
        assert_eq!(split(2), "Experience 1. Led a team\n");
        assert_eq!(
            styled(
                &[
                    ("Experience", p(1), 7200, 7200, Some(2000), None),
                    ("===", p(2), 7200, 5800, Some(600), None),
                    ("Skills", p(3), 7200, 4400, Some(1200), None),
                ],
                &[],
            ),
            "Experience ===\nSkills\n"
        );

        let h = |mcid| tagged_in(mcid, &["Document", "H1"], Some(9));
        let heading = project_lines(&[
            ("Annual report", h(1), 7200, 7200, Some(2600), None),
            ("for 2025", h(2), 7200, 5800, Some(1600), None),
        ]);
        assert_eq!(heading.markdown, "# Annual report for 2025\n");
        // A block a heading opened keeps one line past a next line read as no heading.
        let opened = artifact_of(with_inferred_headings(
            repr_of_placed(&[
                ("Annual report", p(1), 7200, 7200, Some(2600), None),
                ("for 2025", p(2), 7200, 5800, Some(1600), None),
                ("and 2026", p(3), 7200, 4400, Some(1600), None),
            ]),
            &[0],
        ));
        assert_eq!(opened.markdown, "# Annual report for 2025 and 2026\n");

        // A bold line its column wrapped (decision #85: it opens lowercase) stays one span, and so
        // does any bold line onto a bold one: a paragraph set bold across a full column. A short
        // bold line over another reads as one span too, which no geometry of two lines can part
        // from a wrap.
        assert_eq!(
            two("Building resilience", "across markets", &[0, 1]),
            "**Building resilience across markets**\n"
        );
        assert_eq!(
            two(
                "Contact the Funds Service Center at",
                "JPMorgan Funds for a prospectus.",
                &[0, 1]
            ),
            "**Contact the Funds Service Center at JPMorgan Funds for a prospectus.**\n"
        );
        assert_eq!(
            two("ICICI Bank", "Relationship Manager", &[0, 1]),
            "**ICICI Bank Relationship Manager**\n"
        );
    }

    /// **Children of one kind of element join along one line where no element holds them both**
    /// (decision #84): a producer that tags one line as several elements, or a run under none the
    /// file numbers. As an untagged line's runs join — the next ink along the line — and never a
    /// heading with its text, a run under another kind of parent, or a line break; and a word the
    /// line broke opens its block, so it closes up as on an untagged page.
    #[test]
    fn children_of_one_kind_of_element_join_along_one_line() {
        let at = |mcid, path: &[&str]| tagged_in(mcid, path, None);
        let p = &["Document", "P"];
        let a = project_lines(&[
            ("Total", at(1, p), 7200, 7200, Some(1000), None),
            (" ", at(2, p), 8200, 7200, Some(200), None),
            ("revenue", at(3, p), 8400, 7200, Some(1400), None),
            ("rose", at(4, p), 7200, 5800, Some(800), None),
        ]);
        assert_eq!(a.markdown, "Total revenue\n\nrose\n");

        let pair = |first: &[&str], second: &[&str]| {
            project_lines(&[
                ("Total", at(1, first), 7200, 7200, Some(1000), None),
                (" ", at(2, first), 8200, 7200, Some(200), None),
                ("revenue", at(3, second), 8400, 7200, Some(1400), None),
            ])
            .markdown
        };
        assert_eq!(pair(p, &["Document", "Sect", "P"]), "Total\n\nrevenue\n");
        assert_eq!(pair(&["Document", "H1"], p), "# Total\n\nrevenue\n");

        let broken = project_lines(&[
            ("Total", at(1, p), 7200, 7200, Some(1000), None),
            (" ", at(2, p), 8200, 7200, Some(200), None),
            ("perfor-", at(3, p), 8400, 7200, Some(1400), None),
            ("mance", at(4, p), 7200, 5800, Some(1000), None),
        ]);
        assert_eq!(broken.markdown, "Total\n\nperformance\n");

        // A sequence that crosses a line break takes the open line with it, so the next one
        // along that line is read on it.
        let moved = project_lines(&[
            ("Total", at(1, p), 7200, 7200, Some(1000), None),
            ("rose", at(1, p), 7200, 5800, Some(800), None),
            (" ", at(2, p), 8000, 5800, Some(200), None),
            ("sharply", at(3, p), 8200, 5800, Some(1400), None),
        ]);
        assert_eq!(moved.markdown, "Total rose sharply\n");
    }

    // -----------------------------------------------------------------------------------
    // Auto-tagging S3 — a sequence this engine wrote is no declaration
    // -----------------------------------------------------------------------------------

    /// **Two runs of one computed sequence on different baselines do NOT join; the same runs
    /// under an author's declaration do** (scope §4.3).
    ///
    /// Under `Extracted` the arm is v2.2-S1's: the producer said the two runs were one thing,
    /// and a line break inside one sequence renders as a space. Under `Computed` the producer is
    /// this engine, `group_key` answers `None`, and the undeclared path refuses to cross a
    /// baseline exactly as it does on the untagged original — the pair is the one
    /// `runs_with_no_declaration_join_only_along_one_baseline` keeps apart. Both projections and
    /// the grounding's grouping go through the one function, so the block rule is asserted on
    /// the Markdown and on `geometric_blocks` here.
    #[test]
    fn a_computed_sequence_never_joins_across_a_baseline() {
        let apart = |derivation: DerivationClass| -> Vec<LineSpec<'static>> {
            vec![
                (
                    "first",
                    tagged_as(4, derivation),
                    7200,
                    7200,
                    Some(1000),
                    None,
                ),
                (
                    "second",
                    tagged_as(4, derivation),
                    8200,
                    9600,
                    Some(1000),
                    None,
                ),
            ]
        };
        assert_eq!(
            blocks_of(&project_lines(&apart(DerivationClass::Extracted))),
            vec!["first second"],
            "an author's sequence joins across its own line break"
        );
        assert_eq!(
            blocks_of(&project_lines(&apart(DerivationClass::Computed))),
            vec!["first", "second"],
            "this engine's sequence is no licence to weld across a baseline"
        );
        assert_eq!(
            blocks_of_nodes(&apart(DerivationClass::Extracted)),
            vec!["firstsecond"]
        );
        assert_eq!(
            blocks_of_nodes(&apart(DerivationClass::Computed)),
            vec!["first", "second"]
        );
    }

    /// **A computed sequence takes the undeclared path, not a third one.** Ink-contiguous along
    /// one baseline the two runs still join; the join is declared under the geometric code and
    /// never `MCID_RUN_JOINS`; the seam stays addressable — two `source` segments, never one —
    /// because the contiguity is this engine's and not the document's; and the artifact is the
    /// untagged pair's, field for field. That equality is what lets an engine-tagged document
    /// project as its untagged twin.
    #[test]
    fn a_computed_sequence_joins_only_as_an_undeclared_run_would() {
        let count = |a: &MarkdownArtifact, code: &str| {
            a.coverage
                .structural_erasures
                .iter()
                .find(|e| e.code == code)
                .map(|e| e.count)
                .unwrap_or(0)
        };
        let computed = project_lines(&[
            (
                "Yarr",
                tagged_as(3, DerivationClass::Computed),
                7200,
                7200,
                Some(1000),
                None,
            ),
            (
                "ow",
                tagged_as(3, DerivationClass::Computed),
                8200,
                7200,
                Some(400),
                None,
            ),
        ]);
        let untagged = project_lines(&[
            ("Yarr", None, 7200, 7200, Some(1000), None),
            ("ow", None, 8200, 7200, Some(400), None),
        ]);
        assert_eq!(blocks_of(&computed), vec!["Yarrow"]);
        assert_eq!(computed.markdown, untagged.markdown);
        assert_eq!(computed.anchor_map, untagged.anchor_map);
        assert_eq!(computed.coverage, untagged.coverage);
        assert_eq!(count(&computed, BASELINE_RUN_JOINS_ABUTTED), 1);
        assert_eq!(count(&computed, MCID_RUN_JOINS), 0);
        assert!(
            computed
                .anchor_map
                .segments
                .iter()
                .filter(|s| s.kind == SegmentKind::Source)
                .all(|s| s.node_ids.len() == 1),
            "the seam between two runs this engine joined stays addressable: {:?}",
            computed.anchor_map.segments
        );
    }

    // -----------------------------------------------------------------------------------
    // v2.2-S7 — geometric blocks, the grouping the grounding projection cites
    // -----------------------------------------------------------------------------------

    /// Flag a run's trailing space as one this reader inserted, the way `content.rs` flags a
    /// `TJ` gap it read as a word space.
    ///
    /// A local helper rather than a seventh field on `LineSpec`: one test needs this and every
    /// other caller of `placed_run` would have to carry it.
    fn reader_spaced(mut n: Node) -> Node {
        let last = u32::try_from(n.text.chars().count() - 1).expect("short fixture text");
        if let NodeAttributes::TextRun(a) = &mut n.attributes {
            a.synthesized.push(crate::SynthesizedAt {
                char_index: last,
                reason: "tj-gap".into(),
            });
        }
        n
    }

    /// **A word gap the page opened by moving the cursor keeps the line together** (v2.2-S7).
    ///
    /// The page draws no space glyph; the reader recognises the `TJ` gap, writes a space into the
    /// run's own text and flags it. Before this, the block rule then measured that same gap
    /// against the 12-centipoint quantization epsilon, called it a break, and emitted one word per
    /// block — 296 of 735 documents of a corpus projected that way.
    ///
    /// The gap here is 300 centipoints against a 330-centipoint reference: far outside the
    /// epsilon, and exactly the size of the space that is already sitting in `with `'s text.
    #[test]
    fn a_cursor_moved_word_gap_does_not_break_the_line() {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let mut nodes: Vec<Node> = Vec::new();
        // Two corroborating runs so the pitch reference exists, then the pair under test.
        for i in 0..4u32 {
            nodes.push(placed_run(
                &mut alloc,
                &page.id,
                i + 1,
                "ab",
                None,
                40000,
                40000 + i64::from(i) * 2400,
                Some(660),
                None,
            ));
        }
        nodes.push(reader_spaced(placed_run(
            &mut alloc,
            &page.id,
            5,
            "with ",
            None,
            7200,
            7200,
            Some(1320),
            None,
        )));
        nodes.push(placed_run(
            &mut alloc,
            &page.id,
            6,
            "a",
            None,
            8820,
            7200,
            Some(330),
            None,
        ));
        let owned = std::collections::BTreeSet::new();
        let joined = geometric_blocks(&nodes, &owned)
            .into_iter()
            .any(|b| b.text.contains("with a"));
        assert!(
            joined,
            "a gap the reader already read as a space broke the line anyway"
        );
    }

    fn blocks_of_nodes(specs: &[LineSpec<'_>]) -> Vec<String> {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = specs
            .iter()
            .enumerate()
            .map(|(i, (t, l, x, y, a, r))| {
                placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    t,
                    l.clone(),
                    *x,
                    *y,
                    *a,
                    *r,
                )
            })
            .collect();
        geometric_blocks(&nodes, &std::collections::BTreeSet::new())
            .into_iter()
            .map(|b| b.text)
            .collect()
    }

    /// **A block is the ink, and its text is the runs' own characters concatenated.**
    ///
    /// No separator is invented, because a space the page drew is a run with its own text — which
    /// is why this needs none of the Markdown projection's space rule.
    #[test]
    fn geometric_blocks_join_the_next_ink_along_one_baseline() {
        assert_eq!(
            blocks_of_nodes(&[
                ("Yar", None, 7200, 7200, Some(1000), None),
                ("row", None, 8200, 7200, Some(1000), None),
            ]),
            vec!["Yarrow"]
        );
    }

    /// **A drawn space is a member, not a separator**, so the block text carries it verbatim.
    #[test]
    fn a_drawn_space_is_a_member_of_the_block() {
        assert_eq!(
            blocks_of_nodes(&[
                ("ab", None, 40000, 40000, Some(660), None),
                ("ab", None, 40000, 42400, Some(660), None),
                ("backup", None, 7200, 7200, Some(660), None),
                (" ", None, 7860, 7200, Some(200), None),
                ("withholding", None, 8060, 7200, Some(660), None),
            ])
            .last()
            .unwrap(),
            "backup withholding"
        );
    }

    /// **Tracking is not a word gap, and the page's own space is what says so** (`-v9`).
    ///
    /// A page set with letter-spacing draws each glyph as its own run and leaves a few centipoints
    /// between the boxes — wider than the 12-centipoint quantization epsilon, narrower than
    /// anything the page calls a space. Before this clause every such letter became its own block:
    /// `01030000000103` projected 944 blocks averaging 1.2 characters, and its NID was 0.4456.
    ///
    /// The three runs below are 200 wide with 40 of tracking between them, and the same font draws
    /// a space of 200. Tracking joins; a gap the width of that drawn space does not, so the two
    /// words stay two blocks and no space the page drew is swallowed.
    #[test]
    fn tracking_joins_and_a_drawn_space_width_gap_does_not() {
        // Four runs of one word, 40 centipoints of tracking between each, plus a space run so the
        // font has a measure at all, then a second word one space-width further on.
        assert_eq!(
            blocks_of_nodes(&[
                ("O", None, 10000, 7200, Some(200), None),
                ("n", None, 10240, 7200, Some(200), None),
                ("c", None, 10480, 7200, Some(200), None),
                ("e", None, 10720, 7200, Some(200), None),
                (" ", None, 10960, 7200, Some(200), None),
                ("t", None, 11200, 7200, Some(200), None),
            ]),
            vec!["Once t"],
            "tracking narrower than the drawn space is one block"
        );

        // The same font, and a gap of exactly the space it draws: not narrower, so not joined.
        assert_eq!(
            blocks_of_nodes(&[
                ("a", None, 10000, 7200, Some(200), None),
                (" ", None, 10200, 7200, Some(200), None),
                ("b", None, 10400, 7200, Some(200), None),
                ("c", None, 10640, 7200, Some(200), None),
                ("far", None, 10840 + 200, 7200, Some(200), None),
            ])
            .len(),
            2,
            "a gap the width of the page's own space is a word gap, and breaks the block"
        );
    }

    /// **A block never crosses a baseline**, which is `LineKey` doing the same job it does in the
    /// projections — and the reason decision #21's territory is untouched.
    #[test]
    fn geometric_blocks_never_cross_a_baseline() {
        assert_eq!(
            blocks_of_nodes(&[
                ("first", None, 7200, 7200, Some(1000), None),
                ("second", None, 8200, 9600, Some(1000), None),
            ]),
            vec!["first", "second"]
        );
    }

    /// **A run a table already claims is its own block**, so no run is grounded twice.
    #[test]
    fn a_table_owned_run_is_never_joined_into_a_prose_block() {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let page = PageRecord {
            id: alloc.next(IdKind::Page).unwrap(),
            index: 1,
            width: 61200,
            height: 79200,
            rotation: 0,
            turn: 0,
            visible: None,
            drawn_boxes: Vec::new(),
        };
        let nodes: Vec<Node> = [("Yar", 7200i64), ("row", 8200)]
            .iter()
            .enumerate()
            .map(|(i, (t, x))| {
                placed_run(
                    &mut alloc,
                    &page.id,
                    i as u32 + 1,
                    t,
                    None,
                    *x,
                    7200,
                    Some(1000),
                    None,
                )
            })
            .collect();
        let mut owned = std::collections::BTreeSet::new();
        owned.insert(nodes[1].id.as_str());
        let blocks: Vec<String> = geometric_blocks(&nodes, &owned)
            .into_iter()
            .map(|b| b.text)
            .collect();
        assert_eq!(blocks, vec!["Yar", "row"]);
    }

    /// Lines over pages, each `(text, page, furniture)`, as [`repr_of_lines`] places them, each
    /// measured from x 7200, 500 a character wide: a header in its page's top tenth, a footer in its
    /// bottom tenth, a body line between. With `artifact`, a furniture line is marked `/Artifact`,
    /// as a tagged page marks it, and not flagged.
    pub(crate) fn paged_repr(
        lines: &[(&str, u32, Option<crate::Furniture>)],
        artifact: bool,
    ) -> DocumentRepresentation {
        let texts: Vec<&str> = lines.iter().map(|l| l.0).collect();
        let one_page = repr_of_lines(&texts);
        let (mut nodes, mut pages) = (
            one_page.payload().nodes.clone(),
            one_page.payload().pages.clone(),
        );
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        alloc.next(IdKind::Page).unwrap();
        let last = lines.iter().map(|l| l.1).max().unwrap_or(1);
        for index in 2..=last {
            pages.push(PageRecord {
                id: alloc.next(IdKind::Page).unwrap(),
                index,
                ..pages[0].clone()
            });
        }
        let mut ordinal = vec![0u32; last as usize + 1];
        for (node, &(_, page, furniture)) in nodes.iter_mut().zip(lines) {
            node.parent = pages[page as usize - 1].id.clone();
            ordinal[page as usize] += 1;
            node.ordinal = ordinal[page as usize];
            if let NativeLocator::Pdf(at) = &mut node.native_locator {
                at.page = page;
            }
            if artifact && furniture.is_some() {
                node.structural_locator = Some(StructuralLocator::PdfArtifact(
                    crate::representation::PdfArtifactLocator { mcid: None },
                ));
            } else if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.furniture = furniture;
            }
        }
        let geometry = nodes
            .iter()
            .zip(lines)
            .map(|(n, &(text, _, furniture))| {
                let y = match furniture {
                    Some(crate::Furniture::Header) => 300,
                    Some(crate::Furniture::Footer) => 13800,
                    None => 7000,
                };
                let x1 = 7200 + 500 * (text.chars().count() as i64).max(1);
                NodeGeometry {
                    node: n.id.clone(),
                    presence: GeometryPresence::Measured(QRect::new(7200, y, x1, y + 300).unwrap()),
                }
            })
            .collect();
        DocumentRepresentation::seal(payload(nodes, pages), geometry).unwrap()
    }

    /// `repr` with its nodes edited by `edit`, and the run at each index of `spans` measured
    /// across that span, resealed.
    pub(crate) fn resealed(
        repr: &DocumentRepresentation,
        edit: impl FnOnce(&mut [Node]),
        spans: &[(usize, i64, i64)],
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        edit(&mut payload.nodes);
        let mut geometry = repr.geometry().to_vec();
        for &(k, x0, x1) in spans {
            if let GeometryPresence::Measured(r) = geometry[k].presence {
                geometry[k].presence =
                    GeometryPresence::Measured(QRect::new(x0, r.y0(), x1, r.y1()).unwrap());
            }
        }
        DocumentRepresentation::seal(payload, geometry).unwrap()
    }

    /// A made-up table over runs of a [`paged_repr`] on `page`: `columns` wide, the cell at row `r`
    /// and column `c` the run at `cells[r * columns + c]`, column `c` set across `spans[c]`, its
    /// first row's top `top` down the page and each row `height` tall.
    #[derive(Clone, Copy)]
    pub(crate) struct Grid<'a> {
        pub(crate) page: u32,
        pub(crate) columns: usize,
        pub(crate) cells: &'a [usize],
        pub(crate) spans: &'a [(i64, i64)],
        pub(crate) top: i64,
        pub(crate) height: i64,
    }

    /// [`paged_repr`] with a table read by `rule` over each of `grids`, each cell's run measured
    /// across its cell and every other line that is no furniture over the tables, near the top.
    pub(crate) fn paged_tables(
        lines: &[(&str, u32, Option<crate::Furniture>)],
        grids: &[Grid<'_>],
        rule: &str,
    ) -> DocumentRepresentation {
        let repr = paged_repr(lines, false);
        let mut payload = repr.payload().clone();
        let mut geometry = repr.geometry().to_vec();
        for (k, line) in lines.iter().enumerate() {
            if line.2.is_none() {
                geometry[k].presence =
                    GeometryPresence::Measured(QRect::new(7200, 500, 9000, 800).unwrap());
            }
        }
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        for g in grids {
            let id = alloc.next(IdKind::Table).unwrap();
            let rows = g.cells.len() / g.columns;
            let cells = g
                .cells
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    let (r, c) = (k / g.columns, k % g.columns);
                    let y = g.top + g.height * r as i64;
                    let cell = QRect::new(g.spans[c].0, y, g.spans[c].1, y + g.height).unwrap();
                    geometry[i].presence = GeometryPresence::Measured(cell);
                    crate::TableCellRecord {
                        header: false,
                        id: alloc.next(IdKind::Element).unwrap(),
                        position: crate::TableCellPosition {
                            row: r as u32,
                            column: c as u32,
                            rowspan: 1,
                            colspan: 1,
                            table_id: id.clone(),
                        },
                        geometry: GeometryPresence::Measured(cell),
                        text: payload.nodes[i].text.clone(),
                        node_ids: vec![payload.nodes[i].id.clone()],
                    }
                })
                .collect();
            let (x0, x1) = (g.spans[0].0, g.spans[g.columns - 1].1);
            payload.tables.push(crate::TableRecord {
                id,
                page: payload.pages[g.page as usize - 1].id.clone(),
                geometry: GeometryPresence::Measured(
                    QRect::new(x0, g.top, x1, g.top + g.height * rows as i64).unwrap(),
                ),
                rows: rows as u32,
                columns: g.columns as u32,
                cells,
                derivation: DerivationClass::Computed,
                detection_rule: rule.to_string(),
                locator_check: crate::LocatorCheck {
                    check_id: crate::LOCATOR_CHECK_V1.into(),
                    check_version: "1".into(),
                    outcome: crate::CheckStatus::Ok,
                },
                tagged_check: None,
            });
        }
        DocumentRepresentation::seal(payload, geometry).unwrap()
    }

    pub(crate) const SPANS: [(i64, i64); 2] = [(7200, 20000), (20000, 30000)];

    /// A staff list over two pages: a title, the table's header and first row on page 1 over its
    /// folio, and on page 2, after that page's folio, the header again over the next two rows —
    /// then `more`. The two folios repeat, a number read as any number.
    pub(crate) fn staff(
        more: &[(&'static str, u32, Option<crate::Furniture>)],
    ) -> Vec<(&'static str, u32, Option<crate::Furniture>)> {
        use crate::Furniture::Footer;
        let mut lines = vec![
            ("Staff", 1, None),
            ("Name", 1, None),
            ("Dept", 1, None),
            ("Ann", 1, None),
            ("Audit", 1, None),
            ("Page 1", 1, Some(Footer)),
            ("Page 2", 2, Some(Footer)),
            ("Name", 2, None),
            ("Dept", 2, None),
            ("Bob", 2, None),
            ("Tax", 2, None),
            ("Cy", 2, None),
            ("Legal", 2, None),
        ];
        lines.extend_from_slice(more);
        lines
    }

    pub(crate) const FIRST: Grid<'static> = Grid {
        page: 1,
        columns: 2,
        cells: &[1, 2, 3, 4],
        spans: &SPANS,
        top: 1000,
        height: 400,
    };
    pub(crate) const SECOND: Grid<'static> = Grid {
        page: 2,
        columns: 2,
        cells: &[7, 8, 9, 10, 11, 12],
        spans: &SPANS,
        top: 1000,
        height: 400,
    };

    /// How many GFM tables a Markdown string holds: one delimiter row each.
    fn grids_in(markdown: &str) -> usize {
        markdown.lines().filter(|l| l.starts_with("| ---")).count()
    }

    /// `repr` with its payload edited by `edit`, resealed over the same geometry.
    fn edited(
        repr: &DocumentRepresentation,
        edit: &dyn Fn(&mut crate::representation::RepresentationPayload),
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        edit(&mut payload);
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// The joins Markdown counts on `repr`, its census checked.
    fn joins_in(repr: DocumentRepresentation) -> usize {
        let a = artifact_of(repr);
        assert!(a.coverage.balances());
        erasure(&a, TABLES_JOINED_ACROSS_PAGES)
    }

    /// **A table whose next page repeats its header is one table** (decision #142): that page's
    /// rows follow the first page's, the furniture between the two goes after it, and the join is
    /// counted. The repeated header goes, counted under its own code (decision #151), and stays a
    /// row on request, furniture left out or not. The record keeps both tables.
    #[test]
    fn a_table_whose_next_page_repeats_its_header_is_one_table() {
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        assert_eq!(repr.payload().tables.len(), 2, "the record keeps both");
        let a = artifact_of(repr.clone());
        assert_eq!(
            a.markdown,
            "Staff\n\n| Name | Dept |\n| --- | --- |\n| Ann | Audit |\n| Bob | Tax |\n\
             | Cy | Legal |\n\nPage 1\n\nPage 2\n"
        );
        assert_eq!(erasure(&a, TABLES_JOINED_ACROSS_PAGES), 1);
        assert_eq!(erasure(&a, GFM_ROW_ZERO_SEPARATOR), 1, "one delimiter row");
        assert_eq!(
            bucket(&a, REPEATED_TABLE_HEADER_NOT_PROJECTED),
            Some((8, 2))
        );
        assert!(a.coverage.balances());

        let d = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(
            d.markdown,
            "Staff\n\n| Name | Dept |\n| --- | --- |\n| Ann | Audit |\n| Bob | Tax |\n\
             | Cy | Legal |\n"
        );
        assert_eq!(
            bucket(&d, REPEATED_TABLE_HEADER_NOT_PROJECTED),
            Some((8, 2))
        );
        assert_eq!(erasure(&d, TABLES_JOINED_ACROSS_PAGES), 1);
        assert!(d.coverage.balances());

        let keep = |drop_furniture| {
            artifact_with(
                &repr,
                ProjectionOptions {
                    drop_furniture,
                    keep_repeated_header: true,
                    ..ProjectionOptions::default()
                },
            )
        };
        let k = keep(false);
        assert_eq!(
            k.markdown,
            "Staff\n\n| Name | Dept |\n| --- | --- |\n| Ann | Audit |\n| Name | Dept |\n\
             | Bob | Tax |\n| Cy | Legal |\n\nPage 1\n\nPage 2\n"
        );
        assert_eq!(erasure(&k, TABLES_JOINED_ACROSS_PAGES), 1);
        assert_eq!(bucket(&k, REPEATED_TABLE_HEADER_NOT_PROJECTED), None);
        assert!(k.coverage.balances());
        let k = keep(true);
        assert!(k
            .markdown
            .contains("| Ann | Audit |\n| Name | Dept |\n| Bob | Tax |"));
        assert_eq!(bucket(&k, REPEATED_TABLE_HEADER_NOT_PROJECTED), None);
        assert!(k.coverage.balances());
    }

    /// A table of three pages goes on twice, and is one table; both repeats of its header go.
    #[test]
    fn a_table_of_three_pages_is_one_table() {
        let lines = staff(&[
            ("Page 3", 3, Some(crate::Furniture::Footer)),
            ("Name", 3, None),
            ("Dept", 3, None),
            ("Dee", 3, None),
            ("Ops", 3, None),
        ]);
        let third = Grid {
            page: 3,
            cells: &[14, 15, 16, 17],
            ..FIRST
        };
        let a = artifact_of(paged_tables(
            &lines,
            &[FIRST, SECOND, third],
            crate::TABLE_DETECTION_STROKE_V2,
        ));
        assert_eq!(grids_in(&a.markdown), 1, "{}", a.markdown);
        assert!(a
            .markdown
            .contains("| Ann | Audit |\n| Bob | Tax |\n| Cy | Legal |\n| Dee | Ops |\n"));
        assert_eq!(a.markdown.matches("| Name | Dept |").count(), 1);
        assert_eq!(erasure(&a, TABLES_JOINED_ACROSS_PAGES), 2);
        assert_eq!(
            bucket(&a, REPEATED_TABLE_HEADER_NOT_PROJECTED),
            Some((16, 4))
        );
        assert!(a.coverage.balances());
    }

    /// **Anything that does not say "the same table" keeps two** (review of decision #142), one
    /// change at a time from the joined pair: a next page that does not repeat the header — the
    /// rest of the table, a header of its own, one differing by a letter, one with a hole, two
    /// empty first rows; text between; a page between, or unlike; another column count; a grid
    /// no detector read off the page; tables out of order, or with no rows or columns; a running
    /// head that changes.
    #[test]
    fn two_tables_stay_two_where_anything_says_they_are_not_one() {
        let rule = crate::TABLE_DETECTION_V14;
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], rule);
        assert_eq!(joins_in(repr.clone()), 1);
        let two = |r: DocumentRepresentation, why: &str| {
            let a = artifact_of(r);
            assert!(a.coverage.balances(), "{why}");
            assert_eq!(
                erasure(&a, TABLES_JOINED_ACROSS_PAGES),
                0,
                "{why}: {}",
                a.markdown
            );
        };
        let rest = Grid {
            cells: &[9, 10, 11, 12],
            ..SECOND
        };
        two(
            paged_tables(&staff(&[]), &[FIRST, rest], rule),
            "the rest, no header",
        );
        two(
            edited(&repr, &|p| p.tables[1].cells[1].text = "Dept.".into()),
            "a letter",
        );
        two(
            edited(&repr, &|p| {
                p.tables[1].cells.remove(1);
            }),
            "a hole",
        );
        two(
            edited(&repr, &|p| {
                for (t, k) in [(0, 1), (0, 2), (1, 7), (1, 8)] {
                    p.nodes[k].text = " ".into();
                    let cell = &mut p.tables[t].cells[(k - 1) % 2];
                    cell.text = String::new();
                    cell.node_ids.clear();
                }
            }),
            "empty first rows",
        );
        let mut own = staff(&[]);
        own[7] = ("Region", 2, None);
        own[8] = ("Sales", 2, None);
        two(
            paged_tables(&own, &[FIRST, SECOND], rule),
            "a header of its own",
        );
        // Text between: a heading over the second, a line under the first.
        let mut lines = staff(&[]);
        lines.insert(7, ("Branch office", 2, None));
        let after = Grid {
            cells: &[8, 9, 10, 11, 12, 13],
            ..SECOND
        };
        two(paged_tables(&lines, &[FIRST, after], rule), "a heading");
        let mut lines = staff(&[]);
        lines.insert(5, ("Signed", 1, None));
        two(paged_tables(&lines, &[FIRST, after], rule), "a last line");
        // The page after next; a page of another size, or turned.
        let mut lines = staff(&[]);
        for line in &mut lines[6..] {
            line.1 = 3;
        }
        let third = Grid { page: 3, ..SECOND };
        two(
            paged_tables(&lines, &[FIRST, third], rule),
            "a page between",
        );
        two(edited(&repr, &|p| p.pages[1].width += 1), "a wider page");
        two(edited(&repr, &|p| p.pages[1].height += 1), "a taller page");
        two(
            edited(&repr, &|p| p.pages[1].rotation = 90),
            "a turned page",
        );
        two(
            edited(&repr, &|p| p.pages[1].turn = 90),
            "a page read turned",
        );
        two(
            edited(&repr, &|p| p.pages[0].turn = 90),
            "a first page read turned",
        );
        // A page declared turned and read turned back is in the frame of one declared upright.
        let back = edited(&repr, &|p| {
            p.pages[1].rotation = 90;
            p.pages[1].turn = 270;
        });
        assert_eq!(joins_in(back), 1, "read back upright");
        // Three columns on the next page.
        let lines = staff(&[("x", 2, None), ("y", 2, None), ("z", 2, None)]);
        let wide = Grid {
            columns: 3,
            cells: &[7, 8, 13, 9, 10, 14, 11, 12, 15],
            spans: &[(7200, 20000), (20000, 25000), (25000, 30000)],
            ..SECOND
        };
        two(paged_tables(&lines, &[FIRST, wide], rule), "three columns");
        two(
            edited(&paged_tables(&lines, &[FIRST, wide], rule), &|p| {
                p.tables[1]
                    .cells
                    .retain(|c| (c.position.row, c.position.column) != (0, 2))
            }),
            "three columns under the same two header cells",
        );
        // A grid no detector read off the page, on either side.
        for other in [
            crate::TABLE_DETECTION_TAGGED_V2,
            crate::TABLE_DETECTION_CHARTS_V3,
        ] {
            two(paged_tables(&staff(&[]), &[FIRST, SECOND], other), other);
        }
        for k in [0, 1] {
            two(
                edited(&repr, &|p| {
                    p.tables[k].detection_rule = crate::TABLE_DETECTION_CHARTS_V3.into()
                }),
                "a chart on one side",
            );
        }
        // Out of reading order, as no reader writes it: no join, no panic.
        let swapped = edited(&repr, &|p| p.tables.reverse());
        two(swapped.clone(), "swapped");
        let at = swapped
            .payload()
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        assert_eq!(continued_tables(&swapped, &at), vec![None, None]);
        // No rows, or no columns, on either side.
        two(edited(&repr, &|p| p.tables[1].rows = 0), "no rows second");
        two(edited(&repr, &|p| p.tables[0].rows = 0), "no rows first");
        two(
            edited(&repr, &|p| {
                for t in &mut p.tables {
                    t.columns = 0;
                }
            }),
            "no columns",
        );
        // A running head that names another section, or month, over the second page.
        use crate::Furniture::Header;
        let lines = staff(&[]);
        let mut headed = vec![("Statement for January 2024", 1, Some(Header))];
        headed.extend(lines[..6].iter().copied());
        headed.push(("Statement for February 2024", 2, Some(Header)));
        headed.extend(lines[6..].iter().copied());
        headed.extend([
            ("Statement for February 2024", 3, Some(Header)),
            ("Page 3", 3, Some(crate::Furniture::Footer)),
        ]);
        let (first, second) = (
            Grid {
                cells: &[2, 3, 4, 5],
                ..FIRST
            },
            Grid {
                cells: &[9, 10, 11, 12, 13, 14],
                ..SECOND
            },
        );
        two(
            paged_tables(&headed, &[first, second], rule),
            "another month",
        );
        let numbered = |heads: [&'static str; 3]| {
            headed
                .iter()
                .map(|&(t, page, f)| match f {
                    Some(Header) => (heads[page as usize - 1], page, f),
                    _ => (t, page, f),
                })
                .collect::<Vec<_>>()
        };
        two(
            paged_tables(
                &numbered(["Account 1234", "Account 5678", "Account 5678"]),
                &[first, second],
                rule,
            ),
            "another account, its number alone",
        );
        two(
            paged_tables(
                &numbered(["Statement page 1", "Statement page 2", "Statement page 3"]),
                &[first, second],
                rule,
            ),
            "a number in the head, even one that tracks the page",
        );
        assert_eq!(
            joins_in(paged_tables(
                &numbered(["Account 1234", "Account 1234", "Account 1234"]),
                &[first, second],
                rule
            )),
            1,
            "the same head"
        );
        // The same head drawn as two runs on one page and one on the next.
        let same = numbered([
            "Statement for all",
            "Statement for all",
            "Statement for all",
        ]);
        let mut split = vec![("Statement", 1, Some(Header)), ("for all", 1, Some(Header))];
        split.extend(same[1..].iter().copied());
        let split = paged_tables(
            &split,
            &[
                Grid {
                    cells: &[3, 4, 5, 6],
                    ..FIRST
                },
                Grid {
                    cells: &[10, 11, 12, 13, 14, 15],
                    ..SECOND
                },
            ],
            rule,
        );
        let split = edited(&split, &|p| on_one_line(&mut p.nodes, &[0, 1]));
        assert_eq!(joins_in(split), 1, "the same head in two runs");
        // The running foot is read as the head is, but for folios: numbers one greater on the
        // second page, as a page number is.
        use crate::Furniture::Footer;
        let feet = |feet: [&'static str; 4]| {
            let lines = [
                ("Intro", 1, None),
                (feet[0], 1, Some(Footer)),
                ("Name", 2, None),
                ("Dept", 2, None),
                ("Ann", 2, None),
                ("Audit", 2, None),
                (feet[1], 2, Some(Footer)),
                ("Name", 3, None),
                ("Dept", 3, None),
                ("Bob", 3, None),
                ("Tax", 3, None),
                (feet[2], 3, Some(Footer)),
                (feet[3], 4, Some(Footer)),
            ];
            let grids = [
                Grid {
                    page: 2,
                    cells: &[2, 3, 4, 5],
                    ..FIRST
                },
                Grid {
                    page: 3,
                    cells: &[7, 8, 9, 10],
                    ..FIRST
                },
            ];
            joins_in(paged_tables(&lines, &grids, rule))
        };
        assert_eq!(
            feet([
                "Part A - Page 1",
                "Part A - Page 2",
                "Part A - Page 3",
                "Part A - Page 4"
            ]),
            1,
            "folios"
        );
        assert_eq!(
            feet([
                "Part A - Page 1",
                "Part A - Page 2",
                "Part B - Page 3",
                "Part B - Page 4"
            ]),
            0,
            "another part in the foot"
        );
        assert_eq!(
            feet(["Part 7", "Part 7", "Part 9", "Part 9"]),
            0,
            "another part, its number alone"
        );
        let (seven, nine) = ("Ref 99999999999999999997", "Ref 99999999999999999999");
        assert_eq!(
            feet([seven, seven, nine, nine]),
            0,
            "numbers past any page's"
        );
        assert_eq!(
            feet(["Page 9", "Page 10", "Page 11", "Page 12"]),
            1,
            "a folio's digits grow"
        );
        assert_eq!(
            feet(["Page 1", "Page 2", "Page 3 draft", "Page 4 draft"]),
            0,
            "more in the foot"
        );
        let changed = [
            ("Staff", 1, None),
            ("Name", 1, None),
            ("Dept", 1, None),
            ("Ann", 1, None),
            ("Audit", 1, None),
            ("Annual report", 1, Some(Footer)),
            ("Name", 2, None),
            ("Dept", 2, None),
            ("Bob", 2, None),
            ("Tax", 2, None),
            ("Notes", 2, Some(Footer)),
            ("Annual report", 3, Some(Footer)),
        ];
        let below = Grid {
            cells: &[6, 7, 8, 9],
            ..SECOND
        };
        two(
            paged_tables(&changed, &[FIRST, below], rule),
            "a running foot on the first page alone",
        );
    }

    /// **What may lie between, one change at a time**: an `/Artifact` no page repeats, comments and
    /// spaces the page drew leave the table one; a running head set on one page alone, a note
    /// under the first table, and a heading repeated at each page's head keep two. A record whose
    /// tables interleave, which no reader writes, is read without a join.
    #[test]
    fn what_lies_between_keeps_or_breaks_the_join() {
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        let joins = |edit: &dyn Fn(&mut crate::representation::RepresentationPayload)| {
            joins_in(edited(&repr, edit))
        };
        let flag = |n: &mut Node, f: Option<crate::Furniture>, heading: bool| {
            if let NodeAttributes::TextRun(a) = &mut n.attributes {
                a.furniture = f;
                a.inferred_heading = heading;
            }
        };
        assert_eq!(joins(&|_| {}), 1);
        assert_eq!(
            joins(&|p| {
                p.nodes[6].text = "Draft".into();
                for n in &mut p.nodes[5..7] {
                    flag(n, None, false);
                    n.structural_locator = Some(StructuralLocator::PdfArtifact(
                        crate::representation::PdfArtifactLocator { mcid: None },
                    ));
                }
            }),
            1,
            "/Artifacts no page repeats"
        );
        assert_eq!(
            joins(&|p| {
                for n in &mut p.nodes[5..7] {
                    n.kind = NodeKind::Annotation;
                    n.attributes = NodeAttributes::Annotation(crate::AnnotationAttributes {
                        subtype: "Text".into(),
                        name: None,
                        title: None,
                        flags: Vec::new(),
                        unrecognized_flag_bits: Vec::new(),
                    });
                }
            }),
            1,
            "comments"
        );
        assert_eq!(
            joins(&|p| {
                for n in &mut p.nodes[5..7] {
                    flag(n, None, false);
                    n.text = " ".into();
                }
            }),
            1,
            "drawn spaces"
        );
        assert_eq!(
            joins(&|p| {
                p.nodes[6].text = "Acme Ltd catalogue".into();
                flag(&mut p.nodes[6], Some(crate::Furniture::Header), false);
            }),
            0,
            "a running head on one page"
        );
        assert_eq!(
            joins(&|p| p.nodes[5].text = "Prices exclude VAT".into()),
            0,
            "a note under the first"
        );
        assert_eq!(
            joins(&|p| {
                for n in &mut p.nodes[5..7] {
                    n.text = "Statement".into();
                    flag(n, Some(crate::Furniture::Footer), true);
                }
            }),
            0,
            "a heading the pages repeat"
        );
        assert_eq!(
            joins(&|p| {
                p.tables[0].cells[3].node_ids = vec![p.nodes[9].id.clone()];
                p.tables[0].cells[3].text = p.nodes[9].text.clone();
            }),
            0,
            "interleaved"
        );
    }

    /// **The first must reach the foot of the body, and no picture may stand between** (review of
    /// decision #142): the foot is the lowest any text not furniture, or any table, reaches on a
    /// page of that height, within the taller of the two tables' rows; a picture is a figure
    /// region or a painted image below the first table or above the second, but one placed at the
    /// same place on both pages, as a logo is, is furniture.
    #[test]
    fn a_short_first_table_or_a_picture_between_keeps_two_tables() {
        let rule = crate::TABLE_DETECTION_V14;
        let lower = Grid {
            top: 3000,
            ..SECOND
        };
        assert_eq!(
            joins_in(paged_tables(&staff(&[]), &[FIRST, lower], rule)),
            0,
            "short"
        );
        // The second's taller rows give the first room to stop a row of them short.
        let tall = Grid {
            top: 500,
            height: 600,
            ..SECOND
        };
        assert_eq!(
            joins_in(paged_tables(&staff(&[]), &[FIRST, tall], rule)),
            1,
            "taller rows"
        );
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], rule);
        // A tall last row is no row that did not fit.
        let mut payload = repr.payload().clone();
        let mut geometry = repr.geometry().to_vec();
        for (k, cell) in payload.tables[1].cells.iter_mut().enumerate().skip(4) {
            let r = cell.geometry.measured().unwrap();
            let tall = QRect::new(r.x0(), r.y0(), r.x1(), r.y0() + 3000).unwrap();
            cell.geometry = GeometryPresence::Measured(tall);
            geometry[[11, 12][k - 4]].presence = GeometryPresence::Measured(tall);
        }
        payload.tables[1].geometry =
            GeometryPresence::Measured(QRect::new(7200, 1000, 30000, 4800).unwrap());
        assert_eq!(
            joins_in(DocumentRepresentation::seal(payload, geometry).unwrap()),
            0,
            "a tall last row on the next page"
        );
        // A cell of that row reaching into the next measures no row.
        let reaching = edited(&repr, &|p| {
            let t = &mut p.tables[1];
            t.cells[2].position.rowspan = 2;
            t.cells[2].geometry =
                GeometryPresence::Measured(QRect::new(7200, 1400, 20000, 2200).unwrap());
            t.cells.remove(4);
            t.geometry = GeometryPresence::Measured(QRect::new(7200, 1000, 30000, 2500).unwrap());
            p.nodes[11].text = " ".into();
        });
        assert_eq!(joins_in(reaching), 0, "a body row's cell reaching two rows");
        assert_eq!(
            joins_in(edited(&repr, &|p| {
                p.tables[1].geometry =
                    GeometryPresence::Measured(QRect::new(7200, 1000, 30000, 3000).unwrap())
            })),
            0,
            "a table reaching lower than its text"
        );
        let noted = paged_tables(&staff(&[("Notes", 2, None)]), &[FIRST, SECOND], rule);
        let mut geometry = noted.geometry().to_vec();
        geometry[13].presence =
            GeometryPresence::Measured(QRect::new(7200, 3000, 9000, 3300).unwrap());
        assert_eq!(
            joins_in(DocumentRepresentation::seal(noted.payload().clone(), geometry).unwrap()),
            0,
            "text reaching lower on the next page"
        );
        let figures = |at: &[(usize, i64)]| {
            joins_in(edited(&repr, &|p| {
                p.assurance.capabilities.figures = true;
                for &(page, y) in at {
                    p.figures.push(crate::FigureRecord {
                        page: p.pages[page].id.clone(),
                        geometry: GeometryPresence::Measured(
                            QRect::new(7200, y, 20000, y + 300).unwrap(),
                        ),
                        derivation: DerivationClass::Computed,
                        detection_rule: crate::FIGURE_RULE_V1.into(),
                        runs_inside: Vec::new(),
                    });
                }
            }))
        };
        assert_eq!(figures(&[(1, 600)]), 0, "a figure over the second");
        assert_eq!(figures(&[(0, 2000)]), 0, "a figure under the first");
        assert_eq!(figures(&[(0, 600)]), 1, "a figure over the first");
        assert_eq!(figures(&[(1, 2500)]), 1, "a figure under the second");
        assert_eq!(
            figures(&[(0, 2000), (1, 2000)]),
            1,
            "a figure on both pages"
        );
        // A painted image over the second, read after every run as a reader writes it.
        let mut payload = repr.payload().clone();
        let mut geometry = repr.geometry().to_vec();
        let rect = QRect::new(7200, 600, 20000, 900).unwrap();
        let image = Node {
            id: crate::NodeId::from_parts(IdKind::Image, 1),
            kind: NodeKind::Image,
            parent: payload.pages[1].id.clone(),
            ordinal: 8,
            text: String::new(),
            native_locator: NativeLocator::PdfImage(crate::representation::PdfImageLocator {
                page: 2,
                object: 9,
                generation: 0,
                rect: crate::representation::PaintedRect::Painted(rect),
            }),
            structural_locator: None,
            derivation: DerivationClass::Extracted,
            attributes: NodeAttributes::Image(crate::representation::ImageAttributes {
                stream_sha256: Sha256Hex::parse(format!("sha256:{}", "0".repeat(64))).unwrap(),
                stream_bytes: 0,
                filters: Vec::new(),
                media_type: crate::representation::ImageMediaType::Standalone("image/jpeg".into()),
                pixel_width: None,
                pixel_height: None,
                image_mask: false,
                runs_inside: Vec::new(),
            }),
        };
        geometry.push(NodeGeometry {
            node: image.id.clone(),
            presence: GeometryPresence::Measured(rect),
        });
        payload.nodes.push(image);
        assert_eq!(
            joins_in(DocumentRepresentation::seal(payload, geometry).unwrap()),
            0,
            "an image over the second"
        );
    }

    /// **Only a whole first row equal cell for cell repeats the header, and only a row of single
    /// rows is left out**: a header cell reaching into the row below, the same on both pages,
    /// says one table and stays a row of it.
    #[test]
    fn a_repeated_header_reaching_two_rows_joins_and_stays() {
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        let reaching = edited(&repr, &|p| {
            for t in &mut p.tables {
                t.cells[0].position.rowspan = 2;
                t.cells.remove(2);
            }
            p.nodes[3].text = " ".into();
            p.nodes[9].text = " ".into();
        });
        let a = artifact_of(reaching.clone());
        assert!(a.coverage.balances());
        assert_eq!(erasure(&a, TABLES_JOINED_ACROSS_PAGES), 1);
        assert_eq!(bucket(&a, REPEATED_TABLE_HEADER_NOT_PROJECTED), None);
        // The row under a header two rows deep is the one that did not fit: a taller one gives
        // the first room to stop its height short.
        let mut payload = reaching.payload().clone();
        let mut geometry = reaching.geometry().to_vec();
        for (k, cell) in payload.tables[1].cells.iter_mut().enumerate().skip(3) {
            let r = cell.geometry.measured().unwrap();
            let tall = QRect::new(r.x0(), r.y0(), r.x1(), r.y0() + 800).unwrap();
            cell.geometry = GeometryPresence::Measured(tall);
            geometry[[11, 12][k - 3]].presence = GeometryPresence::Measured(tall);
        }
        payload.tables[1].geometry =
            GeometryPresence::Measured(QRect::new(7200, 1000, 30000, 2600).unwrap());
        assert_eq!(
            joins_in(DocumentRepresentation::seal(payload, geometry).unwrap()),
            1,
            "a taller row under a deeper header"
        );
    }

    /// **Where an author's tree cites the tables, only the tree says they are one**: the second's
    /// first row cited by the very elements, within a table row, that cite the first's header, as
    /// Chrome cites a header it repeats on each page. A repeated header the tree does not cite so
    /// says nothing there; one `/P` citing every run is no table row; a tree this engine wrote is
    /// no author's.
    #[test]
    fn on_a_tagged_page_only_the_tree_joins_two_tables() {
        let repr = paged_tables(&staff(&[]), &[FIRST, SECOND], crate::TABLE_DETECTION_V14);
        let tag =
            |shared: bool, role: &[&str], derivation: DerivationClass, only: Option<usize>| {
                resealed(
                    &repr,
                    |nodes| {
                        for (k, n) in nodes.iter_mut().enumerate() {
                            if only.is_some_and(|o| o != k) {
                                continue;
                            }
                            let object = match k {
                                7 if shared => 1,
                                8 if shared => 2,
                                _ => k as u32,
                            };
                            n.structural_locator = Some(StructuralLocator::PdfTagged(
                                PdfTaggedLocator {
                                    mcid: k as i64,
                                    role_path: role.iter().map(|r| (*r).into()).collect(),
                                    standard_role_path: None,
                                    element_id: None,
                                    block_element: Some(crate::PdfObjectNumber {
                                        object: if role.contains(&"P") && role.len() == 2 {
                                            1
                                        } else {
                                            object
                                        },
                                        generation: 0,
                                    }),
                                    derivation,
                                }
                                .into(),
                            ));
                        }
                    },
                    &[],
                )
            };
        let row = ["Table", "TR", "TD"];
        let extracted = DerivationClass::Extracted;
        assert_eq!(
            joins_in(tag(false, &row, extracted, None)),
            0,
            "own elements"
        );
        assert_eq!(
            joins_in(tag(true, &row, extracted, None)),
            1,
            "the header's"
        );
        assert_eq!(
            joins_in(tag(false, &row, DerivationClass::Computed, None)),
            1
        );
        assert_eq!(
            joins_in(tag(false, &["Document", "P"], extracted, None)),
            0,
            "one /P"
        );
        for k in [1, 7] {
            assert_eq!(
                joins_in(tag(true, &row, extracted, Some(k))),
                0,
                "run {k} alone"
            );
        }
        let unnumbered = resealed(
            &repr,
            |nodes| {
                for k in [1, 2, 7, 8] {
                    nodes[k].structural_locator = Some(StructuralLocator::PdfTagged(
                        PdfTaggedLocator {
                            mcid: k as i64,
                            role_path: row.iter().map(|r| (*r).into()).collect(),
                            standard_role_path: None,
                            element_id: None,
                            block_element: None,
                            derivation: extracted,
                        }
                        .into(),
                    ));
                }
            },
            &[],
        );
        assert_eq!(joins_in(unnumbered), 0, "a header the tree does not number");
        let headless = edited(&tag(false, &row, extracted, None), &|p| {
            p.nodes[7].text = " ".into();
            p.nodes[8].text = " ".into();
            for t in &mut p.tables {
                t.cells.retain(|c| c.position.row > 0);
            }
        });
        assert_eq!(joins_in(headless), 0, "no first row on a tagged pair");
    }

    /// The runs at `indices` set on one baseline, the first's.
    fn on_one_line(nodes: &mut [Node], indices: &[usize]) {
        let y = nodes[indices[0]]
            .native_locator
            .run_locator()
            .unwrap()
            .origin_y;
        for &k in indices {
            if let NativeLocator::Pdf(at) = &mut nodes[k].native_locator {
                at.origin_y = y;
            }
        }
    }

    fn artifact_with(
        repr: &DocumentRepresentation,
        options: ProjectionOptions,
    ) -> MarkdownArtifact {
        let profile = Profile::default();
        to_markdown_with(
            repr,
            &profile.parser_version,
            &profile.profile_sha256().unwrap(),
            &profile.markdown_rule,
            options,
        )
        .expect("projects")
    }

    const DROP_FURNITURE: ProjectionOptions = ProjectionOptions {
        drop_furniture: true,
        infer_lists: false,
        drop_flagged: false,
        keep_repeated_header: false,
        unstyled: false,
        keep_off_page: false,
    };

    const DROP_FLAGGED: ProjectionOptions = ProjectionOptions {
        drop_furniture: false,
        infer_lists: false,
        drop_flagged: true,
        keep_repeated_header: false,
        unstyled: false,
        keep_off_page: false,
    };

    /// **Unstyled text on request** (decision #158): bold, italic, a strikeout and an underline
    /// all go, in both projections; every `source` segment is the one the default writes, so the
    /// text and its anchors stand; the styled runs are counted, and without the option nothing is.
    #[test]
    fn unstyled_text_writes_no_style_and_counts_the_styled_runs() {
        let repr = with_marks(with_styles(styled_line(), &[0], &[2]), &[4], &[6]);
        let unstyled = ProjectionOptions {
            unstyled: true,
            ..ProjectionOptions::default()
        };
        let styled = artifact_of(repr.clone());
        let plain = artifact_with(&repr, unstyled);
        assert_ne!(styled.markdown, plain.markdown, "the fixture is styled");
        assert_eq!(plain.markdown, "Total revenue rose sharply\n");
        let sources = |a: &MarkdownArtifact| -> Vec<(String, Vec<String>)> {
            a.anchor_map
                .segments
                .iter()
                .filter(|s| s.kind == SegmentKind::Source)
                .map(|s| (a.markdown[s.start..s.end].to_owned(), s.node_ids.clone()))
                .collect()
        };
        assert_eq!(sources(&plain), sources(&styled));
        assert_eq!(erasure(&plain, INLINE_STYLES_NOT_WRITTEN), 4);
        assert_eq!(erasure(&styled, INLINE_STYLES_NOT_WRITTEN), 0);

        // Review: a bold run and the plain run after it in one marked-content sequence, nothing
        // drawn between them, keep a segment each, as the closing mark kept them apart.
        let joined = with_styles(
            repr_of_placed(&[
                (
                    "Purpose of Form",
                    tagged_at(3),
                    7200,
                    7200,
                    Some(3000),
                    None,
                ),
                (
                    ", below, sets out",
                    tagged_at(3),
                    10200,
                    7200,
                    Some(3400),
                    None,
                ),
            ]),
            &[0],
            &[],
        );
        let (bold, plain_joined) = (
            artifact_of(joined.clone()),
            artifact_with(&joined, unstyled),
        );
        assert_eq!(plain_joined.markdown, "Purpose of Form, below, sets out\n");
        assert_eq!(sources(&plain_joined), sources(&bold));
        assert_eq!(
            sources(&plain_joined).len(),
            2,
            "{:?}",
            sources(&plain_joined)
        );
        assert_eq!(erasure(&plain_joined, INLINE_STYLES_NOT_WRITTEN), 1);
        // Third review: whether a struck run opening in punctuation is written struck depends on
        // what stands before it — after a bold run, its closing `**`. The unstyled text decides as
        // the styled one, its marks unwritten counted, and keeps its segments and its count.
        let struck = with_marks(
            with_styles(
                repr_of_placed(&[
                    ("Price", tagged_at(3), 7200, 7200, Some(1000), None),
                    ("(old)", tagged_at(3), 8200, 7200, Some(1000), None),
                    ("now and then", tagged_at(3), 9200, 7200, Some(2400), None),
                ]),
                &[0],
                &[],
            ),
            &[1],
            &[],
        );
        let (styled_struck, plain_struck) = (
            artifact_of(struck.clone()),
            artifact_with(&struck, unstyled),
        );
        assert_eq!(sources(&plain_struck), sources(&styled_struck));
        assert_eq!(styled_struck.markdown, "**Price**~~(old)~~now and then\n");
        assert_eq!(erasure(&plain_struck, INLINE_STYLES_NOT_WRITTEN), 2);
        // A run with no style is not counted.
        let unstyled_run = artifact_with(
            &repr_of_placed(&[("Plain", tagged_at(3), 7200, 7200, Some(1000), None)]),
            unstyled,
        );
        assert_eq!(erasure(&unstyled_run, INLINE_STYLES_NOT_WRITTEN), 0);

        let profile = Profile::default();
        let html = |options| {
            crate::to_html_with(
                &repr,
                &profile.parser_version,
                &profile.profile_sha256().unwrap(),
                &profile.html_rule,
                options,
            )
            .expect("projects")
            .html
        };
        let (styled, plain) = (html(ProjectionOptions::default()), html(unstyled));
        assert!(styled.contains("<strong>Total</strong>"), "{styled}");
        for mark in ["<strong>", "<em>", "<s>", "<u>"] {
            assert!(!plain.contains(mark), "{mark} in {plain}");
        }
        assert!(plain.contains("Total revenue rose sharply"), "{plain}");
    }

    /// `repr` with the runs at `at` carrying a finding, resealed.
    pub(crate) fn flagged_at(
        repr: &DocumentRepresentation,
        at: &[usize],
    ) -> DocumentRepresentation {
        resealed(
            repr,
            |nodes| {
                for &i in at {
                    if let NodeAttributes::TextRun(a) = &mut nodes[i].attributes {
                        a.findings = vec![crate::TextFinding::FillMatchesBackground];
                    }
                }
            },
            &[],
        )
    }

    /// A run the document drew with no part of it on its page: the `OffPage` finding on its
    /// origin, and D4-S5's absence on its box.
    pub(crate) fn off_page_at(
        repr: &DocumentRepresentation,
        at: &[usize],
    ) -> DocumentRepresentation {
        absent_at(repr, at, crate::GeometryAbsence::MeasuredOffPage)
    }

    /// As [`off_page_at`], for a run whose box crosses its page's edge (decision #204).
    pub(crate) fn across_edge_at(
        repr: &DocumentRepresentation,
        at: &[usize],
    ) -> DocumentRepresentation {
        absent_at(repr, at, crate::GeometryAbsence::MeasuredAcrossPageEdge)
    }

    fn absent_at(
        repr: &DocumentRepresentation,
        at: &[usize],
        absence: crate::GeometryAbsence,
    ) -> DocumentRepresentation {
        let mut payload = repr.payload().clone();
        for &i in at {
            if let NodeAttributes::TextRun(a) = &mut payload.nodes[i].attributes {
                a.findings = vec![crate::TextFinding::OffPage];
            }
        }
        let mut geometry = repr.geometry().to_vec();
        for &i in at {
            geometry[i].presence = GeometryPresence::Absent(absence);
        }
        // `seal` requires the record to declare that some node has no ink box, so the record and
        // its own projection cannot contradict each other. A real extract carrying an off-page
        // run declares exactly this.
        payload.assurance.limitations.push(Limitation::document(
            crate::assurance::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE,
            "a run drawn outside its page keeps its text and its origin, and D4-S5 withdraws the \
             box, so it cannot enter a grounding projection.",
        ));
        payload.assurance.limitations.sort();
        payload.assurance.limitations.dedup();
        DocumentRepresentation::seal(payload, geometry).unwrap()
    }

    /// **Text with no part of it on its page is left out by DEFAULT, and counted.** A page
    /// extracted from a wider original carries its neighbour's column, and projecting it made the
    /// document say what it does not show. The record keeps every run (D4-S5).
    #[test]
    fn off_page_text_is_left_out_by_default_and_counted() {
        let repr = off_page_at(
            &repr_of_placed(&[
                ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
                ("ELSEWHERE ", tagged_at(1), 8800, 7200, Some(2800), None),
                ("now", tagged_at(1), 11600, 7200, Some(1200), None),
                ("Next", None, 7200, 9600, Some(1600), None),
            ]),
            &[1],
        );

        // The default leaves it out: no option asked for this.
        let a = artifact_of(repr.clone());
        assert_eq!(a.markdown, "Pay now\n\nNext\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), Some((10, 1)));

        // And a caller can read the file as drawn instead.
        let kept = artifact_with(
            &repr,
            ProjectionOptions {
                keep_off_page: true,
                ..ProjectionOptions::default()
            },
        );
        assert_eq!(kept.markdown, "Pay ELSEWHERE now\n\nNext\n");
        assert_eq!(bucket(&kept, OFF_PAGE_TEXT_NOT_PROJECTED), None);
    }

    /// **A run the page cannot show is left out though its ORIGIN is on the page**, which is the
    /// half of decision #204 the geometry alone can answer.
    ///
    /// A run beginning with a wide space puts its pen on the page and every glyph it draws off it.
    /// The `OffPage` finding tests the origin, so it stays silent; this rule's first form (decision
    /// #203, superseded before it shipped) asked for that finding as a second conjunct and so kept
    /// the run, projecting text no reader can see.
    /// Without this test the conjunct could be put back and the whole suite would still pass,
    /// because every other off-page fixture here carries the finding.
    #[test]
    fn a_run_the_page_cannot_show_is_left_out_though_its_origin_is_on_the_page() {
        let base = paged_repr(
            &[("Drawn past the edge", 1, None), ("Next", 1, None)],
            false,
        );
        let mut payload = base.payload().clone();
        // The origin is on the page, so the reader raises nothing: findings stay empty.
        if let NodeAttributes::TextRun(a) = &mut payload.nodes[0].attributes {
            a.findings.clear();
        }
        payload.assurance.limitations.push(Limitation::document(
            crate::assurance::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE,
            "a run drawn outside its page keeps its text and its origin, and D4-S5 withdraws the \
             box, so it cannot enter a grounding projection.",
        ));
        payload.assurance.limitations.sort();
        payload.assurance.limitations.dedup();
        let mut geometry = base.geometry().to_vec();
        geometry[0].presence = GeometryPresence::Absent(crate::GeometryAbsence::MeasuredOffPage);
        let repr = DocumentRepresentation::seal(payload, geometry).expect("seals");

        let a = artifact_of(repr);
        assert_eq!(a.markdown, "Next\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), Some((19, 1)));
    }

    /// **A run whose box crosses its page's edge is KEPT**, and this is what decision #204 is
    /// for. A reader sees the part that is on the page, so leaving the run out would delete text
    /// somebody can read.
    ///
    /// Until the split, D4-S5 gave this run the same `MeasuredOffPage` as a run with no part of
    /// it on the page, so the absence alone could not tell them apart. Two conformance fixtures in
    /// this repository were already this case and said so in their own comments: the rotated page,
    /// whose turned box runs from 36 to 145.044 against a display height of 144, and the
    /// recognized word "world", whose centre is on the image. **Be exact about what that cost
    /// them: their box, and not their text.** Both have their origin on the page, so neither
    /// carries the `off-page-text` finding, and the rule's first form — which required it as a
    /// second conjunct — spared both. What that form did drop is the case the conjunct could not
    /// see: origin off the page, box crossing back onto it. An earlier draft of this comment, of
    /// decision #203's row and of `off_page_runs`'s rustdoc all claimed those fixtures lost their
    /// text; they did not, and this is the third copy of that claim to be corrected.
    #[test]
    fn a_run_whose_box_crosses_the_page_edge_is_kept() {
        let repr = across_edge_at(
            &paged_repr(&[("Nearly all on", 1, None), ("Next", 1, None)], false),
            &[0],
        );
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "Nearly all on\n\nNext\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), None);
    }

    /// **An off-page run leaves its table cell**, which keeps its other runs.
    ///
    /// **An off-page run is no copy's original, so the copy a reader CAN see stays** (decision
    /// #203, CodeRabbit on PR #89).
    ///
    /// [`overprinted_runs`] already reasoned this out for decision #139's flagged set — "a run in
    /// `left_out` is no painting ... or the copy a reader sees would go with it" — and the
    /// off-page set was never added to it. So a page that paints a visible run over an off-page
    /// one lost BOTH: the original as off-page, the copy as a copy, and nothing a reader could see
    /// survived. The fifth site of that shape on this branch, and the only one no corpus or review
    /// of mine found.
    #[test]
    fn an_off_page_run_is_no_overprint_original() {
        // The first "The " is drawn off the page; the second is the one a reader sees.
        let repr = off_page_at(
            &overprint_of(&[
                ("The ", 7200, 7200, Some(1600)),
                ("The ", 7200, 7200, Some(1600)),
                ("end", 8800, 7200, Some(1200)),
                ("Next", 7200, 9600, Some(1600)),
            ]),
            &[0],
        );
        let a = artifact_of(repr);
        assert_eq!(
            a.markdown, "The end\n\nNext\n",
            "the visible painting stays: it is a copy of nothing this projection writes"
        );
        assert!(a.coverage.balances());
        assert!(
            !a.coverage
                .dropped
                .iter()
                .any(|b| b.code == OVERPRINTED_RUN_DROPPED),
            "nothing was a copy, so the overprint bucket is absent: {:?}",
            a.coverage.dropped
        );
    }

    /// Review of this rule found the cell still holding the run while the projection counted it
    /// dropped, so coverage charged the document twice for the one character and validation
    /// refused the artifact. None of the 200 benchmark documents has an accepted table holding
    /// off-page text, and the scores did not move when this was fixed, so only this test says so.
    #[test]
    fn off_page_text_leaves_its_table_cell() {
        let repr = off_page_at(
            &repr_with_table(
                &["Name", "Q1", "Alpha", "10", "elsewhere", "adrift"],
                2,
                3,
                &[
                    cell(0, 0, &[0]),
                    cell(0, 1, &[1]),
                    cell(0, 2, &[5]),
                    cell(1, 0, &[2]),
                    cell(1, 1, &[3, 4]),
                ],
            ),
            &[4, 5],
        );
        let a = artifact_of(repr);
        assert_eq!(
            a.markdown,
            "| Name | Q1 |  |\n| --- | --- | --- |\n| Alpha | 10 |  |\n"
        );
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), Some((15, 2)));
    }

    /// **An off-page run left out is counted once, whatever it holds**, its U+0000 with it.
    ///
    /// Review found the NUL counted a second time by the later census, so three dropped
    /// characters exceeded the two the run put in and validation returned `Malformed`.
    #[test]
    fn off_page_text_left_out_is_counted_once_whatever_it_holds() {
        let repr = off_page_at(
            &paged_repr(&[("Else\0where  ", 1, None), ("Body  one", 1, None)], false),
            &[0],
        );
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "Body one\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), Some((12, 1)));
        assert_eq!(bucket(&a, NULL_CHARACTERS_NOT_PROJECTED), None);
    }

    /// **Another finding does not restore an off-page run.** A wholly off-page run that is also
    /// tiny carries `[OffPage, TinyText]`, and the reader produces the two independently. Review
    /// found an exact-list match let such a run through, so the rule asks for membership.
    #[test]
    fn an_off_page_run_carrying_another_finding_is_still_left_out() {
        let sealed = off_page_at(
            &paged_repr(&[("Elsewhere", 1, None), ("Next", 1, None)], false),
            &[0],
        );
        let mut payload = sealed.payload().clone();
        if let NodeAttributes::TextRun(a) = &mut payload.nodes[0].attributes {
            a.findings.push(crate::TextFinding::TinyText);
        }
        let repr = DocumentRepresentation::seal(payload, sealed.geometry().to_vec()).unwrap();
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "Next\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), Some((9, 1)));
    }

    /// **The finding alone is not enough**: a run whose origin is off the page but whose box the
    /// page still contains is text a reader sees, and it stays. Keying on either signal alone
    /// dropped a visible heading on `01030000000036` when this was first written.
    #[test]
    fn a_run_whose_box_the_page_contains_stays_whatever_its_origin_says() {
        let mut payload = repr_of_placed(&[
            ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
            ("VISIBLE ", tagged_at(1), 8800, 7200, Some(2800), None),
            ("now", tagged_at(1), 11600, 7200, Some(1200), None),
        ]);
        // The finding, but no absence: D4-S5 measured the box and the page holds it.
        let repr = {
            let mut p = payload.payload().clone();
            if let NodeAttributes::TextRun(a) = &mut p.nodes[1].attributes {
                a.findings = vec![crate::TextFinding::OffPage];
            }
            let g = payload.geometry().to_vec();
            payload = DocumentRepresentation::seal(p, g).unwrap();
            payload
        };
        let a = artifact_of(repr);
        assert_eq!(a.markdown, "Pay VISIBLE now\n");
        assert_eq!(bucket(&a, OFF_PAGE_TEXT_NOT_PROJECTED), None);
    }

    /// **Flagged text goes on request, and is counted** (decision #139): a run carrying a finding
    /// is left out as though the page had not drawn it, so the block around it goes on, and the
    /// default is `to_markdown` byte for byte.
    #[test]
    fn flagged_text_is_left_out_on_request_and_counted() {
        let repr = flagged_at(
            &repr_of_placed(&[
                ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
                ("IGNORE ", tagged_at(1), 8800, 7200, Some(2800), None),
                ("now", tagged_at(1), 11600, 7200, Some(1200), None),
                ("Next", None, 7200, 9600, Some(1600), None),
            ]),
            &[1],
        );
        let plain = artifact_of(repr.clone());
        assert_eq!(artifact_with(&repr, ProjectionOptions::default()), plain);
        assert_eq!(plain.markdown, "Pay IGNORE now\n\nNext\n");
        assert_eq!(bucket(&plain, FLAGGED_TEXT_NOT_PROJECTED), None);

        let a = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(a.markdown, "Pay now\n\nNext\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((7, 1)));
        assert_eq!(
            a.coverage.source_chars_emitted + "IGNORE".len(),
            plain.coverage.source_chars_emitted,
            "nothing else moved"
        );
    }

    /// **The default says how many flagged runs it wrote** (decision #206): the runs
    /// `drop_flagged` would leave out, each counted once where a byte of it is written. A flagged
    /// run of spaces writes none and is not counted, though the option's own bucket holds it; with
    /// the option on no flagged run is written, so the code is absent; and a record with no
    /// finding carries none, so its artifact is the one it was.
    #[test]
    fn flagged_runs_the_default_writes_are_counted() {
        let lines = repr_of_placed(&[
            ("Pay ", tagged_at(1), 7200, 7200, Some(1600), None),
            ("IGNORE ", tagged_at(1), 8800, 7200, Some(2800), None),
            ("now", tagged_at(1), 11600, 7200, Some(1200), None),
            ("   ", None, 7200, 19600, Some(1600), None),
            ("Next", None, 7200, 32000, Some(1600), None),
        ]);
        assert_eq!(
            erasure(&artifact_of(lines.clone()), FLAGGED_RUNS_WRITTEN),
            0
        );

        let repr = flagged_at(&lines, &[1, 3]);
        let plain = artifact_of(repr.clone());
        assert!(plain.markdown.contains("IGNORE"), "{}", plain.markdown);
        assert_eq!(erasure(&plain, FLAGGED_RUNS_WRITTEN), 1);
        assert_eq!(bucket(&plain, FLAGGED_TEXT_NOT_PROJECTED), None);

        let dropped = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(erasure(&dropped, FLAGGED_RUNS_WRITTEN), 0);
        assert_eq!(
            bucket(&dropped, FLAGGED_TEXT_NOT_PROJECTED).map(|(_, nodes)| nodes),
            Some(2),
            "the option's bucket counts the run of spaces too"
        );
    }

    /// **Invisible text stays where a picture's place is not known** (decision #205): a picture
    /// set through a turned matrix, or one this profile cannot express, has no rectangle, so no
    /// run is listed inside it and the half-page test has nothing to measure. The text may be that
    /// picture's words, and the option does not leave out what it cannot say is unseen. **Its own
    /// page only**: invisible text on the next page still goes, as does a run carrying another
    /// finding, and a picture whose place is known and holds no run keeps nothing, as before.
    #[test]
    fn invisible_text_stays_where_a_picture_has_no_known_place() {
        use crate::representation::PaintedRect;
        let lines = resealed(
            &paged_repr(
                &[
                    ("Scanned", 1, None),
                    ("Hidden", 1, None),
                    ("Seen", 1, None),
                    ("Elsewhere", 2, None),
                ],
                false,
            ),
            |nodes| {
                for (i, finding) in [
                    (0, crate::TextFinding::InvisibleRenderMode),
                    (1, crate::TextFinding::FillMatchesBackground),
                    (3, crate::TextFinding::InvisibleRenderMode),
                ] {
                    if let NodeAttributes::TextRun(a) = &mut nodes[i].attributes {
                        a.findings = vec![finding];
                    }
                }
            },
            &[],
        );
        let pictured = |rect: PaintedRect| {
            let mut payload = lines.payload().clone();
            let mut geometry = lines.geometry().to_vec();
            let image = Node {
                id: crate::NodeId::from_parts(IdKind::Image, 1),
                kind: NodeKind::Image,
                parent: payload.pages[0].id.clone(),
                ordinal: 4,
                text: String::new(),
                native_locator: NativeLocator::PdfImage(crate::representation::PdfImageLocator {
                    page: payload.pages[0].index,
                    object: 9,
                    generation: 0,
                    rect,
                }),
                structural_locator: None,
                derivation: DerivationClass::Extracted,
                attributes: NodeAttributes::Image(crate::representation::ImageAttributes {
                    stream_sha256: Sha256Hex::parse(format!("sha256:{}", "0".repeat(64))).unwrap(),
                    stream_bytes: 0,
                    filters: Vec::new(),
                    media_type: crate::representation::ImageMediaType::Standalone(
                        "image/jpeg".into(),
                    ),
                    pixel_width: None,
                    pixel_height: None,
                    image_mask: false,
                    runs_inside: Vec::new(),
                }),
            };
            // A box in the sidecar, as the image test above gives one: the seal asks a record with
            // an unmeasured node to declare it, and the locator's `rect` is what this rule reads.
            geometry.push(NodeGeometry {
                node: image.id.clone(),
                presence: GeometryPresence::Measured(QRect::new(0, 0, 6000, 6000).unwrap()),
            });
            payload.nodes.push(image);
            artifact_with(
                &DocumentRepresentation::seal(payload, geometry).unwrap(),
                DROP_FLAGGED,
            )
        };

        let bare = artifact_with(&lines, DROP_FLAGGED);
        assert!(!bare.markdown.contains("Scanned"), "{}", bare.markdown);
        assert_eq!(bucket(&bare, FLAGGED_TEXT_NOT_PROJECTED), Some((22, 3)));

        for unplaced in [PaintedRect::NotAxisAligned, PaintedRect::Malformed] {
            let a = pictured(unplaced);
            assert!(
                a.markdown.contains("Scanned") && a.markdown.contains("Seen"),
                "{unplaced:?}: {}",
                a.markdown
            );
            for gone in ["Hidden", "Elsewhere"] {
                assert!(!a.markdown.contains(gone), "{gone}: {}", a.markdown);
            }
            assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((15, 2)));
            assert!(a.coverage.balances());
        }

        let small = pictured(PaintedRect::Painted(QRect::new(0, 0, 6000, 6000).unwrap()));
        assert!(!small.markdown.contains("Scanned"), "{}", small.markdown);
        assert_eq!(bucket(&small, FLAGGED_TEXT_NOT_PROJECTED), Some((22, 3)));
    }

    /// **A flagged run is no visible run's original** (review): a run painted first and flagged,
    /// then painted again where a reader sees it, goes on request, and the copy painted over it is
    /// written rather than left out as its copy, so the page's text survives.
    #[test]
    fn a_visible_run_painted_over_a_flagged_one_is_written() {
        let repr = flagged_at(
            &overprint_of(&[
                ("Report", 7200, 7200, Some(2400)),
                ("Report", 7200, 7200, Some(2400)),
                ("Next", 7200, 9600, Some(1600)),
            ]),
            &[0],
        );
        assert_eq!(artifact_of(repr.clone()).markdown, "Report\n\nNext\n");
        let a = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(a.markdown, "Report\n\nNext\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((6, 1)));
        assert_eq!(bucket(&a, OVERPRINTED_RUN_DROPPED), None);
    }

    /// **A flagged run leaves its table cell**, which keeps its other runs; a cell of nothing else
    /// is written empty, and the run is counted once.
    #[test]
    fn flagged_text_leaves_its_table_cell() {
        let repr = flagged_at(
            &repr_with_table(
                &["Name", "Q1", "Alpha", "10", "sec|ret", "hidden"],
                2,
                3,
                &[
                    cell(0, 0, &[0]),
                    cell(0, 1, &[1]),
                    cell(0, 2, &[5]),
                    cell(1, 0, &[2]),
                    cell(1, 1, &[3, 4]),
                ],
            ),
            &[4, 5],
        );
        // Decision #206: the cell's escape splits one run over several segments, counted once.
        let plain = artifact_of(repr.clone());
        assert_eq!(erasure(&plain, FLAGGED_RUNS_WRITTEN), 2);
        let a = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(
            a.markdown,
            "| Name | Q1 |  |\n| --- | --- | --- |\n| Alpha | 10 |  |\n"
        );
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((13, 2)));
    }

    /// **A word broken before flagged text left out is not closed up with it**.
    #[test]
    fn a_word_is_not_closed_up_with_flagged_text_left_out() {
        let repr = flagged_at(
            &paged_repr(
                &[
                    ("Rates may be recalcu-", 1, None),
                    ("Confidential", 1, None),
                    ("Body two", 2, None),
                ],
                false,
            ),
            &[1],
        );
        let a = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(a.markdown, "Rates may be recalcu-\n\nBody two\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((12, 1)));
    }

    /// **A flagged run left out is counted whole, in one bucket**, its U+0000 and whitespace with
    /// it, and not again as furniture where it is that too.
    #[test]
    fn flagged_text_left_out_is_counted_once_whatever_it_holds() {
        use crate::Furniture::Footer;
        let repr = flagged_at(
            &paged_repr(
                &[
                    ("Con\0fidential  ", 1, Some(Footer)),
                    ("Body  one", 1, None),
                    ("Con\0fidential  ", 2, Some(Footer)),
                ],
                false,
            ),
            &[0, 2],
        );
        let a = artifact_with(&repr, DROP_FLAGGED);
        assert_eq!(a.markdown, "Body one\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, FLAGGED_TEXT_NOT_PROJECTED), Some((30, 2)));
        assert_eq!(bucket(&a, NULL_CHARACTERS_NOT_PROJECTED), None);
        assert_eq!(bucket(&a, "whitespace-collapsed-v1"), Some((1, 1)));
        let both = ProjectionOptions {
            drop_furniture: true,
            drop_flagged: true,
            ..ProjectionOptions::default()
        };
        let b = artifact_with(&repr, both);
        assert_eq!(b.markdown, "Body one\n");
        assert!(b.coverage.balances());
        assert_eq!(bucket(&b, PAGE_FURNITURE_NOT_PROJECTED), Some((30, 2)));
        assert_eq!(bucket(&b, FLAGGED_TEXT_NOT_PROJECTED), None);
    }

    /// The `(chars, nodes)` a dropped bucket counts, or `None` where the artifact has none.
    fn bucket(a: &MarkdownArtifact, code: &str) -> Option<(usize, usize)> {
        a.coverage
            .dropped
            .iter()
            .find(|b| b.code == code)
            .map(|b| (b.chars, b.nodes))
    }

    /// **A running head and a folio go, on request, and are counted** (decision #134): furniture
    /// whose text repeats on two pages, a folio's number read as any number. Furniture on one page
    /// stays, and the default is `to_markdown` byte for byte.
    #[test]
    fn repeated_furniture_is_left_out_on_request_and_counted() {
        use crate::Furniture::{Footer, Header};
        let head = "Acme Ltd - Quarterly Report Q2 FY27";
        let repr = paged_repr(
            &[
                (head, 1, Some(Header)),
                ("Overview", 1, Some(Header)),
                ("Body one", 1, None),
                ("Page 9 of 12", 1, Some(Footer)),
                (head, 2, Some(Header)),
                ("Body two", 2, None),
                ("Page 10 of 12", 2, Some(Footer)),
            ],
            false,
        );
        let plain = artifact_of(repr.clone());
        assert_eq!(artifact_with(&repr, ProjectionOptions::default()), plain);
        assert_eq!(plain.markdown.matches(head).count(), 2);
        assert_eq!(bucket(&plain, PAGE_FURNITURE_NOT_PROJECTED), None);

        let a = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(a.markdown, "Overview\n\nBody one\n\nBody two\n");
        assert!(a.coverage.balances());
        assert_eq!(a.markdown_rule, plain.markdown_rule);
        let dropped = 2 * head.chars().count() + "Page 9 of 12".len() + "Page 10 of 12".len();
        assert_eq!(dropped, 95);
        assert_eq!(bucket(&a, PAGE_FURNITURE_NOT_PROJECTED), Some((dropped, 4)));
        assert_eq!(
            a.coverage.source_chars_emitted + dropped,
            plain.coverage.source_chars_emitted,
            "nothing else moved"
        );
    }

    /// **On a tagged page an `/Artifact` repeated on two pages is furniture too**, on request.
    #[test]
    fn a_repeated_artifact_is_left_out_on_request() {
        use crate::Furniture::Header;
        let head = "Acme Ltd - Quarterly Report Q2 FY27";
        let repr = paged_repr(
            &[
                (head, 1, Some(Header)),
                ("Body one", 1, None),
                (head, 2, Some(Header)),
                ("Body two", 2, None),
            ],
            true,
        );
        assert_eq!(artifact_of(repr.clone()).markdown.matches(head).count(), 2);
        let a = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(a.markdown, "Body one\n\nBody two\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, PAGE_FURNITURE_NOT_PROJECTED), Some((70, 2)));
    }

    /// **A run left out is counted whole, in one bucket**: its U+0000 and its whitespace with it,
    /// and not again under `null-characters-not-projected-v1` or `whitespace-collapsed-v1`.
    #[test]
    fn furniture_left_out_is_counted_once_whatever_it_holds() {
        use crate::Furniture::Footer;
        let repr = paged_repr(
            &[
                ("Con\0fidential  ", 1, Some(Footer)),
                ("Body  one", 1, None),
                ("Con\0fidential  ", 2, Some(Footer)),
            ],
            false,
        );
        let a = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(a.markdown, "Body one\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, PAGE_FURNITURE_NOT_PROJECTED), Some((30, 2)));
        assert_eq!(bucket(&a, NULL_CHARACTERS_NOT_PROJECTED), None);
        assert_eq!(bucket(&a, "whitespace-collapsed-v1"), Some((1, 1)));
    }

    /// **A word broken before furniture left out is not closed up with it**: the footer is no
    /// longer the run after the head.
    #[test]
    fn a_word_is_not_closed_up_with_furniture_left_out() {
        use crate::Furniture::Footer;
        let repr = paged_repr(
            &[
                ("Rates may be recalcu-", 1, None),
                ("Confidential", 1, Some(Footer)),
                ("Body two", 2, None),
                ("Confidential", 2, Some(Footer)),
            ],
            false,
        );
        let a = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(a.markdown, "Rates may be recalcu-\n\nBody two\n");
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, PAGE_FURNITURE_NOT_PROJECTED), Some((24, 2)));
    }

    /// The runs [`repeated_furniture`] names, by index.
    fn named(repr: &DocumentRepresentation, owned: &[usize]) -> Vec<usize> {
        let nodes = &repr.payload().nodes;
        let owner = owned.iter().map(|&k| (nodes[k].id.as_str(), 0)).collect();
        let named = repeated_furniture(repr, &owner);
        (0..nodes.len())
            .filter(|&k| named.contains(nodes[k].id.as_str()))
            .collect()
    }

    /// The runs [`repeated_furniture`] names: furniture on two pages or more, never a table's run,
    /// never a body run, never one of whitespace alone, and never one whose text differs other
    /// than in its numbers.
    #[test]
    fn furniture_repeats_on_two_pages_by_its_text_with_numbers_read_alike() {
        use crate::Furniture::{Footer, Header};
        let repr = paged_repr(
            &[
                ("Page 9 of 12", 1, Some(Footer)),
                ("Page 10 of 12", 2, Some(Footer)),
                ("Page 10 of 12", 2, None),
                ("Section A", 1, Some(Header)),
                ("Section B", 2, Some(Header)),
                ("Twice here", 1, Some(Header)),
                ("Twice here", 1, Some(Footer)),
                ("Ruled", 1, Some(Header)),
                ("Ruled", 2, Some(Header)),
                ("  ", 1, Some(Header)),
                ("  ", 2, Some(Header)),
            ],
            false,
        );
        assert_eq!(named(&repr, &[8]), vec![0, 1]);
    }

    /// **A furniture line goes whole or stays whole** (review of decision #134): a page's
    /// consecutive furniture runs on one baseline are one line, so a title set a run per word on
    /// one page keeps every word though its words are furniture elsewhere, and a folio set a run per
    /// character, space and digits apart, repeats as one.
    #[test]
    fn a_furniture_line_goes_whole_or_stays_whole() {
        use crate::Furniture::{Footer, Header};
        let repr = paged_repr(
            &[
                ("Minutes", 1, Some(Header)),
                ("of", 1, Some(Header)),
                ("the", 1, Some(Header)),
                ("Board", 1, Some(Header)),
                ("Body one", 1, None),
                ("p", 1, Some(Footer)),
                (".", 1, Some(Footer)),
                (" ", 1, Some(Footer)),
                ("9", 1, Some(Footer)),
                ("Board", 2, Some(Header)),
                ("of", 2, Some(Header)),
                ("Directors", 2, Some(Header)),
                ("Body two", 2, None),
                ("p.", 2, Some(Footer)),
                ("1", 2, Some(Footer)),
                ("0", 2, Some(Footer)),
                ("Board", 3, Some(Header)),
                ("of", 3, Some(Header)),
                ("Directors", 3, Some(Header)),
                ("Body three", 3, None),
            ],
            false,
        );
        let repr = resealed(
            &repr,
            |nodes| {
                for line in [
                    &[0, 1, 2, 3][..],
                    &[5, 6, 7, 8],
                    &[9, 10, 11],
                    &[13, 14, 15],
                ] {
                    on_one_line(nodes, line);
                }
                // Page 3's head on the baseline of page 2's folio, which it follows: a line
                // never runs across a page.
                on_one_line(nodes, &[13, 14, 15, 16, 17, 18]);
            },
            &[],
        );
        assert_eq!(
            named(&repr, &[]),
            vec![5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 18]
        );
        let a = artifact_with(&repr, DROP_FURNITURE);
        for word in ["Minutes", "of", "the", "Board"] {
            assert!(a.markdown.contains(word), "{word} stays: {:?}", a.markdown);
        }
        assert!(!a.markdown.contains("Directors") && !a.markdown.contains('p'));
        assert!(a.coverage.balances());
        assert_eq!(bucket(&a, PAGE_FURNITURE_NOT_PROJECTED), Some((40, 13)));
    }

    /// **A repeat stands on the same side of its page and across the same place** (review of
    /// decision #134): a cover's year at its foot is no folio set at the right of the others, and
    /// a number at the top is no folio at the foot. A chapter's numbered title at the head of each
    /// chapter's page reads as a running head, and goes.
    #[test]
    fn a_repeat_stands_on_the_same_side_across_the_same_place() {
        use crate::Furniture::{Footer, Header};
        let repr = paged_repr(
            &[
                ("2024", 1, Some(Footer)),
                ("Chapter 1", 1, Some(Header)),
                ("2", 2, Some(Footer)),
                ("Chapter 2", 2, Some(Header)),
                ("3", 3, Some(Footer)),
                ("4", 3, Some(Header)),
            ],
            false,
        );
        let repr = resealed(
            &repr,
            |_| {},
            &[
                (0, 3600, 5400),
                (2, 15000, 15450),
                (4, 15000, 15450),
                (5, 15000, 15450),
            ],
        );
        assert_eq!(named(&repr, &[]), vec![1, 2, 3, 4]);
        // Spans that overlap however they lie: one inside the other, either way round.
        let inside = resealed(&repr, |_| {}, &[(0, 15100, 15200), (2, 14000, 16000)]);
        assert_eq!(named(&inside, &[]), vec![0, 1, 2, 3, 4]);
    }

    /// **A list item does not run on across furniture left out** (review of decision #134): the
    /// blocks either side of it are the default's, with the furniture's own block cut out.
    #[test]
    fn a_list_item_does_not_run_on_across_furniture_left_out() {
        use crate::Furniture::Header;
        let body = &["Document", "L", "LI", "LBody"];
        let repr = resealed(
            &paged_repr(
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
        assert_eq!(
            plain.markdown,
            "Acme Ltd\n\n- Alpha item\n\nAcme Ltd\n\n- carries on\n"
        );
        let a = artifact_with(&repr, DROP_FURNITURE);
        assert_eq!(a.markdown, "- Alpha item\n\n- carries on\n");
        assert_eq!(
            erasure(&a, GFM_LIST_ITEM_RUN_JOINS),
            erasure(&plain, GFM_LIST_ITEM_RUN_JOINS)
        );
    }

    // ---------------------------------------------------------------------------------------
    // Decision #138 — list items read from markers, on request
    // ---------------------------------------------------------------------------------------

    /// One page's runs, each `(text, x0, x1, top, unit)` in points: measured from `x0` to `x1`,
    /// ten points tall from `top`, on a baseline eight below it, in layout unit `unit` — what the
    /// PDF reader writes for a page of a document that declares no author structure.
    pub(crate) fn unit_lines(specs: &[(&str, i64, i64, i64, u32)]) -> DocumentRepresentation {
        let lines: Vec<LineSpec<'_>> = specs
            .iter()
            .map(|&(t, x0, x1, top, _)| {
                (
                    t,
                    None,
                    x0 * 100,
                    (top + 8) * 100,
                    Some((x1 - x0) * 100),
                    None,
                )
            })
            .collect();
        let units: Vec<Option<u32>> = specs.iter().map(|s| Some(s.4)).collect();
        let repr = with_units(repr_of_placed(&lines), &units);
        let mut geometry = repr.geometry().to_vec();
        for (g, &(_, x0, x1, top, _)) in geometry.iter_mut().zip(specs) {
            g.presence = GeometryPresence::Measured(
                QRect::new(x0 * 100, top * 100, x1 * 100, (top + 10) * 100).unwrap(),
            );
        }
        DocumentRepresentation::seal(repr.payload().clone(), geometry).unwrap()
    }

    /// A numbered list with a lettered item set in under its first, a paragraph, and a bullet:
    /// each marker a run of its own beside its text, as `p07` draws them.
    pub(crate) const MARKER_LINES: &[(&str, i64, i64, i64, u32)] = &[
        ("Terms", 72, 100, 50, 1),
        ("1.", 72, 80, 80, 2),
        ("Payment is due within 15 days.", 90, 240, 80, 2),
        ("Late payments carry interest.", 90, 235, 95, 2),
        ("a.", 90, 98, 110, 3),
        ("Notices must be in writing.", 108, 243, 110, 3),
        ("2.", 71, 79, 125, 4),
        ("Goods once sold stay sold.", 90, 220, 125, 4),
        ("Closing words.", 72, 142, 150, 5),
        ("•", 78, 81, 170, 6),
        ("One year warranty", 90, 175, 170, 6),
        ("•", 78, 81, 185, 7),
        ("Installation support", 90, 180, 185, 7),
    ];

    /// An item whose next line follows a note, so a block of its own, then an item set in under it
    /// and one set in under that, and an item in a region the reading order read beside it, set
    /// lower: two regions of one page.
    pub(crate) fn columns_repr() -> DocumentRepresentation {
        let repr = unit_lines(&[
            ("1.", 72, 80, 50, 1),
            ("First", 90, 120, 50, 1),
            ("Note", 200, 220, 50, 1),
            ("rest", 90, 110, 65, 1),
            ("a.", 108, 116, 80, 2),
            ("Set in", 126, 160, 80, 2),
            ("i.", 126, 130, 95, 3),
            ("Deeper", 140, 170, 95, 3),
            ("2.", 320, 328, 110, 4),
            ("Next column", 338, 400, 110, 4),
        ]);
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.region = Some(if i < 8 { 1 } else { 2 });
            }
        }
        payload.nodes[2].kind = NodeKind::Annotation;
        payload.nodes[2].attributes = NodeAttributes::Annotation(crate::AnnotationAttributes {
            subtype: "Text".into(),
            name: None,
            title: None,
            flags: Vec::new(),
            unrecognized_flag_bits: Vec::new(),
        });
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    pub(crate) const INFER_LISTS: ProjectionOptions = ProjectionOptions {
        drop_furniture: false,
        infer_lists: true,
        drop_flagged: false,
        keep_repeated_header: false,
        unstyled: false,
        keep_off_page: false,
    };

    /// **A unit opening with a marker is a list item, on request, and counted** (decision #138):
    /// the marker stays as drawn after `- `, the lettered item set in nests one deeper, the item's
    /// next line stays in it, and a paragraph ends the list. Off, it is `to_markdown` exactly.
    #[test]
    fn a_unit_opening_with_a_marker_is_a_list_item_on_request() {
        let repr = unit_lines(MARKER_LINES);
        let plain = artifact_of(repr.clone());
        assert_eq!(artifact_with(&repr, ProjectionOptions::default()), plain);
        assert_eq!(erasure(&plain, LIST_ITEMS_INFERRED_FROM_MARKERS), 0);

        let a = artifact_with(&repr, INFER_LISTS);
        assert_eq!(
            a.markdown,
            "Terms\n\n- 1. Payment is due within 15 days.\nLate payments carry interest.\n\
             \x20 - a. Notices must be in writing.\n- 2. Goods once sold stay sold.\n\n\
             Closing words.\n\n- • One year warranty\n- • Installation support\n"
        );
        assert_eq!(erasure(&a, LIST_ITEMS_INFERRED_FROM_MARKERS), 5);
        assert_eq!(a.markdown_rule, plain.markdown_rule);
        assert_eq!(
            a.coverage.source_chars_emitted, plain.coverage.source_chars_emitted,
            "the marker is the page's text, and nothing else moved"
        );
        a.validate().expect("tiles and balances");
    }

    /// **What opens no item** (decision #138): an inferred heading opening with a number, a run
    /// flagged as furniture, a section number, a decimal, a marker alone with nothing after it in
    /// its unit, and a run with no unit — a tagged or office document's, or a table's. And a marker
    /// line with no other next to it — an initial (`K. For`), a numbered line at body size — opens
    /// none: a list is two items or more. Each case stands beside a marker line, which it would
    /// make a list of two. And an item set further in after no open item is at the top.
    #[test]
    fn a_heading_furniture_a_number_and_a_run_with_no_unit_open_no_item() {
        let repr = unit_lines(&[
            ("1. Introduction", 72, 150, 50, 1),
            ("2. Background", 72, 140, 70, 2),
            ("- 3 -", 72, 90, 90, 3),
            ("• Next", 72, 110, 110, 4),
            ("2.3.1 Scope", 72, 130, 130, 5),
            ("1.5 million came.", 72, 160, 150, 6),
            ("•", 72, 75, 170, 7),
            ("• Last", 72, 110, 190, 8),
            ("Plain words.", 72, 140, 210, 9),
            ("K. For the first time", 72, 180, 230, 10),
        ]);
        let mut payload = repr.payload().clone();
        for (i, node) in payload.nodes.iter_mut().enumerate() {
            if let NodeAttributes::TextRun(a) = &mut node.attributes {
                a.inferred_heading = i == 0;
                a.furniture = (i == 2).then_some(crate::Furniture::Header);
            }
        }
        let repr = DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap();
        let a = artifact_with(&repr, INFER_LISTS);
        assert_eq!(
            a.markdown,
            "# 1. Introduction\n\n2. Background\n\n- 3 -\n\n• Next\n\n2.3.1 Scope\n\n\
             1.5 million came.\n\n•\n\n• Last\n\nPlain words.\n\nK. For the first time\n"
        );
        assert_eq!(erasure(&a, LIST_ITEMS_INFERRED_FROM_MARKERS), 0);

        // A column the reading order read apart opens its own list, and an item set in under no
        // open item is at the top, as one after its item's text a note broke off is.
        let a = artifact_with(&columns_repr(), INFER_LISTS);
        assert_eq!(
            a.markdown,
            "- 1. First\n\nrest\n\n- a. Set in\n  - i. Deeper\n- 2. Next column\n"
        );

        let bullet = repr_of(&[("\u{2022} Looks like a bullet", None)]);
        assert_eq!(
            artifact_with(&bullet, INFER_LISTS).markdown,
            "\u{2022} Looks like a bullet\n",
            "no unit, no item"
        );
    }

    /// A bullet drawn in a marked-content sequence of its own, its text in another and its next
    /// line in a third, as a word processor draws one; then a number set in two runs against each
    /// other.
    pub(crate) fn sequenced_item_repr() -> DocumentRepresentation {
        let repr = unit_lines(&[
            ("•", 72, 75, 50, 1),
            ("Collected", 80, 125, 50, 1),
            (" via surveys", 125, 170, 50, 1),
            ("and stored.", 80, 125, 65, 1),
            ("•", 72, 75, 80, 2),
            ("Kept safe.", 80, 125, 80, 2),
            ("82.", 72, 80, 105, 3),
            ("65", 80, 88, 105, 3),
        ]);
        let mut payload = repr.payload().clone();
        for (node, mcid) in payload.nodes.iter_mut().zip([1, 2, 2, 3, 4, 5]) {
            node.structural_locator = Some(StructuralLocator::PdfMcid(mcid));
        }
        DocumentRepresentation::seal(payload, repr.geometry().to_vec()).unwrap()
    }

    /// **An item holds the rest of its unit** (decision #138): the text after a bullet drawn in a
    /// sequence of its own, and its next line, are the item's, where by default each is a block;
    /// and a marker alone set against what follows it (`82.` `65`) opens none.
    #[test]
    fn an_item_holds_its_unit_and_a_number_set_against_its_digits_is_none() {
        let repr = sequenced_item_repr();
        let plain = artifact_of(repr.clone());
        assert_eq!(
            plain.markdown,
            "•\n\nCollected via surveys\n\nand stored.\n\n•\n\nKept safe.\n\n82.65\n"
        );
        let a = artifact_with(&repr, INFER_LISTS);
        assert_eq!(
            a.markdown,
            "- • Collected via surveys\nand stored.\n- • Kept safe.\n\n82.65\n"
        );
        assert_eq!(erasure(&a, LIST_ITEMS_INFERRED_FROM_MARKERS), 2);
        assert_eq!(
            erasure(&a, LAYOUT_UNIT_GAP_JOINS),
            erasure(&plain, LAYOUT_UNIT_GAP_JOINS) + 2
        );
        assert_eq!(
            erasure(&a, LAYOUT_UNIT_LINE_JOINS),
            erasure(&plain, LAYOUT_UNIT_LINE_JOINS) + 1
        );
        assert_eq!(
            erasure(&a, MCID_RUN_JOINS),
            1,
            "the item goes on in its text's sequence, whose own join holds"
        );
        a.validate().expect("tiles and balances");
    }

    /// **A list going on at the top of the next column keeps its depth** (decision #138): an item
    /// set above the one open before it starts the open items afresh, where the reading order
    /// divided no region, so the next column's bullets are not nested under the last one's.
    #[test]
    fn a_list_wrapping_into_the_next_column_stays_at_its_depth() {
        let repr = unit_lines(&[
            ("• Alpha", 108, 160, 700, 1),
            ("• Beta", 108, 160, 715, 2),
            ("• Gamma", 342, 400, 80, 3),
            ("• Delta", 342, 400, 95, 4),
        ]);
        let a = artifact_with(&repr, INFER_LISTS);
        assert_eq!(a.markdown, "- • Alpha\n- • Beta\n- • Gamma\n- • Delta\n");
    }
}
