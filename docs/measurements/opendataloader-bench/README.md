# Running ethos-parser against `opendataloader-bench`

The adapter, scorer and census behind the numbers below, committed so they can be re-derived rather
than believed — the same correction [`../block-subdivision/`](../block-subdivision/) makes for its
own measurement, and the one [`17-D1-SCOPE.md`](../../17-D1-SCOPE.md) and
[`18-INTERNING-SCOPE.md`](../../18-INTERNING-SCOPE.md) still need.

## Published in the README

Since decision #108 (2026-11-01) the README's Benchmarks section ranks this engine on this corpus.
Its row comes from this directory's adapter and the harness's own evaluators; every other row is
copied from the harness's published `evaluation.json` files, never re-run here. Before #108, O26 in
[`06-STEAL-REFUSE.md`](../../06-STEAL-REFUSE.md) kept these numbers unpublished.

**Since decision #158 (2026-11-20) the adapter asks for `markdown --unstyled`.** NID compares the
Markdown's raw characters, and the ground truth writes no emphasis, so every `**` and `<u>` the
projection writes counted as a wrong character; the flag leaves the style's marks out and nothing
else. Measured over `b3030f8` with decision #159: NID 0.8912 -> 0.8988, overall 0.8288 -> 0.8351.

**Re-measured on `0ee4b4c` (2026-11-23)**, after decisions #160 to #168, with `score.py` and the
adapter as committed, the harness at `7af1d8f`: NID 0.8987, TEDS 0.6666, MHS 0.7058, and 0.8349
overall by the harness's own per-document mean. The 0.0002 below 0.8351 is decision #160's closed
hyphens, which the ground truth mostly keeps. This is the row `docs/BENCHMARKS.md` printed as 0.835.

**Re-measured on `caf1b7c` (2026-11-26)**, after decisions #169 to #175, on the build
[`../parsebench/README.md`](../parsebench/README.md) describes, with the harness's own evaluators at
`7af1d8f`, network denied, on `markdown --source --unstyled`; `bbb66e8`, scored the same way beside
it, reproduces 0.8349. NID 0.8987, TEDS 0.6666, MHS 0.7058 -> 0.7146, and 0.8349 -> 0.8373
overall; without `--unstyled` 0.8287 -> 0.8310, and with `--ocr` 0.8306 -> 0.8329. The headings
gain is decision #174's appendix numbers; no other decision moved this benchmark. This is the row
`docs/BENCHMARKS.md` printed as 0.837, 6th of 13, above edgeparse's 0.8370, until the run below.

**Re-measured on `74260d6` (2026-12-14)**, after decisions #203 and #204 — text drawn with no part
of it on its page is left out of the projections — on the `0.68.0-dev.1` release build of that
commit, the adapter as committed, the harness at `7af1d8f`, 200 documents. Run through the
**harness's own `src/run.py --engine ethos-parser --force`** rather than `score.py`, so the overall
is the figure its `evaluation.json` writes and not a mean computed here; that is also what makes the
other engines' rows comparable, since every one of them is that same file:

    ETHOS_PARSER_BIN=<repo>/target/release/ethos-parser \
      uv run src/run.py --engine ethos-parser --force     # from the harness's own root

**overall 0.847360, NID 0.906580, TEDS 0.666615, MHS 0.735727** — the figures decision #204 records,
reproduced to six decimals by a run that did not read them. Against the same harness's run of the
build before the branch (0.839276, 0.898684, 0.666615, 0.725806): **10 documents of 200 move and
none falls.** **These are deltas of the harness's per-document `overall`, where decision #203's row
quotes NID for the same five documents** — the two coincide on `…027` and `…030`, whose ground truth
holds no table and no heading, and part on the rest, so the figures there and here are the same run
read on two metrics and not a disagreement. Five move far — `…028` +0.4170, `…031` +0.3576, `…027`
+0.3479, `…030` +0.2447, `…029` +0.2430, the pages extracted from a wider original whose
neighbouring column the projection used to repeat — and five move a little: `…036` +0.0020, `…001`
+0.0019, `…004` +0.0010, `…003` and `…002` +0.0007. **TEDS is identical to every decimal**, which
is the rule working: it removes text, and it removes none from a table. This is the row
`docs/BENCHMARKS.md` prints as 0.847, 5th of 13.
**Determinism, checked here rather than assumed**: the 200 documents parsed a second time through
the same adapter are byte-identical to the run that was scored, all 200 files, so the figure above
comes from output that reproduces.

