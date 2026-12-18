# Open work

**What is pending, and what each item waits on.** A ledger, not a plan and not a decision record.
[`02-ROADMAP.md`](02-ROADMAP.md) owns the versions and [`00-NORTH-STAR.md`](00-NORTH-STAR.md) owns
the decisions; this page only tracks what is not done yet, so that nothing measured and left open is
lost between sessions. When an item moves, move it here in the same commit.

**Written 2026-09-16 against `main` at `fae4c90`; revised 2026-09-17 against the integration
branch for the version after 0.58.0, and again the same day when auto-tagging's round trip and its
measurements (S3, S4) and the writer review's fixes merged into it; and again that evening, when
that branch and the cross-OS jobs merged into local `main` (`89f9390`, `0edbaad`) and the owner's
decisions of the day were recorded as North Star rows #25–#31.** v0.57.0 was then the latest
published release, and the unpublished 0.58.0 release commit was `b4b4aa9`; local `main` carried it
and, after it, everything this page marks *done 2026-09-16/17*, for 0.59.0. **Revised again
2026-09-18, at the 0.59.0 release commit**, cut on local `main` after the full gate passed 9/9.
**Revised again 2026-09-20**, when 0.60.0 was cut and `main` was pushed with all three tags —
`v0.58.0`, `v0.59.0`, `v0.60.0` — and the release workflow ran green
on the last two. **Revised again later on 2026-09-20**, when the ODF heading slice closed §6's
ODT/ODP defect: `text:outline-level` is read, carried and projected, under
`markdown-blocks-v10` / `html-blocks-v10`. **Revised once more the same day**, when the
flattening that slice left behind stopped being silent — two `structural_erasures` codes — and
**the owner folded both slices under one `markdown-blocks-v10` / `html-blocks-v10`**, so there is
one identity move between 0.60.0 and whatever is cut next, not two. **Revised again
2026-09-24, at the 0.61.0 release commit**, which is what was cut next: the ODF heading
slices above ship in it, together with the `/Outlines` reader, the text-box rule and the two
limitations that until then lived only in prose. **Revised again 2026-09-28, at the 0.62.0 release
commit**: the fixes from the two adversarial reviews of 0.61.0, `gutter-columns-v4` and decision
#33's pre-release `main` ship in it, with the eight rule ids those fixes owed. **Revised again
2026-09-30, at the 0.63.0 release commit**: the rest of review 2026-09-26, the two cost findings of
2026-09-25, the PDFDocEncoding table and decision #35's two profile fields ship in it, with the six
rule ids those changes owed. **Revised again 2026-11-26, at the 0.66.0 release commit**, tagged
`v0.66.0` the same day. `CHANGELOG.md`'s header says which versions carry a GitHub Release.

**How to read the status column.**
- **ready** means nothing but effort stands in the way.
- **owner** means it waits on a decision only the owner makes.
- **evidence** means it waits on a measurement or a corpus nobody has yet.
- **blocked** names the item it waits on.

**Percentages are given only by gate clause**, because the remaining work is unscoped and a figure
by effort would be invented.

---

## 1. In progress

No release is in progress. **0.67.0 was tagged and pushed on 2026-12-09**, and `main` now carries
`0.68.0-dev.1` so no build of it claims the version just released (decision #33). Every version
from 0.58.0 to 0.67.0 is tagged and pushed; `CHANGELOG.md`'s header says which of them carry a
GitHub Release, and each version's entry there says what it changed. **0.67.0's Release object, with
the five assets the workflow builds, is the owner's to publish** (`RELEASING.md` §5.4 to §5.6 and
§8); nothing goes to crates.io, npm or PyPI.

## 2. v2.2 — layout and accessibility (a roadmap version)

**Gate: met.** Decision #27 (2026-09-17) makes the roadmap's two clauses the whole gate.
- **Clause one, met at 0.42.0:** a region is emitted wherever the cut divided a page and nowhere
  else.