**The `--ocr` lane, in the same run:** overall 0.849274, NID 0.909231, TEDS 0.666615, MHS 0.737930.
**Exactly one document of 200 differs from the default lane** — `01030000000107`, the corpus's only
page carrying no drawn text, 0.2191 -> 0.6019 (NID 0.4381 -> 0.9682, MHS 0.0 -> 0.2357) — so
2026-12-03's finding about this lane reproduces on this commit, on the same document. That record
prints its NID as 0.9681, the truncation of the 0.96816 both runs produce; this one rounds. The
margin it adds to the mean is +0.001914, all of it that one page. Before this run the lane's row
had been measured only by a script outside this repository; `ETHOS_PARSER_BENCH_OCR=1`
in the adapter is that gap closed, and it changes nothing when unset.

**The units do not travel.** TEDS is a tree edit distance over an HTML DOM; `table-gate-v1.md`
reports macro cell-slot F1. A TEDS number from here **cannot** be placed beside 69‰ — the same
mistake six documents made about 0.489 until it was measured.

## Running it

```bash
git clone https://github.com/opendataloader-project/opendataloader-bench   # Git LFS, 200 PDFs
cd opendataloader-bench && uv sync                                          # its own venv
cargo build --release                                                       # in this repository

cp docs/measurements/opendataloader-bench/pdf_parser_ethos_parser.py <bench>/src/
# register in <bench>/src/engine_registry.py — and do NOT touch the existing `ethos` entry,
# which is the Ethos verifier CLI, a different tool:
#   ENGINES["ethos-parser"] = "0.58.0"
#   _ENGINE_MODULES["ethos-parser"] = "pdf_parser_ethos_parser"

ETHOS_BENCH=<bench> <bench>/.venv/bin/python docs/measurements/opendataloader-bench/score.py
ETHOS_PARSER_BIN=target/release/ethos-parser python3 docs/measurements/opendataloader-bench/census.py <bench>/pdfs
```

`score.py` imports the harness's three evaluators and this adapter directly, so it needs the
harness's virtualenv and not its registry; the registry entry is for the harness's own driver.
`ETHOS_PARSER_BIN` pins the binary for both scripts — without it the adapter takes
`target/release/ethos-parser` from this checkout, whatever version that build is. `score.py` prints
the band decision #18 asks for beside each macro, and every document whose ground truth holds a
table with its TEDS; `census.py` prints the limitation-code and groundability tables and needs only
the standard library. **`score.py` prints no overall**, by design — the overall is the harness's own
per-document mean, so a published overall comes from the harness's `run.py` and its
`evaluation.json`, not from here.

**`ETHOS_PARSER_BENCH_OCR=1` asks the adapter for `--ocr`**, for the lane `docs/BENCHMARKS.md`
publishes beside the default one. It needs `ethos-parser-ocr` beside the engine, where `--ocr` looks
for it — `cd ocr && cargo build --release` under that directory's own pinned 1.98.0, then copy the
binary next to `target/release/ethos-parser`. Unset, the adapter behaves exactly as before.

## What it measured at 0.58.0

Measured 2026-09-16 with the `aarch64-apple-darwin` release build of 0.58.0 — the binary inside
`ethos-parser-0.58.0-aarch64-apple-darwin.tar.gz`, sha256 `03b752ed…`, `--version` 0.58.0 — the
adapter and `score.py` as committed beside this file, and the harness at its commit `7af1d8f`. The
exact commands, run from this repository's root:

```bash
ETHOS_BENCH=<bench> ETHOS_PARSER_BIN=target/aarch64-apple-darwin/release/ethos-parser \
  <bench>/.venv/bin/python docs/measurements/opendataloader-bench/score.py
ETHOS_PARSER_BIN=target/aarch64-apple-darwin/release/ethos-parser \
  python3 docs/measurements/opendataloader-bench/census.py <bench>/pdfs
```

| metric | ethos-parser | what it means here |
| --- | --- | --- |
| **NID** reading order | **0.8697** | 200/200 documents, 0 empty predictions; band 0.0068..0.9973, median 0.9238 |
| **TEDS** table structure | **0.1704** | 42 documents hold a table in ground truth: 14 non-zero, **28 at zero**, 4 above 0.9 |
| **MHS** heading hierarchy | **0.0000** | 107 documents hold a heading in ground truth; 0 of 200 carry `/StructTreeRoot` |
| speed | 36 ms/document | one run on a machine that was not quiet — load average 1.9–3.5 on 12 cores, other sessions active — and no A/B, so it is not comparable to the 0.46.0 figure or to anything else |

### The bands, with the worst document named (decision #18)

**NID 0.0068..0.9973, median 0.9238.** Worst `01030000000141`: its page is one embedded image over
a 7-byte text layer — `classify` reports `sparse-text` and `embedded-images`, and `extract` finds
two text runs, `and` and `.org` — so the 2 374 characters of its ground truth are in the picture
and not in the file's text. Best `01030000000024`, a page of body text with no image and no table.

**Corrected 2026-09-18, on a closer look at that document** ([`reading-order-causes.md`](reading-order-causes.md)):
its text is **vector paths**, not a picture over a text layer. The page carries 130 657 path
operators against 7 bytes of text, and its one image covers 0.6% of the page rather than the whole
of it. The consequence for the number is the same — the characters are not in the file's text layer
— but the cause is drawn outlines, which no OCR lane would reach either, and the sentence above
named the wrong mechanism.

**TEDS 0.0000..0.9802, median 0.0000, 28 of 42 at exactly zero.** Best `01030000000053`. The worst
is a tie of 28, all named. Every document whose ground truth holds a table:

| TEDS | document |
| ---: | --- |
| 0.9802 | `01030000000053` |
| 0.9761 | `01030000000052` |
| 0.9552 | `01030000000082` |
| 0.9351 | `01030000000084` |
| 0.6040 | `01030000000081` |
| 0.5828 | `01030000000083` |
| 0.4389 | `01030000000046` |
| 0.4342 | `01030000000047` |
| 0.3496 | `01030000000045` |
| 0.2857 | `01030000000121` |
| 0.2318 | `01030000000051` |
| 0.1579 | `01030000000120` |
| 0.1458 | `01030000000188` |
| 0.0802 | `01030000000127` |
| 0.0000 | the other 28: `01030000000` followed by 064, 078, 088, 089, 090, 110, 116, 117, 119, 122, 128, 130, 132, 146, 147, 149, 150, 165, 166, 170, 178, 180, 182, 187, 189, 190, 197, 200 |

The 14 non-zero documents are exactly the 14 on which `extract` emits a table — one table each —
and every one of the 14 holds a table in ground truth: no document emits a table its ground truth
lacks. The 28 at zero emit no table, and score zero for that and not for a wrong grid. The shape
the 0.46.0 record described still holds — accepted grids score, refused pages score nothing — but
the accepted set is no longer only near-perfect: ten of the 14 sit between 0.08 and 0.60, and why
each of those differs from its ground truth was not examined here.

### What moved since 0.46.0, and the reason where one is recorded

| | 0.46.0 | 0.58.0 | reason, from the CHANGELOG |
| --- | ---: | ---: | --- |
| NID | 0.8490 | **0.8697** | block assembly on untagged input changed four times: 0.47.0 joins runs along one baseline, 0.53.0 widens the reach cap by one glyph, 0.54.0 stops a cursor-moved word gap breaking a block, 0.55.0 adds the leading-gap block cut. Every document here is untagged, so all four apply; which of them moved NID was not measured per release on this corpus |
| TEDS | 0.1038 | **0.1704** | 0.55.0's `ruled-rects-v3` → `-v6`, measured there on this corpus with `rule_ab.py`: documents emitting a table 5 → 14, every one holding a table in ground truth |
| TEDS non-zero / at zero | 5 / 37 | **14 / 28** | the same. The 0.46.0 record has no per-document list, so which of its five near-perfect documents are among today's four above 0.9 cannot be said from the record |
| MHS | 0.0000 | 0.0000 | L29 stood at 0.58.0, and 0 of 200 carry a structure tree; North Star decision #29 reversed L29 on 2026-09-17 |
| speed | ~26 ms, quiet | 36 ms, loaded | not compared — the 0.46.0 note on timing applies |

### Where the two big gaps actually are, measured 2026-09-18

Two documents beside this one, both re-derived from this corpus rather than reasoned from the
tables above:

- [`tables-why-zero.md`](tables-why-zero.md) — why 28 of the 42 table documents score TEDS 0, one
  cause per document: 12 a drawn grid built and refused (eleven of them one untraced *column*
  boundary), 11 an inferred grid past the 4 096-cell ceiling because the rule projects the whole
  page, 3 an inferred grid under the 1 200-centipoint gutter floor, and 2 whose table is a picture.
  **On 25 of the 28, ≥90% of the truth's cell text is in the prediction**: a grid was lost, not
  text. **Fabrication is 0** on two independent tests, including that none of the 400 emitted cells
  carries text its own `node_ids` do not account for.