- **Clause two, met on the fixtures 2026-09-17:** a tag this engine writes is one it can read back
  and ground against. Scoped in [`23-AUTO-TAGGING-SCOPE.md`](23-AUTO-TAGGING-SCOPE.md), cut into
  slices in [`24-AUTO-TAGGING-MILESTONES.md`](24-AUTO-TAGGING-MILESTONES.md); S1 to S4 are all on
  `main`. S3's round-trip tests pass, and S4 published the round trip over 293
  documents: 129 tagged, every one read back as computed, projected and grounded as its untagged
  original ([`measurements/auto-tagging/README.md`](measurements/auto-tagging/README.md) §2; the
  numbers sit in docs/23's amendments block). North Star decisions #25–#27 record the shape.

Everything else filed under v2.2 has shipped: D4-S0 to S4, the `v2.2-S0` to `S8` labels (0.43.0 to
0.50.0) and the block cut (0.55.0).

### 2.1 Clause two: auto-tagging

| Item | Status | Waits on |
| --- | --- | --- |
| Scope document for the second half | **done 2026-09-16** | [`23-AUTO-TAGGING-SCOPE.md`](23-AUTO-TAGGING-SCOPE.md), revised the same day after a three-lens adversarial review (23 findings folded in) |
| Private `/O` owner name and the attribute keys and values under `/A` | **done 2026-09-17** | `/O /EthosParser`, `/Derivation /Computed`, `/Rule (gutter-columns-v3)`, read under `/A` and through `/ClassMap` (docs/23 §3.3, §4.1). Recorded as North Star row #25 |
| Which wire object says a tag over `Extracted` text was `Computed` | **done (S1)** | `pdf_tagged.derivation` on every tagged locator, always stated (decision #20), and the document-scoped `structure-tree-engine-written`; `struct-tree-v1` → `struct-tree-v2` (docs/23 §4.2) |
| Read-back of the attribute | **done (S1)** | `structure.rs` reads `/A` in every shape and `/C` through `/ClassMap`, binds `Computed` under an engine-written element, refuses a malformed owned object naming the element; four hand-written fixtures in the writer's tree shape plus the `/OBJR` pair hold it |
| Milestones document | **done 2026-09-16** | [`24-AUTO-TAGGING-MILESTONES.md`](24-AUTO-TAGGING-MILESTONES.md) |
| Writer subcommand: `tag`, the tree, one sequence per block where the stream allows, `/ParentTree`, filling absence only, the self-check | **done (S2)** | The writer review's 14 confirmed findings are fixed or recorded: the self-check compares every page's counters and walks the tree as written (`5c26a72`); new objects never take a number a dangling reference names, stale `/StructParents` keys are refused, and streams are removed only when nothing names them (`8500ab3`); that commit's own adversarial review found its numbering rule wrote a ten-million-entry cross-reference table for one dangling `10000000 0 R`, which qpdf and Ghostscript could not read while the self-check passed, and `0c7a3c9` numbers from the highest held object instead, removes an indirect `/Contents` array with its streams, reads a null key as no key, and checks each element's `/Type` and `/P`; the `/Properties` resolver has its own test (`5e649dc`); the rest are docs/23's amendments. Over 293 documents: 0 self-check, filter, decode or tokeniser refusals |
| Read-back test: write a tag, re-extract, confirm it reads as `Computed` and grounds; the projections equal the untagged original's | **done (S3)** | `group_key` reads a computed sequence as no declaration; `tag_roundtrip.rs` holds four acceptances on four fixtures, and S4 measured the projections equal on 129 of 129 tagged documents |
| #23's re-refusal measurement | **measured** | The misread rate needs no twin: on `nist-sp-800-207`, 8.9% of blocks hold two or more author `/P` (5.0% outside tables), 3.5% of `/P` are split, all at page breaks (README §1). The consumer: 0.58.0 binds all 41,208 runs of the 129 written trees as author structure, no `derivation` on any (README §2) |
| §7.1's multi-sequence blocks by cause | evidence | 74 of 453 blocks are more than one sequence, but the writer holds each sequence's cause in its plan and prints it nowhere, so the buckets §7.1 asked for are uncounted (docs/23 amendments) |

### 2.2 The block cut (shipped 0.55.0)

| Item | Status | Detail |
| --- | --- | --- |
| A consumer for `TextRunAttributes.block` | **done** | Auto-tagging writes one element per `(page, region, block)` (docs/23 §3.1) |
| Wire tests for the two hops that carry `block` | **done 2026-09-16** | `leading-gap-two-blocks`, the first fixture authored for the leading-gap cut, and three tests in `extraction.rs` (`7620bd2`) |
| Declare the cut's limits on the artifact | **done 2026-09-16** | Profile-scoped `block-subdivision-leading-gap-only` on every PDF extract artifact (`475a069`): whitespace only, no indent branch, 63.7% recall at 100% precision on one document, never a paragraph |
| A second labellable document with a different paragraph-break pitch | evidence | `19-BLOCK-SUBDIVISION-SCOPE.md` §11.4. It would reopen the 1.60× vs 1.15× choice |
| Re-test the cut's normaliser now that type size is readable (em- vs leading-normalised gaps) | evidence | Needs the item above for more than one document |

### 2.3 The local plan's other v2.2 definition

The local plan is not part of this repository. It defined "v2.2 done" as three conditions. Their
state, and the reconciliation recorded as North Star row #27:
- a refused table candidate emits something a retrieval pipeline can use — retired on the plan's own
  finding that there is nothing useful for a refused candidate to emit;
- TEDS re-measured and published as a band — **done 2026-09-16 at 0.58.0**: 0.0000..0.9802, median
  0.0000, 28 of 42 at zero ([`measurements/opendataloader-bench/README.md`](measurements/opendataloader-bench/README.md)),
  an instrument under decision #18, not a gate;
- the block cut has a consumer — auto-tagging (§2.1).

**Recorded 2026-09-17 as row #27:** the plan's definition is retired, and the roadmap's two clauses
are the gate.

## 3. v2.3 — distribution (decision #28)

v2.3 is a roadmap version since 2026-09-17, by North Star decision #28, which amends
`02-ROADMAP.md`'s *no new version numbers* and row 15's order. It has no scope or milestones
document yet (§4).

**The gate: both conditions measured on the release binaries, 2026-09-20** (amended; it read *0 of
2 met, and half of condition 2 is measured* until the first tag push produced them).
1. Prebuilt binaries on three platforms: `release-artifacts.yml` ran on the `v0.59.0` and
   `v0.60.0` tag pushes and produced **four targets, every one `verified`** — Linux
   (`x86_64-unknown-linux-gnu`), Windows (`x86_64-pc-windows-msvc`) and both macOS architectures,
   each built AND executed on the runner that built it (runs 35501680637 and 35501680336). They
   are workflow artifacts; a user can install one when the owner attaches the bundle to a release,
   which is the step that remains (6.3).
2. Byte-identical on all three: **one fingerprint on all four runners**, on the release binaries
   themselves rather than on CI builds — the assembly refuses to write `SHA256SUMS.txt` at all if
   any runner's fingerprint differs, so the file existing is the measurement. The instruction-set
   axis (aarch64 against x86_64 under Rosetta) was already measured locally, and `cross-os-identity`
   passes on every push (6.1).

The plan's other condition, *a quote grounded to its own glyphs*, is dropped by #28: it needed word
boxes, which doc 22 refused.

| Item | Status | What remains, and what it waits on |
| --- | --- | --- |
| 6.1 Cross-OS byte identity | **met on both halves, 2026-09-20** | **The release binaries now carry it too:** the `v0.59.0` and `v0.60.0` tag pushes each produced one fingerprint across `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-apple-darwin` and `x86_64-apple-darwin`, all four `verified` (runs 35501680637, 35501680336) — the half this row said waited for 0.59.0. **What would reopen it:** GitHub migrates `ubuntu-latest` to Ubuntu 26 on 2026-10-19 (the runs' own notice), and a runner image change is exactly the kind of thing that can move a Linux binary's bytes; the first release built after that date is the one to check. Before that: | **Measured:** the first push of `main` to carry the jobs (`791f0fe`, run 35318173062) built the release engine on all three systems and `cross-os-identity` passed — byte-identical digests over 81 documents, 320 of 324 rows non-empty. That is the operating-system axis of v2.3's condition on CI builds; the other half, verified release binaries, waits for 0.59.0 (`RELEASING.md` §8). Before that run: *the jobs exist and have never run, so nothing is proven yet.* `ci.yml`'s `cross-os-digests` builds the release engine on `ubuntu-latest`, `macos-latest` and `windows-latest` and runs `ci/artifact-bytes.py` on each; `cross-os-identity` fails if the three digest lists differ by a byte, if any row records a crash, or if any list carries fewer than 329 non-empty, exit-0 artifacts (332 of 336 since decision #29's three heading fixtures), so a run of refusals cannot pass. Inputs: 84 documents — every engine and office fixture, and six of the eight gate PDFs. **Not covered:** `nist-sp-800-53Ar5` and `nist-sp-800-161r1` (runner time and memory) and the Ethos conformance corpus. Windows fixes made for it: `fixtures/** -text` in `.gitattributes`, because a CRLF checkout made the engine refuse all 42 hand-built ASCII PDFs; and `.exe`, `os.devnull` and LF output in `ci/artifact-bytes.py`. The gate harness on Windows: all workspace targets, tests included, type-check for `x86_64-pc-windows-gnu`, but nothing has been linked or run there, `ci/gate.sh` and the test suite included. ~~**Waits on:** the owner's first push to `main`, then reading that run~~ — read 2026-09-18, green |
| 6.2 Memory ceiling | mostly done | ~~Whether a caller-settable byte ceiling or a PDF decompression ceiling is wanted (owner)~~ — decided 2026-09-28, decision #34: constant ceilings on decoded bytes and content operations, per stream, page and document, and no caller knob (`measurements/memory-ceiling/` §17); what opening a file reads is held to 1 MiB and 32 times its size since decision #209. Verify-path wall time: option B (hash the input span) or C (lossless parse, then B) (owner; option A shipped in 0.55.0). Closed 2026-09-16 at 0.58.0 (memory-ceiling §15): the sizing rule is restated as 7 MiB + 5.4 MiB per admitted page + 0.33 MiB per document page, every coefficient the worst measured, over by 3.6% at its tightest point where the old rule was over by 44% on the worst case; and the `--max-pages` floor is separated — the structure tree is 28 MiB of the 733-page document's 221 MiB, the other 193 MiB the source bytes and parsed object graph, which a page budget cannot reach |
| 6.3 GitHub Releases, three platforms | **done for 0.60.0, 2026-09-20** | **`v0.60.0` is released** with Linux, Windows and both macOS architectures — the first release built on every platform it ships. The assets went up as the workflow's `release-bundle.zip` whole rather than as the five files §8 names, and a published release is immutable here, so it could not be repaired: the notes were rewritten to unzip first, and `RELEASING.md` §8 carries the rule for next time. The published archives were checked against the verify job's digests and match. | **It ran twice and both were green**: `v0.59.0` (run 35501680637, 10m 53s) and `v0.60.0` (run 35501680336, 8m 23s), four `verified` targets each, `release-bundle` uploaded. 0.58.0's tag started nothing, as §8 predicted — its commit predates the file. Remaining: the owner attaches each bundle to its release. Before the runs: `.github/workflows/release-artifacts.yml` — on a `v*` tag push or by hand with `ref` and `targets` — builds `ethos-parser-cli` natively on `ubuntu-latest` (x86_64 gnu), `windows-latest` (x86_64 msvc), `macos-latest` (aarch64) and `macos-15-intel` (x86_64), each leg running `ci/release-artifacts.sh --native --tag <tag>`: build, execute over all eight gate PDFs, fingerprint, package. `verify` runs `--assemble` and writes `SHA256SUMS.txt` labelling every target `verified` only if every fingerprint is whole and byte-identical — 6.1's OS axis measured on the release binaries themselves. It publishes nothing (`contents: read`); the owner attaches `release-bundle` by hand (RELEASING.md §8). Known risk: the arm64 macOS runner has 7 GB against a 4.7 GB extract peak; `targets` drops a leg and §8 covers it locally. **Waits on:** the first tag push or dispatch, and reading what it finds |
| 6.4 PyPI wheel | owner | Publishing is the owner's. D8, whether the package ships a platform binary, is deferred by the owner (2026-09-17). **Irreversible** |
| 6.5 npm platform binaries | owner | As 6.4: the owner's, with D8 deferred. **Irreversible** |
| 6.6 Word-level boxes | refused | `22-WORD-BOXES-SCOPE.md` §7 names what reopens it |
| 6.7 `locate(representation, quote)` in CLI, MCP and SDK | **done 2026-09-18, S0 to S3** | Decision #30 bounds it: a representation and a string in, locations out; no verdict, boolean or claim; a match rule of the engine's own. [`26-LOCATE-SCOPE.md`](26-LOCATE-SCOPE.md) settles the shape — `ethos.parser.locations.v0`, the rule `locate-scalar-exact-v1` (code-point-exact on scalars, joining runs inside one block of the cut and never across two), occurrences as node ids, offsets and the record's own geometry, and every verdict-shaped convenience refused by name — and [`27-LOCATE-MILESTONES.md`](27-LOCATE-MILESTONES.md) cuts it into S0 (the documents, done), S1 (the core query, the profile field, the cap measured — **done**: `locate` and `ethos.parser.locations.v0` in `ethos-parser-core`, `locate_rule` on the profile and the profile re-pinned, 23 tests across three crates plus an ignored instrument, and the cap confirmed at 1,000,000 on a measured 127.6 MiB at the ceiling, [`measurements/locate/README.md`](measurements/locate/README.md)), S2 (CLI, MCP and both SDKs in one slice — **done**: the eleventh subcommand with no exit 1 ever, a fourth MCP tool whose summary is counts only, `locate()` in both SDKs with the quote through a file rather than argv, and a `locations.draft.json` with its guard) and S3 (the measurements over `fixtures/gate` — **done**: a citation-length quote occurs exactly once on all eight documents, a short quote's band is 37 to 8 924 with the worst named, one occurrence is 53 node parts on the most shredded, and a call costs 20 ms plus the record at 80 MB/s with the search a rounding error beside it) |
| 6.8 crates.io, five crates in order | owner | Publishing is the owner's. Last in the ordering. **Irreversible** |
| 6.9a Declare the empty-user-password open | **done 2026-09-17** | Decision #31 (proposal 1 of [`25-KNOBS-SCOPE.md`](25-KNOBS-SCOPE.md)): `encrypted-empty-user-password`, document-scoped, on every artifact from such an open, from `extract` and `classify` alike; contract §8 carries the amendment. Of the 311 PDFs in every corpus here, 1 is encrypted and needs a secret, and 0 open on the empty password |
| 6.9b Password knob | deferred (#31) | Reopens on a corpus this repository can pin whose documents need a user password the caller holds; then never on argv or over MCP (docs/25 §3.3) |
| 6.9c Page sets | deferred (#31) | Reopens on a named caller, as a third `PageBudget` variant with no adapter line (docs/25 §4.3) |

## 4. Owner decisions pending

| Decision | Blocks |
| --- | --- |
| **Should a line naming a figure or a table rank as no heading?** Measured and built beside decision #187 and deliberately left out of it ([headings/README.md §18](measurements/headings/README.md)). A page's `Figure 2.1:` set in display type, or bold with room above it, is the document's level 1 today, because decision #159 asked a label standing alone to name no figure while the ranked tiers asked nothing. Narrowing it takes fourteen `#` lines off opendataloader-bench, raises four documents and MHS to 0.731960 from 0.725587 — **and takes `01030000000036` from 0.4350 to 0.0000**, because its only ranked line *was* its caption and one ranked line keeps every label at level 7, so the document ends up writing no `#` at all. Its real heading is a bold line set below the body em, which no clause of this rule reads. So the narrowing is right about captions and cannot ship until that document has a heading from somewhere else: the question for the owner is whether to take one document to nothing for a mean that rises, which the standing bar on this work says no to | `headings.rs::Levels::place`, decision #187 |
| ~~**Should a list that spans a whole page be refused?**~~ — **MEASURED AND REFUSED 2026-12-05, and the premise this entry recorded is false** ([list-roles/202](measurements/list-roles/202-2026-12-05.md)). The entry said `text_simple__bamboo`'s producer "tags an entire restaurant menu as one list". It does not: of its 11 tagged elements it declares 5 as `L/LI/LBody/P` and the dish names as `/H3`, and the list covers **20.5%** of that page's runs. Across 4,970 distinct public documents **no page is 99% or more one list** — the maximum is 0.963 and the median 0.319 — so the shape the rule was aimed at does not occur. And on the only named instance the rule would buy nothing: refusing the list writes `**STARTERS**` where the ground truth wants an H3 title, which still fails. What the document really shows is a producer disagreeing with the ground truth about which lines are headings, which is decision #184's and #200's class, not a rule about extent | `markdown.rs::list_role`, decision #184 |
| **docs/23 §3.6 row 2's reopening count:** 146 of the 200 opendataloader-bench documents (all PyPDF2 page splits) are refused for marked-content ids without a tree, the shape the row says reopens with a corpus count showing it is common | Whether `tag` ever writes around a document's orphaned ids |
| **docs/23 §3.5's reopening condition for an incremental update:** 6 of 4,116 reals outside content streams do not survive `f32`, in 2 PyPDF2 documents, below the ninth significant digit — non-zero on one producer; whether it is *a producer that matters* | The full re-serialisation |
| **D8:** may the Python and Node packages ship a platform binary (reverses v1.2-S2)? **Deferred by the owner 2026-09-17** ("later"); **2026-09-30 (North Star #35): decided before any registry publish, and not before 0.63.0** | 6.4, 6.5 |
| ~~**Reading order: replace the identity fallback?**~~ — **DECIDED AND BUILT 2026-09-26**, `gutter-columns-v4` (North Star #32). Where the vertical cut divides nothing, the page is read top to bottom by the leading-gap slabs `blocks.rs` already computes for `block`, content-stream order kept inside each and a table moving whole; a page the cut divides is untouched, and the refusal of a global sort over runs stands. Measured on opendataloader-bench ([the amendment](measurements/opendataloader-bench/reading-order-causes.md#amendment-2026-09-26--the-sweep-was-built-and-measured)): NID **0.8714 → 0.8810**, TEDS 0.1704 unchanged, MHS 0.3353 → 0.3438; ordering cost 0.0465 → 0.0368, so a fifth of what the 0.9162 ceiling named; the 74 single-sweep documents do not move, and of the 126 others 49 rise, 4 fall and 73 hold. At equal version over 426 inputs, 67 documents change run order on 196 pages and nothing else moves but the rule id, the profile hash and the `reading-order-geometric-only` text. **Still open:** the 0.0368 left — four of the five worst ordering documents are pages whose modal-leading guard declines (slides and posters), so the sweep never reaches them — and a page set in columns the cut cannot divide, which the sweep reads across its gutter (the three largest falls, `01030000000013` −0.1712 the worst). The peel stays refused at net −0.1042 | — |
| ~~**Read the document's own `/Outlines` (PI-A)**~~ — **BUILT 2026-09-24**, `outlines-v1`. The scope's §8 bar 1 is met on its own constants: **2 273 entries** over the six gate documents that carry one, per-document 1251/433/347/160/69/13 at declared depths 5/5/3/3/3/2, **0 unresolved destinations**, 69 undecodable titles — every figure matching the independent instrument that measured them first. `capabilities.outlines` true, `outline_rule` `outlines-v1`, `profile_sha256` `sha256:3de0bdda33…`, `REPRESENTATION_SCHEMA_VERSION` 0.7.0, `EXTRACT_SCHEMA_VERSION` 0.5.0. **`S-ENC` shipped in 0.63.0** (Annex D.2's 0x80–0x9F vendored, 2026-09-30; `29-OUTLINES-SCOPE.md` §9). **What is still open from the scope:** `S3` (the PI-B title-versus-page-text cross-check, its own measurement), and bar 6's `tag` round-trip, which needs **an untagged fixture carrying an `/Outlines`** — this repository owns none, and the scope says to state that rather than let the bar pass vacuously | The two above |
| ~~**D1:** reverse P14 narrowly for roles on geometric blocks.~~ **DECIDED 2026-09-30 (North Star #35): no** — P14 stands; a block says where, never what (decision #19). Auto-tagging writes `/Div`, never `/P`, and says what moves if D1 is taken (docs/23 §3.2) | The local plan's tag role |
| ~~**D3:** publish a head-to-head comparison, which reverses O26.~~ **DONE 2026-11-01 (North Star #108):** the README ranks this engine on ParseBench and opendataloader-bench, losses included, with every other row copied from the benchmark's own published results. The internal run against `lit` 2.14.6 on 2026-09-20 ([`measurements/liteparse-head-to-head/`](measurements/liteparse-head-to-head/README.md)) stays a record of 0.59.0, not the published comparison | — |
| ~~How a text-run box declares its kind~~ — **SETTLED 2026-09-24.** `text_box_rule` on the profile, carrying `advance-over-font-envelope-v1`; contract §5.3's *pending decision* paragraph is replaced by what was decided. **The id IS the declaration**: it names the construction — the pen's advance along the baseline over the font's ascent-to-descent envelope across it — which is *not glyph ink*, and narrowing the box to ink would move the id. **On the profile, not on each box**, because every text-run box in an artifact is built the same way. `capabilities.measured_ink_boxes` keeps its name: it is on the wire and renaming it would break a consumer to fix a word, and its own docs already say it means *a box was produced, not what kind*. **Still open and NOT this repository's to close:** `ethos.grounding.v1` has no field for a box's kind (§11), so a consumer reading a grounding artifact alone still cannot tell — widening that schema is a change to the **verifier's** contract. `profile_sha256` `sha256:b41f27cab5…` | — |
| ~~Retire the unruled table rule, and whether `table_detection.unruled` moves off `unruled-align-v1` after the precondition reorder.~~ **Measured 2026-09-18** ([`measurements/opendataloader-bench/tables-why-zero.md`](measurements/opendataloader-bench/tables-why-zero.md)): on 11 of the 28 TEDS-zero documents the rule projects *every run on the page* onto two axes, so the candidate holds 4 680–14 941 cells where the truth's tables hold 5–112, and the 4 096-cell ceiling refuses it. **DECIDED 2026-09-30 (North Star #35): build the candidate per `region` — then measured, and DEFERRED:** per region and per leading-gap slab both recover 0 of the 11; the slabs isolate the tables and the gutter floor refuses them (word-level runs). Joining a line's runs into phrases first is its own slice ([the amendment](measurements/opendataloader-bench/tables-why-zero.md)). Building the candidate per `region` instead is a narrowing, so it cannot buy a fabrication by construction — the strongest lead the table track has | — |
| The geometric table rework (ruled-rects-v4 to v6) was the owner's choice in the plan only. `table-gate-v1.md`'s header carries a dated amendment recording the gap; recording it under #18 is the owner's | Governance |
| **v2.3's documents.** `02-ROADMAP.md` gives every version a scope and a milestones document before code; v2.3's items are independent and some already have code (the release and cross-OS workflows). One document pair for the version, or a scope per item that changes the engine | `locate` and headings, before their code |
| **The roadmap home of inferred headings (#29).** The local plan filed D2 under v2.2's steps, whose gate #27 closed; decision #28 did not list it under v2.3 | The roadmap row only |
| The rest of the plan's D1 to D8. D2, D4 and D7 are recorded as North Star #29, #28 and #30, and D5, keeping auto-tagging, as #25. D1 (#35) and D3 (#108) are decided above, and D8 is deferred. D6, landing wire changes before a first registry publication, waits with the packages | Governance |
| Semver for byte-identical but source-breaking type changes: the `Arc` in `StructuralLocator::PdfTagged`, and `GeometryAbsence` growing without `#[non_exhaustive]` | Release policy |
| `font_size` stays the raw `Tf` operand, and `advance` stays in its pre-rotation frame: keep, document, or change | Wire meaning |
| ~~The research memos in the root commit `f04c488`, reachable from public `main` and three immutable releases. Removal means rewriting every SHA~~ **DECIDED 2026-09-30 (North Star #35): they stay** — five immutable releases now sit on that history | **Irreversible** either way |
| Repository security settings. **Dependabot is done 2026-09-24** — it is a file, `.github/dependabot.yml`, and it arrived with the other half of the same problem: every third-party `uses:` in `.github/workflows/` was a mutable ref and all 48 are now pinned by SHA. **Two of the remaining three were then turned on the same day**, from the browser and on the owner's explicit grant: **secret scanning** and **push protection** are both ON, and the `v0.61.0` push went through push protection without a hit. Dependabot alerts, Dependabot security updates and the dependency graph are ON too. **Organisation-wide 2FA is deliberately NOT set** — enforcing it can lock out org members who have not enrolled, so it stays the owner's to schedule. **Private vulnerability reporting is still off** and is the one remaining switch with no side effect. **`dependabot.yml` is live**: its first run opened ten version-update PRs (#35-#44). Two of them are not routine — **#43 `lopdf` 0.44.0 -> 0.45.0** moves `backend.version`, which is a profile field, so merging it moves `profile_sha256` and is a reader change; **#40 `skrifa` 0.39.0 -> 0.47.0** is eight minors across the font metrics the box rule is built on. Neither is an auto-merge | Settings, owner |
| **A date set flush right on an entry's own line, where the producer draws it after the lines below it.** A side-cell clause was built and measured (`side-cell-rows-v1`, geometry only, no role read: a run on the first line of a block of two or more lines, not furniture, the gap before it at least 12pt and no wider than the ink to its left, and no other line of the block drawing in that column). It is safe — 5 of ParseBench v1's 2,553 pages change and **none falls**, 1 of opendataloader-bench's 200, nothing on office-resumes or financial-en, and one private résumé whose words, entries and name are all unchanged; heading counts are **+0 on every corpus with identical multisets**. Two regressions were found and closed on the way, both a page number welded onto a running head: a furniture guard closed one, and the gap bound — chosen against four populations at once rather than against the falling page — closed the other. **It was not landed, because it buys nothing where it was aimed:** the join arm pairs a run only with its reading-order predecessor, so where a producer draws the right-hand cell *after* the lines below it the clause cannot reach it at all — which is the shape both corpus résumés use, and 2 of 200 opendataloader-bench rows. The education-year field does not move by one entry. Reaching it means the reading-order half instead, and **that is the decision**: its narrow forms catch nothing (the cumulative geometric narrowing reaches 0 of 200 public documents, and decision #133's own half-width test misses half the real cases, a date range measuring 56% of its degree line), while its blanket forms touch **110 to 129 of 200**, and the only predicate that separates them reads a **role**, which P14 refuses. Decisions #157 and #164 already read a drawn-late run beside its caption, so the machinery exists elsewhere in the engine | The education-year field against the parser being replaced (4 of 60 against 18 of 60), and whether a role may gate a reading-order clause |
| **The eight office profiles declare `markdown: false`, `html: false` and `markdown_rule: "not-run"`, while the CLI projects their records every day.** Stamping the PDF default profile is what made that pair read as consistent, so decision #179 did not create the contradiction — it uncovered it. An office Markdown artifact now names a profile that says this projection is not emitted. Resolving it moves every office representation's bytes, so it is a decision and not a defect fix | Whether an office profile may declare the projections its reader's records are projected through |
| **Is `weezl` named in `BackendIdentity::components`?** Decision #180 makes it a direct dependency of `ethos-parser-pdf`, which calls it to ask whether an `/LZWDecode` stream reached its end-of-data code. Left OUT, which is the status quo: `weezl` has decided what text comes out of every `/LZWDecode` page since the backend landed — it *is* `lopdf`'s LZW decoder — and `backend.version = lopdf 0.44.0` already names it the way `nom` and `encoding_rs` are named; #180 gives it no new influence over what a document reads as, and naming it would move `profile_sha256` on all nine profiles and force a full artifact regeneration to describe an influence that did not change. Against that: the engine now calls it directly, and a bump that moved `LzwStatus`'s meaning would change which documents are refused, which is output. The coupling that matters is pinned by a test meanwhile — `the_lock_file_resolves_one_weezl_for_the_checker_and_the_decoder` fails if the lock ever holds two. Cost if named: one constant, one `components` entry, `named == 19` in that guard, re-blessed pins and a moved `profile_sha256` | One commit and a regeneration, or nothing |

## 5. Ready now — no decision needed

- ~~**On an untagged page a bold run breaks its line at a raised or lowered mark**~~ — **done
  2026-12-02, decision #186.** Two causes, either alone enough to break it. `script_continues`
  asked `body_line_continues`, whose unit filter excludes bold so that a bold line keeps its own
  block (decision #47's label tier): but the two runs are one line with a mark off its baseline,
  not two lines, so `mark_pair_shares_a_unit` keeps the heading exclusion and drops the bold one —
  `body_line_continues` itself is unchanged, and a bold line still keeps its block. And
  `script_continues`'s own `glyph` read 0 where `pitch_reference` has no entry for a face, which
  collapsed its two-glyph bound to zero; all three runs can be the only one in their `(font, size)`
  pair, so unlike decision #185 there is no measured neighbour to borrow from and the glyph is
  measured from the run's own advance over the codes it draws.
  **The heading exclusion this entry records as kept was dropped later, by decision #200**, once the
  documents showed what it was doing: it never held a mark off a heading — it cut the heading in
  two, and the lone caller could rank as a heading of its own.

- ~~**A content stream cut short by a failed Adler-32 check says nothing**~~ — **done
  2026-12-01, decision #183.** `deflate_reaches_its_end` told two outcomes apart where there are
  three: data that does not reach its end (refused since #180), data that ends with its check
  passing, and data that ends with the check failing **and bytes already returned**, which is the
  only one that loses content. The third declares `content-stream-check-failed-short`, document
  -scoped, with the stream count and the bytes the backend did not return. The discrimination is
  `lopdf`'s own retry condition, called with the same crate rather than replicated, so a stream
  failing its check early — returned whole — is not declared. It fires on no document in any
  corpus here, and the behaviour is shown on a probe instead: a 1,000-line page read as 813 lines
  at exit 0 with no limitation before, and declares one after, with the same 813 lines. Nothing
  else moves: every projection byte-identical, every other limitation identical in content and
  order, nothing removed, no profile hash moved.

- ~~**A `LZWDecode` or `ASCII85Decode` content stream corrupt part way is read in part and
  accepted**~~ — **done 2026-11-30, decision #180.** `content_operations` checked
  `FlateDecode` only; `lopdf` returns a partial decode as a success for all three filters it
  implements, and the other two had no check. Both now refuse by name, in the same loop, wherever
  the filter sits in the chain: `tagging::lzw_reaches_its_end` asks `weezl` whether the codes
  reached their end-of-data code, `tagging::ascii85_reaches_its_end` asks whether the data reaches
  its end without a byte the decoder stops at. Each mirrors where `lopdf` stops rather than what
  the standard permits, because a check stricter than the decoder refuses pages that read: a
  stream whose `~>` is followed by whitespace, an empty stream, and padding bytes after an
  end-of-data code are all accepted, the first two pinned by assertions. Measured: all 57 live streams in 25 documents still
  read, byte for byte.

- ~~**A declared heading that projects as a paragraph says nothing about it**~~ — **done
  2026-09-20**, in the slice after the one below. `Coverage::structural_erasures` gains
  `heading-level-unresolved-v1` (the element stated no level; its depth is in `styles.xml`, which
  the readers declare unread) and `heading-level-unrepresentable-v1` (it stated a depth neither
  Markdown's six `#` nor HTML's six `<h>` can write). **Two codes rather than one**, on
  `NON_TEXT_NODES_NOT_PROJECTED`'s rule — *"Folding the two together would make one count answer
  two questions"* — and the axis between them is a date: a slice that opens `styles.xml` drives the
  first toward zero, and nothing will ever make `<h300>` an element. **Neither carries a `gfm-`
  prefix**, on `MCID_RUN_JOINS`'s precedent. One predicate, `odf_heading_erasure`, called by both
  projections into their own maps, so the counts are equal by construction;
  `heading_level`'s `Option<u8>` is deliberately not widened, because `hyphen_tail` reads it twice
  as a boolean. **Folded under the same `-v10` as the slice below, on the owner's
  decision 2026-09-20**, so `profile_sha256` stays `sha256:850e4fa3…` and the two slices are one
  comparability boundary. The fold is recorded in `CHANGELOG.md`'s 0.61.0 entry with what it costs: an
  intermediate `-v10` was on `origin/main` between `d963edf` and the fold that projected ODF
  headings without counting the flattened ones, so two commits in this repository's history emit
  different artifacts under one id. Accepted because **no artifact was ever published under the
  intermediate** — no tag, no release, source only.
- ~~**An ODT or ODP declared heading projects as a paragraph**~~ — **done 2026-09-20**, the §6
  defect closed. `odt::outline_level` reads `text:outline-level` through `xml::resolved_attribute`
  on `<text:h>` only; `OfficeParagraphAttributes` and `OfficeOdfShapeAttributes` each carry it as
  `Option<u32>` with `skip_serializing_if`, so a block that stated none serialises the bytes it
  did before the field existed; `heading_level` gained a fourth source and both projection ids
  moved to `-v10`. **Three questions the slice had to settle, each answered against guessing:** an
  absent `text:outline-level` is `None` and never level 1, because the level a bare `<text:h>`
  displays at comes from an outline style in `styles.xml`, which the readers declare unread; the
  type is `u32`, because ODF names no ceiling and clamping repairs a document that is not broken;
  and a level past six projects as a paragraph, because `#######` and `<h300>` are not things
  these formats have. `structural_locators` **stays false** on both ODF profiles — an outline is a
  tree and a level is one element's statement about itself, which is the grammar
  `OdfBlockKind::Heading` has been on the wire in since v2-S5. **Not in scope and still open:**
  DOCX, which needs an `Event::Empty` arm before `<w:pStyle/>` is even visible, and ODS, which
  discards the heading flag when a block closes.
- ~~**Headings inferred from font size or font name** (decision #29)~~ — **done 2026-09-18, S0 to
  S4, for 0.59.0**; S5, the font clause, stays conditional on its own measurement. Scoped in
  [`28-HEADINGS-SCOPE.md`](28-HEADINGS-SCOPE.md). **S1, the reader**: the rule reads the rendered
  em, sets `inferred_heading` on a line of a document with no author structure, and declares
  `headings-inferred-from-type`; tagged documents are byte-identical but for the profile hash, and
  it fires on none of the 58 pre-existing engine fixtures that extract. **S2, the projections**: an
  inferred heading is `#` and `<h1>` under `-v8`, the gate documents' projections are unchanged but
  for the ids and digests, and an engine-tagged page keeps its heading. **S3, the bound**: the owner
  chose to repair, and `type-size-v2` cuts false headings 3,097 → 147 and meets the rate bound
  (0.00%..4.61%); the count bound's one breach is `nist-sp-800-218`'s own title, ten lines in
  display type tagged `/P`, **which the owner accepted on 2026-09-18**. **S4, MHS**: 0.0000 → 0.3321
  on opendataloader-bench, non-zero on 57 of 107 documents
  ([`measurements/headings/README.md`](measurements/headings/README.md) §6). What the scope settles,
  each on a measurement: the signal is the **rendered em**, not the field spelled `font_size`, which
  carries one distinct value on 87 of the 200 bench documents and on all four gate documents
  measured; the unit is the line; one level, because the harness flattens them and all 193
  ground-truth headings are level 1; the verdict goes on the wire as an attribute absent where
  false, with `heading_inference_rule` on the profile and a document-scoped declaration; and the
  size clause ships alone at a **5% per-document false-positive bound**, with the font clause held
  as a conditional slice because adding it measures 91.7% recall at up to 15.76%, on a stand-in
  signal. Which roadmap version carries it is pending (§4).

- ~~**Re-run a private corpus** as an instrument after 0.58.0~~ — **done 2026-09-18**: the census was
  re-run in 13 s on the build at `a18b2b0`. opendataloader-bench
  was re-run on 2026-09-16 (NID 0.8697, TEDS 0.1704, MHS 0.0000).
- ~~**Right-to-left text: should an artifact declare that no bidi reordering was applied?**~~ — **done 2026-09-23.** `right-to-left-not-reordered`, document-scoped, counting the runs whose text holds a scalar from a right-to-left block. **Conditional, unlike the two unconditional codes**: the reader already has the text, so whether it applies is a fact about *this* document and a document drawing none declares nothing — which is what makes it worth reading when it appears. The test is a **block** test (`U+0590`–`U+08FF`, `U+FB1D`–`U+FDFF`, `U+FE70`–`U+FEFF`, and since review 2026-09-26 the astral right-to-left ranges `U+10800`–`U+10FFF` and `U+1E800`–`U+1EFFF`), not Unicode's `Bidi_Class`, which this engine does not carry, and the wording claims blocks rather than classes so it is true of what it measures; it over-includes a few non-RTL scalars in those blocks, which is the safe direction. **Byte evidence: exactly 1 of 70 fixture artifacts moved** — `rtl-hebrew-visual-order` — with nodes, pages, geometry and the rest of the assurance block identical and `profile_sha256` unchanged at `sha256:850e4fa3…`. Counted at document level over the runs already built, so no counter is threaded through the page struct. **Since decision #54 (2026-10-08)** a right-to-left line is read right to left beside its drawn text (`right-to-left-lines-v1`), and the declaration counts only the runs that rule leaves unread.
- **A committed fixture for the `<mc:AlternateContent>` path.** Neither `docx.rs` nor `pptx.rs`
  has one: both readers' branch rule is held by unit tests on inline XML, and no document in any
  corpus here carries the element, so the mutation suite and the digest lists never reach it.
- ~~**A committed fixture carrying a non-BMP scalar or a combining mark.**~~ — **done 2026-09-23**:
  `scalar-units-non-bmp`, three CIDs under `/Identity-H`. CID 1 maps to U+1D11E, written in the
  `/ToUnicode` destination as the surrogate pair `<D834DD1E>` because a destination is UTF-16BE;
  CIDs 2 and 3 map to `e` and COMBINING ACUTE ACCENT. **Its one run is 3 scalars, 4 UTF-16 units
  and 7 UTF-8 bytes** — three different numbers, so `scalar_code_mismatch` discriminates: a reader
  counting units or bytes sets it here and one counting scalars does not. The combining sequence is
  canonically equivalent to the single scalar U+00E9, so an NFC-applying reader turns three scalars
  into two. It now reaches **both** places §5 said it could not: the mutation suite damages it six
  ways (one survivor, `junk-after-eof`, the mutant every engine fixture survives) and
  `geometry_digest`'s `PINNED` carries its box digest.
- ~~**The doc fixes in §7.**~~ — **nothing to do, checked 2026-09-23.** All three rows there say
  *"stands"* or *"left as written"*: they are dated records, corrected elsewhere rather than
  edited in place. This bullet asked for work §7 itself refuses.

## 6. Known defects — recorded, not fixed

| Defect | Where it is recorded |
| --- | --- |
| An ordinal with **no** following clause on an untagged page projects as a heading, `# 12 th`. Seen on one hand-built two-run reproduction and nowhere in 6,627 public or 201 private documents, so it may be an artefact of a page holding nothing else rather than a defect a reader meets. Recorded because it was seen, and uncounted because it was not measured | `docs/measurements/raised-marks/185-2026-12-02.md` |
| The **linux:x64** build is unmeasured for raised-mark grouping. Decision #185's measurements are all darwin/arm64, as are the integration track's. The grouping path is `i64` throughout — `sequence_join`, `same_line`, `pitch_reference`, `ink_reach` and `on_one_baseline` hold no floating point — so a grouping decision cannot differ by platform by construction, and this row records an unrun check rather than a suspected defect. Closing it needs one run of the pinned linux:x64 build against the four reproductions | `docs/measurements/raised-marks/185-2026-12-02.md` |
| A tagged list whose item text sits under a role **outside** decision #184's wrapper set reads as a paragraph. **Censused and half-closed 2026-12-05** ([list-roles/202](measurements/list-roles/202-2026-12-05.md)): over 4,970 distinct public documents the role that stops the walk is `/Link` on 969 runs in 9 documents, `/L` on 265 in 4 and `/Sect` on 26 in 1 — and **`/Div`, which this row called "the obvious absentee", on none at all**. `/Link` was added by decision #202. `/Div` stays out on the count, not on taste, and the new test pins it there along with `/TD`, `/Figure` and `/Sect`. **Still open**: `/L` and `/Sect` were refused on what they declare rather than on an A/B of admitting them — an inner `/L` is a sub-list whose own items are the items, and `/Sect` states structure of its own — so either wants its own measurement if it is revisited | `markdown.rs::list_role` |
| **A label split across runs opens a list item per fragment.** `list_role_at` reads a label's text across runs (decision #128, for a producer that draws `ii.` as `i`, `i`, `.`), but `ListRole::continues` rejects any label run, so the second fragment opens a new item: a `12.` drawn as `1` and `2.` before body text writes `- 1` then `- 2. Body`. **Older than decision #202 and not caused by it** — the identical shape with no `/Link` on the path writes the same thing, which `a_split_label_opens_an_item_per_fragment_with_or_without_a_link` asserts by comparing the two rather than by restating the output. #202 widens which documents reach it, by admitting `/Lbl/Link`. Raised by CodeRabbit's review of PR 84; no document in any corpus here is known to have the shape, so it is recorded uncounted | `markdown.rs::list_role_at`, `ListRole::continues` |
| **A list item is keyed by its block element, not by its `/LI` ancestor**, so a producer that splits one item across elements gets one bullet per element. Decision #202 made this visible rather than causing it: on `text_simple__recommend` the sentence (`LBody/P`, object 56) and its hyperlink's two halves (`LBody/Link/P`, objects 59 and 60) are one item in the document and three bullets in the Markdown, and that is the one ParseBench rule #202 cost. Joining them is decision #128's rule — "two bodies the file numbers are two items" — read the other way, and needs the `/LI` object identity, which the role path does not carry. **Censused 2026-12-05 and left unbuilt on the owner's word.** Counting only bullets that open with punctuation that cannot begin an item (`,.;:)]}`), the defect is **7 of 1,287 bullets in 6 documents** over 4,970 distinct public documents, down from 11 in 7 before decision #202 — which removed most of what was measurable, `case-0014` going 4 to 0. That 7 is a **floor, not an estimate**: a first pass that also counted bullets opening with a lowercase letter read 247, and had at least three systematic false-positive classes — `o ` as a kept bullet glyph, lettered items (`a.`, `b.`), and items that are URLs. **A true count is not obtainable from the artifact**: the representation carries `block_element` and role *names*, so one `/LI` split across elements cannot be told from several real ones; counting properly needs `/LI` identity on the wire, which is its own decision. Reopens if a document set makes the split common, or if `/LI` identity arrives for another reason | `markdown.rs::list_role`, decision #128 |
| `advance` on a CTM- or `/Rotate`-turned page is measured before the rotation, so it disagrees with the box and with the contract's "after page rotation" — **fixed 2026-10-11 (decision #61) where the travel runs forward along the declared x**; still open for travel off that axis or backward along it | `PdfLocator::advance` rustdoc; doc 22 amendments |
| ~~Office markdown and html stamp the PDF default profile's `profile_sha256`, not the profile that produced the representation~~ — **fixed 2026-11-30 (decision #179)**, and the row understated it: the same CLI route stamped the non-OCR hash over a record sealed under `Profile::ocr_v0`, which §4 of the contract names as the case that must not happen. 32 of 336 artifact digests move, exactly the 16 office documents' `markdown` and `html` rows, and `--identity-blind` is identical on all 336 | `409102d` commit message; decision #179 |
| **`locate` still carries it.** `locate` stamps `Profile::default()`'s hash too, and [`26-LOCATE-SCOPE.md`](26-LOCATE-SCOPE.md) §8 justifies that *by analogy with* the Markdown artifact's — an analogy decision #179 has now falsified. Left alone because the reasoning is the owner's to revisit, not because it is right | `26-LOCATE-SCOPE.md` §8; decision #179 |
| A later string in the same text object as a run of no known advance — a font with no widths, or one under `/Identity-V`, which writes down the page (decision #80) — is reported where that run starts, with no new placement between them: the pen does not travel over codes of no known width | `font-widths-absent`'s detail for `/Identity-V`; doc 22's last update |
| ~~An ODT or ODP heading is on the wire as a heading and projects as a **paragraph**~~ — **fixed 2026-09-20**, see §5 | [`28-HEADINGS-SCOPE.md`](28-HEADINGS-SCOPE.md) §6.2, amended |
| On `nist-sp-800-53Ar5` page 47, 23 characters of a turned table header (`Assessor /`, `Assessment Team`) are absent from the extract | `docs/measurements/rotated-text/README.md` |
| A `FlateDecode` content stream whose Adler-32 check fails on a later read is cut short, and the artifact now **says so** without recovering it (decision #183): `lopdf`'s zlib reader drops the output of the read that fails and retries raw deflate only when no read before it returned bytes, so a stream failing its check on its first read comes back whole and one failing later comes back short. The reader keeps `lopdf`'s bytes — refusing would take away documents that read today — and declares `content-stream-check-failed-short` with the stream count and the bytes of decoded content that did not come back. **Still open, and this is what the declaration does not close:** the missing bytes are *recoverable*, because the deflate data reaches its end and inflates whole; the engine measures that length and then reports the shortfall rather than reading the stream itself. What those bytes held is also not knowable from the count — a content stream's bytes are operators, so a missing tail may be a paragraph, one ruling line, or nothing that draws. Recovering them is a reader change (inflate the stream here rather than take the backend's buffer), not a declaration, and nothing has measured what it would move. Measured reach: 0 documents in 11,994 PDFs across every corpus here; 23 hold a stream whose check fails and on none of them is it a page content stream large enough to lose bytes | `tagging.rs::deflate_reaches_its_end`, `limitations.rs::content_stream_check_failed_short` |
| Five gate documents cite one `(page, mcid)` pair from two structure elements; the reader keeps the last binding it walked | `measurements/auto-tagging/README.md` §1 |
| `docs/measurements/block-subdivision/structelem.py` drops every `/P` whose `/K` holds more than a bare integer (a paragraph with a link), so `probe3b.py`'s population is 314 of 407 paragraphs | `measurements/auto-tagging/README.md` §1 |
| ~~`page_heading_lines` keys a line by its `origin_y`, so on a page set in columns a heading is one line with the prose beside it: the line is neither all bold nor a label, and no heading clause reads it — `01030000000189`'s one heading scores MHS 0.0000 where the same style on `01030000000188` scores 0.9684~~ — **fixed 2026-12-03 (decision #187)**, which also answered the part of this row that reads as a refusal: the owner landed the falls on decision #184's precedent, after the ground-truth comparison had been run on every document that fell. 189 goes 0.0000 -> 0.9684 and MHS 0.714550 -> 0.725587 | [`measurements/headings/README.md`](measurements/headings/README.md), appendix 2026-11-27 |

## 7. Documents that say something no longer true

Repaired 2026-09-16/17: row 23's CLI count (dated correction), `16-D4-SCOPE.md` §9, the
`table-gate-v1.md` header (dated amendment), `RELEASING.md` (public repository, immutable
releases), `derivation-class.draft.json`, `04-ARCHITECTURE.md`'s font crate, the history documents'
"v1 is not done", the fixture counts, the block-subdivision rows of `02-ROADMAP.md` and doc 19;
and later on 2026-09-17 the roadmap's `/P` quotation, `extract_budget.rs`'s floor, CAPABILITY's
paragraph row, `make_fixtures.py`'s typed-absence comment, the 70‰ in `06-STEAL-REFUSE.md` and
the opendataloader-bench README, and, with the cross-OS jobs merged, the cross-architecture
README's runner sentence; and, with the owner's decisions recorded, the North Star's v2.2 intent
cell.

| Where | What is wrong |
| --- | --- |
| `00-NORTH-STAR.md` row 23, `16-D4-SCOPE.md` §7 (its earlier text), `19-BLOCK-SUBDIVISION-SCOPE.md` | Say `structure.rs` "already parses this exact shape". It read `/A` only for cell spans until S1 (docs/23 §4.1); the rows are dated records and stand, corrected by that section |
| `17-D1-SCOPE.md:86` | Quotes 70‰ as the macro; the band is re-stated at 69‰. A dated scope record, so it stands |
| `docs/history/03-V0-SCOPE.md:137` | "37 engine-authored CC0 fixtures" — a dated record, left as written |