- [`reading-order-causes.md`](reading-order-causes.md) — NID's 0.1303 shortfall split into
  population 0.0626, ordering 0.0465 and whitespace 0.0212, with the ordering cost traced to one
  cause: where the first vertical cut finds no gutter the page keeps content-stream order, and the
  **178 documents carrying no `region` hold 90.1% of it**.

### The limitation census at 0.58.0

`census.py` over all 200 documents: 200 artifacts, 14 emitting a table. Ten codes fire on every
artifact and are named rather than counted — `backend-xref-strict-20-byte`,
`form-xobject-text-not-descended`, `image-payload-not-embedded`, `low-contrast-not-detected`,
`markdown-table-spans-flattened`, `page-raster-not-emitted`, `predefined-cmaps-not-vendored`,
`reading-order-geometric-only`, `undrawn-table-edges-not-supplied` and, on this corpus only because
no document has a structure tree, `untagged-structure-tree-absent`. The document-scoped ones, beside
the 0.46.0 table above:

| code | 0.46.0 | 0.58.0 | |
| --- | ---: | ---: | --- |
| `untagged-structure-tree-absent` | 200 | 200 | why MHS is 0 |
| `unruled-table-candidate-refused` | 199 | 199 | |
| `geometry-absent-not-groundable` | 183 | 183 | **157** documents carry a text node with no ink box; on the other 26 the detail read `0 of N text node(s)` at 0.58.0, and the absent geometry is an image's or an annotation's (`not_applicable_to_kind`), which `non-text-nodes-not-projected` already declares. **Repaired 2026-09-18:** those 26 now carry a detail about the population they have, and only those 26 changed |
| `non-text-nodes-not-projected` | 125 | 125 | |
| `composite-font-codes-from-tounicode` | 50 | 50 | |
| `form-xobjects-not-descended` | 46 | 46 | |
| `ruled-table-candidate-refused` | 57 | **31** | 0.55.0, two causes it records: nine more documents emit a table (5 → 14), and since `-v5` a single-row or single-column grid is no candidate, so it is neither emitted nor refused. Which of the 26 fewer refusals fell to which was not measured here |
| `broken-font-encoding` | 25 | 25 | |
| `mcid-property-list-by-name` | not in that table | 11 | a marked-content property list supplied by name through `/Properties`, which this profile does not resolve |
| `off-page-text` | not in that table | 7 | runs whose origin is outside the page's visible box, a code older than 0.46.0 (the 0.42.1 entry already names it); six of the seven carry `measured_off_page` nodes, and on `01030000000199` the one such run is whitespace, typed `no_ink_to_measure` <!-- pre-#204, as the 3 047 below: `measured_off_page` then also named a box the page's edge merely cuts --> |
| `inline-images-not-emitted` | not in that table | 4 | `BI … ID … EI` images, counted and not emitted |
| `stroke-ruled-table-candidate-refused` | not in that table | 4 | the stroke-ruled rule refused a grid the page's ruling lines implied |
| `font-widths-absent` | 1 | **0** | 0.51.0 holds the standard-14 metrics and 0.52.0 the WinAnsi glyph names. Which document carried the code at 0.46.0 was not recorded, so this reason is read off the CHANGELOG, not measured |
| `symbolic-font-builtin-encoding-assumed` | did not exist | 0 | added at 0.48.0; fires on no document here |

Whether the four codes the 0.46.0 table does not list fired then is not in the record.

| text nodes with no measured ink box | 0.46.0 | 0.58.0 |
| --- | ---: | ---: |
| of 109 500 text nodes | 8 770 (8.0%) | **8 696 (7.9%)** |
| `no_ink_to_measure` | 5 592, "whitespace runs" | 5 519 — every one whitespace-only, counted this time rather than inferred from the name |
| `measured_off_page` | 3 047 | 3 047 | <!-- this run predates decision #204, which split the crossing case out as `measured_across_page_edge`; the 3 047 now divides between the two and has not been re-counted -->
| `not_reported_by_reader` — the only reason that is this reader's | 130 | 130 |

The 74 fewer are the 74 runs the 0.58.0 CHANGELOG counts on this corpus going `no_ink_to_measure`
→ measured under the turned-text fix: text turned by its text matrix advanced 0 or less and was
typed as drawing nothing. The 0.46.0 record's three reasons sum to 8 769 against its 8 770, so one
node's reason went unrecorded then; the three above sum to 8 696.

### What this run found

One thing, recorded and not judged: `geometry-absent-not-groundable` fires on 26 documents whose
every text node has a box. The trigger is any absent geometry entry, an image's or an annotation's
included, while the detail counts text nodes and reads `0 of N` — a limitation declaring an
omission of zero nodes. Not fixed here. The census's 183 is the code's count; 157 is the count of
documents the limitation is about.

**Fixed 2026-09-18**, after this run: where no text node is missing a box, the declaration states
the by-kind population instead — "N node(s) … carry no ink box because their KIND has none" — and
the text sentence with its three zero reasons is gone. Measured over 311 documents: 34 extract
artifacts moved, the 26 here and 8 engine fixtures carrying an annotation, a form field or an
image, each about 1 064 bytes shorter, and nothing else moved.

## What it measured at 0.46.0

| metric | ethos-parser | what it means here |
| --- | --- | --- |
| **NID** reading order | **0.8490** | 200/200 documents, 0 empty predictions |
| **TEDS** table structure | **0.1038** | 5 of 42 at 0.945–0.980, **37 at zero** |
| **MHS** heading hierarchy | **0.0000** | 0 of 200 documents carry `/StructTreeRoot` |
| speed | **~26 ms/document** | third fastest of fifteen engines measured |

NID was 0.8471 at 0.44.0 and 0.45.0. Timing is quoted loosely on purpose: a run taken while this
machine was loaded reported 34 ms, and an alternating A/B of the two builds over the 25 largest
documents put 0.46.0 within ~2% of 0.45.0. **Quote a speed only from a quiet machine, or A/B it.**

### The corpus is also a limitation census, and that is where the defects are

`extract` over all 200 documents, counting which limitation codes fire on how many, is the most
useful single thing this corpus produces — more useful than any of the three scores, because a
score says *how well* and the census says *where*. At 0.46.0 the document-scoped ones read:

| code | documents | |
| --- | --- | --- |
| `untagged-structure-tree-absent` | 200 (100%) | why MHS is 0, and L29 says it stays 0 |
| `unruled-table-candidate-refused` | 199 | |
| `geometry-absent-not-groundable` | **183** | 8 770 of 109 500 text nodes cannot be quoted — but only **130** for a reason that is this reader's: 5 592 are whitespace runs and 3 047 are drawn off their own page <!-- the same pre-#204 3 047: since #204 that count divides between `measured_off_page` and `measured_across_page_edge`, and "off their own page" is true of only the first --> |
| `non-text-nodes-not-projected` | 125 | |
| `ruled-table-candidate-refused` | 57 | the TEDS zeros |
| `composite-font-codes-from-tounicode` | 50 | |
| `form-xobjects-not-descended` | 46 | new at 0.45.0 |
| `broken-font-encoding` | 25 | |
| `font-widths-absent` | **1** | **51 before 0.46.0**, and 50 of those were wrong |

**That census is what found the composite-font defect.** `font-widths-absent` at 51 documents
looked like an honest declaration until the files were checked: 50 of 50 had `/W` or `/DW` and the
reader was looking for `/Widths`, which §9.7.4.3 never puts on a `/Type0`. Ungroundable text nodes
fell 14 683 → 8 770 when that was repaired. See CHANGELOG "0.46.0".

### Two of the three are capped by decisions, not by effort

**MHS cannot move.** Headings come from the tag tree or nowhere
([`markdown.rs`](../../../crates/ethos-parser-core/src/markdown.rs): *"A heading is a heading
because the structure tree said so"*), and no document in this corpus has one. Scoring would mean
inferring headings from font size — checklist **L29**, refused permanently. The number is the price
of that refusal, stated.

**Reversed 2026-09-17** by North Star decision #29: a heading may be inferred from font size or
font name where a document declares no structure, as `Computed`. The 0.0000 above stands as
measured at 0.58.0 until the rule ships and MHS is re-measured.

**TEDS is the honest band, on somebody else's corpus.** 5 of 42 near-perfect, 37 at zero: where the
producer draws rules the detector is essentially exact, where they do not it emits nothing. That is
[`table-gate-v1.md`](../../table-gate-v1.md)'s bimodality reproduced on documents this repository
does not own — which is the strongest single result here, and it is a *shape*, not a score.
Decision #18 parked the geometric chase, and v2-S20 spent the one concrete lead it offered.

**NID is the one that was work**, and it was a projection defect rather than a reading-order one.

## What running it found, which is the point

Two real defects, neither visible from inside this repository:

1. **Six documents produced no artifact at all** — a measured box outside its own page, refused by
   `seal` on the stated grounds that the transform must be wrong. It was not: the content stream
   drew the text off-canvas. Fixed at 0.42.1, `GeometryAbsence::MeasuredOffPage`. NID 0.7925 →
   0.8109 from that alone.
2. **Every text run was its own block** — 68 112 blocks averaging two characters on
   `nist-sp-800-207`. Fixed at 0.44.0. NID 0.8109 → **0.8471**.
3. **Form XObjects were drawn and counted nowhere** — 46 of 200 documents draw one. Fixed at
   0.45.0. No score moved; the artifact stopped being silent, which is the point.
4. **Every composite font's widths were read from the wrong key** — 50 of 50 documents and 72 of
   72 fonts declared width-absent while the file supplied `/W` or `/DW`. Fixed at 0.46.0.
   Ungroundable text nodes 14 683 → **8 770**; NID 0.8471 → **0.8490** as a side effect.

Three of the four were invisible from inside this repository, and the fourth — the composite-font
one — was invisible to 1 294 tests, because neither owned corpus contained a single CIDFont.

**Use it as a bug-finder, not a scoreboard.** Both defects were found by running someone else's
corpus through this engine and reading what came out; neither was visible in the gate corpus,
because the gate corpus is well-tagged US federal publishing and
[`table-gate-v1.md`](../../table-gate-v1.md) §4 already says a score on it is a score on that.

## A trap this adapter fell into, recorded so it is not repeated

Before 0.44.0 the adapter rebuilt lines itself from `origin_y`/`origin_x`, to work around the
one-block-per-run projection. It lifted NID and **destroyed every table**:

| | NID | TEDS |
| --- | --- | --- |
| adapter joining lines by baseline | 0.8440 | **0.0000** |
| projection verbatim, 0.44.0 | **0.8471** | **0.1038** |

Joining by baseline flattens a GFM table's rows into ordinary lines — 50–65 pipes become none. The
engine now assembles blocks from the document's own marked-content sequences, which the adapter
could not see, and keeps the tables. **The joining variant is deleted rather than kept behind a
flag**: an adapter that second-guesses the projection measures the adapter.

---

## Appendix, 2026-09-18 — MHS after decision #29's heading rule

**The 0.0000 above stood "until the rule ships and MHS is re-measured", and this is the
re-measurement**, with `type-size-v2` — the heading rule as repaired after its false-positive
measurement (`docs/measurements/headings/README.md` §5) — built from the tree at decision #29's S4,
not pushed. Same harness, same evaluators, same 200 documents; `score.py` now bands MHS as it bands
NID and TEDS, and the sentence it printed about MHS being 0 by construction is deleted, because
decision #29 falsified it. The "before" column is the build just before the rule (`fd845b0`), run
through the same harness in the same session, and it reproduces 0.58.0's published NID (0.8697) and
MHS (0.0000) exactly.

| metric | before the rule (`fd845b0`) | `type-size-v2` | documents moved |
| --- | ---: | ---: | --- |
| **MHS** heading hierarchy | 0.0000 | **0.3321** (n = 107) | **57 up, 0 down** |
| NID reading order | 0.8697 | 0.8694 (n = 200) | 40 up, 27 down |
| TEDS table structure | 0.1704 | 0.1704 (n = 42) | none |

**MHS, as a band:** **0.0000..0.9986, median 0.1490, worst `01030000000001` (0.0000, first by name
of the 50 there), best `01030000000179` (0.9986)**, and non-zero on 57 of the 107 documents whose
ground truth holds a heading. No document's MHS fell: every one scored 0.0000 before the rule, and
57 rose. **MHS scores no level**: `src/evaluator_heading_level.py` flattens every heading to one
tag, and the ground truth's 193 headings are all level one — so the band measures which lines are
headings and the text between them, and nothing about hierarchy, whatever the metric's name says.

**NID moved, and not because reading order did.** 67 documents' Markdown changed, and every one of
the 67 is identical to its earlier Markdown once the `# ` markers and whitespace are removed — the
runs, their order and their text are unchanged. NID compares text, and a heading's `# ` and the
block break around it are text to it: 40 documents score higher and 27 lower, the largest drop
`01030000000163` 0.7080 → 0.6880, where single large letters drawn as a display word each became a
heading — the decorative-glyph error `docs/measurements/headings/README.md` §5 names. Net −0.0003.

Per-document readings, both builds: [`../headings/bench-mhs-nid.json`](../headings/bench-mhs-nid.json).
