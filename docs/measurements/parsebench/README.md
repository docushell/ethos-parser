# ParseBench — run locally as an instrument

**Measured 2026-10-03.** ParseBench (`run-llama/ParseBench` at `afb36bd`, dataset
`llamaindex/ParseBench` at revision `2805a1d`, both Apache-2.0) scores a parser's Markdown on five
dimensions over 2,078 pages: tables, charts, content faithfulness, semantic formatting and visual
grounding. Re-scored 2026-11-01 at `1f5b37a`, the dataset unchanged: overall **50.67**. Re-scored
2026-11-19 at `d7efdbc` on `0f6c8a3`: overall **52.14**; on `31e4f4d` (2026-11-22): **52.15**; on
`0ee4b4c` (2026-11-23): **52.18**. On `caf1b7c` (2026-11-26), scored at the board's 2.1.0
(`c61ff10`): **52.33** (below, with ParseBench-2).

**Its latest numbers are this engine's row in the README's Benchmarks section** (decision #108).
It was also run to find defects, and it found them: every engine change it led to is in
`CHANGELOG.md` under "ParseBench, run as a diagnostic" and "Form XObjects are read as page
content". The README's other rows are copied from ParseBench's own `leaderboard.csv`, never re-run
here.

## How to run it

```bash
git clone https://github.com/run-llama/ParseBench ~/ethos-external-benchmarks/ParseBench
cd ~/ethos-external-benchmarks/ParseBench && git checkout d7efdbc && uv sync
cp <this checkout>/docs/measurements/parsebench/ethos_bench.py .
uv run parse-bench download
ETHOS_PARSER_BIN=<this checkout>/target/release/ethos-parser uv run python ethos_bench.py run ethos_markdown
```

`--group text_content` (or `table`, `chart`, `layout`, `text_formatting`) runs one dimension;
`--test` runs fifteen pages. A full run takes about eight minutes, two thirds of it scoring. With
`ETHOS_BENCH_LEDGER=<dir>`, an example whose output is byte-identical to one scored before takes the
stored score, and a run that changes a few pages scores in under a minute (decision #121, below).
With `ETHOS_BENCH_ASSIST=<answers.json>`, a model's reading of each page is put into the Markdown it
scores, and the results are "ethos-parser + assist", not the engine's (decision #123, below).

## What the adapter does

[`ethos_bench.py`](ethos_bench.py) registers through `parse_bench.extensions`, so the benchmark's
tree is unmodified.

- **Text.** It runs `extract`, then `markdown` on the representation. A refusal is a
  `ProviderPermanentError` and scores zero, as the benchmark intends.
- **Tables.** The table scorer reads only HTML `<table>` blocks, so pipe tables are converted with
  the benchmark's own LiteParse helper, as every local provider there does.
- **Visual grounding.** It reports the engine's own units with their boxes: each `layout_unit`
  (decision #38) — the `ground` elements whose runs share one, boxed by their union — or each
  `ground` element where a run carries none; each table; and each image. Labels come only from what
  the record states: a tagged role path, an `inferred_heading` run, a detected table, a drawn image,
  and `Text` otherwise. The benchmark's LiteParse layout adapter and label mapper are reused under
  the key `ethos`. An image file, which `ground` refuses because Ethos's `ethos.grounding.v1` admits
  no image media type, takes its runs' boxes and layout units from `extract` instead (decision #124).
- **A table is one item.** A `ground` element whose runs a reported table holds is not reported
  again. Until 2026-10-04 it was, so every table found was counted twice — once as the table, once
  as its cells' lines — and a page held 131.6 items on average against 33.0 in ground truth. Fixed,
  it holds 53.9, text F1 goes 0.3168 -> 0.3400, and the headline element rule pass rate does not
  move (0.4034 either way).

**Measured and not used: the engine's blocks as layout units.** Grouping runs by
`TextRunAttributes::block` scored lower than one baseline's ink (element pass rate 0.174 against
0.220). A block often holds several paragraphs and a heading, so attribution fails. The ground
truth is paragraphs, and the engine makes no paragraph on an untagged page.

## Layout units, measured before the rule was written (2026-10-04)

Visual grounding scores a ground-truth element only where one predicted item covers it, and the
ground truth is paragraphs; a line item covers one line of one. So the rule was first measured as a
merge of the adapter's line items in a copy of a finished run — `ground` elements merged while the
next sits no more than a fraction of its own height below the merged box and overlaps it across —
and then written into the engine as `line-units-v1` with the best variant's clauses:

| merge | `layout_element_rule_pass_rate` |
| --- | ---: |
| none — one item per `ground` element | 0.2264 |
| gap ≤ 0.8 line, list marker opens an item | 0.3947 |
| gap ≤ 1.2 line | 0.3718 |
| gap ≤ 0.3 line | 0.3933 |
| gap ≤ 0.8 line, no list-marker clause | 0.3877 |
| gap ≤ 0.5 line | 0.4061 |
| gap ≤ 0.5 line, overlap ≥ 0.3 instead of 0.5 | 0.4066 |
| **gap ≤ 0.5 line, heading lines of one level merged** | **0.4114** |

The merge in the adapter was a measurement only. The adapter groups by the engine's
`layout_unit` and makes no unit of its own. Written into
the engine, `line-units-v1` scores **0.4028** — a little under the best merge, since its line is the
heading rule's (one band, one baseline) rather than the `ground` element, and a table's runs join
no unit.

## The engine's numbers

At `05f0d17`, all 2,078 pages:

| Dimension | Score | Metric |
| --- | ---: | --- |
| Content faithfulness | 0.6624 | `content_faithfulness`, 506 text pages |
| Semantic formatting | 0.0970 | `semantic_formatting`, 476 pages |
| Tables | 0.0212 | `grits_trm_composite`, 503 pages |
| Charts | 0.0000 | `rule_pass_rate`, 568 pages: data points are drawn, not written |
| Visual grounding | 0.2200 | `layout_element_rule_pass_rate`, 500 pages |

61 pages are refused: 42 of them are images (`.jpg` and `.png`, no PDF to read); the rest are named
in each run's `_errors.json`. At `0.63.0` content faithfulness was 0.2346, and 256 of the 326
refusals then were one defect (`7cd02b8`).

### After decision #38 (2026-10-04)

With bold and italic, `type-size-v4` headings, `whitespace-tracks-v2` tables and layout units
(heading units joined in Markdown), all 2,078 pages:

| Dimension | Score | At `05f0d17` |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6624 |
| Semantic formatting | 0.3623 | 0.0970 |
| Tables | 0.2375 | 0.0212 |
| Charts | 0.0020 | 0.0000 |
| Visual grounding | 0.4034 | 0.2200 |

Each step's measurement, and what was refused on the way, is in `CHANGELOG.md` under decision #38,
`docs/31-TABLE-TRACKS-SCOPE.md` and `../headings/README.md` §9–§10.

### After `ruled-rects-v7` and `whitespace-tracks-v3` (2026-10-04)

A ruled grid drawn in lines gets its cells, and the tracks rule reads a financial statement's columns
and a table written down its columns (`docs/31-TABLE-TRACKS-SCOPE.md` §7); the adapter reports a
table once. All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.3623 | 0.3623 |
| Tables | 0.3224 | 0.2375 |
| Charts | 0.0031 | 0.0020 |
| Visual grounding | 0.4042 | 0.4034 |

No content or formatting page moved; visual grounding moved on fourteen pages, four up.

### After decision #40 (2026-10-04)

Superscripts and subscripts written `<sup>` and `<sub>`. All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6613 | 0.6633 |
| Semantic formatting | 0.4060 | 0.3623 |
| Tables | 0.3224 | 0.3224 |
| Charts | 0.0031 | 0.0031 |
| Visual grounding | 0.4042 | 0.4042 |

219 of 317 superscript checks pass. Content falls because the benchmark's content scorer deletes
`<sup>` text where its ground truth keeps the same marks inline; the owner took that trade.

### After `whitespace-tracks-v4` (2026-10-04)

The tracks rule runs again inside each of a page's columns where one is prose. All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6613 | 0.6613 |
| Semantic formatting | 0.4060 | 0.4060 |
| Tables | 0.3319 | 0.3224 |
| Charts | 0.0031 | 0.0031 |
| Visual grounding | 0.4045 | 0.4042 |

### After decision #41 (2026-10-04)

A line a page sets apart at its top or bottom edge carries `furniture` (`margin-bands-v1`), and the
adapter labels its item `Page-header` or `Page-footer`. All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4061 | 0.4061 |
| Tables | 0.3319 | 0.3319 |
| Charts | 0.0031 | 0.0031 |
| Visual grounding | 0.4490 | 0.4045 |

The ground truth labels 902 of the 14,986 visual-grounding elements `Page-header` or
`Page-footer`; before the rule every one the engine found was labelled `Text`. Visual grounding
is the mean over 500 pages, and the 46 the engine produces no output for — 42 images and four
refused PDFs — count as zero: ParseBench's runner zero-pads a page with no output and skips only a
page whose output holds no layout data.

The rule was first measured as a relabelling of the adapter's items in a copy of the adapter —
bands of items split wherever the gap is a given share of the page's median span height — and then
written into the engine with the best variant's clauses:

| variant | `layout_element_rule_pass_rate` |
| --- | ---: |
| none | 0.4045 |
| margin 12%, gap 0.6 line, no line taller than 1.15 body lines, images block | 0.4329 |
| the same, margin 8% / 10% / 15% | 0.4323 / 0.4337 / 0.4320 |
| the same, gap 0.4 / 1.0 line | 0.4331 / 0.4324 |
| the same, at most 2 / 3 lines in the band | 0.4205 / 0.4236 |
| the same, no line taller than the body line | 0.4259 |
| the same, no line taller than 1.5 body lines | 0.4394 |
| the same, no size clause | 0.4415 |
| margin 10%, gap 0.5 line, no size clause, images block | 0.4444 |
| the same, margin 8% / 12% | 0.4434 / 0.4419 |
| the same, the band at most 60 / 100 / 160 / 250 characters | 0.4305 / 0.4365 / 0.4407 / 0.4443 |
| margin 10%, gap 0.5 line, no size clause, images in the band allowed | 0.4457 |
| **margin 10%, gap 0.5 line, no size clause, images not counted at all** | **0.4491** |
| that, and tables not counted either | 0.4480 |
| that, and an `/Artifact` run inside the outer 15% is furniture | 0.4497 |

Written into the engine, `margin-bands-v1` scores **0.4490**. The `/Artifact` clause was left
out for +0.0006.

**Measured and not used: furniture out of the Markdown body.** ParseBench reads a page's header
and footer from structured fields where a provider fills them, and its content ground truth
mostly leaves furniture out of the body — 53 of its 585 header and footer strings are mostly in
their page's bag of words. Moving every Markdown block whose runs are all furniture into those
fields still cost content faithfulness 0.6627 -> 0.6465, so the Markdown keeps its furniture, as
the engine's rule is anyway.

### After `line-units-v2` (2026-10-04)

The ground truth's elements are paragraphs, list items and the separate pieces of a key-value line;
a unit that covers several of them matches none, and 1,831 of the `Text` elements visual grounding
failed under `line-units-v1` had a predicted item covering them that was more than five times
their size. The cut was first measured as a split of the adapter's items in a copy of the adapter
— each run of consecutive `ground` elements sharing a unit cut before an element when the element
before it ends short of the run's widest one — and then written into the engine:

| split (adapter) | `layout_element_rule_pass_rate` |
| --- | ---: |
| none | 0.4490 |
| ending 2 / 4 / 6 / 8 line heights short | 0.4416 / 0.4664 / 0.4676 / 0.4697 |
| **ending 10 line heights short** | **0.4711** |
| ending 12 / 16 / 24 line heights short | 0.4698 / 0.4636 / 0.4589 |
| ending 10% / 20% / 30% / 40% / 50% of the width short | 0.4309 / 0.4572 / 0.4637 / 0.4679 / 0.4680 |
| a line indented a line height opening one, alone / with the 4-height cut | 0.4507 / 0.4628 |
| 10 line heights, body units only | 0.4662 |
| 10 line heights, cuts between lines only | 0.4603 |
| 10 line heights, cuts between pieces of one line only | 0.4669 |
| every piece of a line its own unit | 0.4554 |

In the engine a line's pieces are its runs cut at a gap wider than the line's height, the stand-in
for the adapter's `ground` elements, and the cut reads the pieces of one unit that follow each
other in reading order — a unit whose lines cross a page's undivided columns is cut per column, as
the adapter's grouping was. A piece gap of one line height scored 0.4676, above a half (0.4607),
seven tenths (0.4656), one and a half (0.4652) and two (0.4639). Reading the unit's widest piece
over the whole page instead of per stretch scored 0.4469: on a three-column page the cut never
divided into regions, every line of the first column read as ending short of the third column's
edge.

All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4063 | 0.4061 |
| Tables | 0.3319 | 0.3319 |
| Charts | 0.0031 | 0.0031 |
| Visual grounding | 0.4676 | 0.4490 |

### After `whitespace-tracks-v5` (2026-10-04)

A header set on several lines above a table's first row is read as its first row, and a cell ends
at its last inked character (`docs/31-TABLE-TRACKS-SCOPE.md` §11). The table-record half of the
table score matches records by their header, and was zero on 26 pages the other parser scored
above 0.3, most for a header the table had left out. All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4063 | 0.4063 |
| Tables | 0.3533 | 0.3319 |
| Charts | 0.0031 | 0.0031 |
| Visual grounding | 0.4677 | 0.4676 |

### After `whitespace-tracks-v6` (2026-10-04)

A row with cells missing stays a row at the table's pitch, and a first column of bullets is a list
at any width (`docs/31-TABLE-TRACKS-SCOPE.md` §12). All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4063 | 0.4063 |
| Tables | 0.3667 | 0.3533 |
| Charts | 0.0024 | 0.0031 |
| Visual grounding | 0.4680 | 0.4677 |

Charts fall on one page, a table whose region labels wrap onto a second line beside its 2022 rows.

### After decision #42 (2026-10-04)

`bar-labels-v1` reads a bar chart's printed labels back as its table
([`32-CHART-LABELS-SCOPE.md`](../../32-CHART-LABELS-SCOPE.md)). All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4063 | 0.4063 |
| Tables | 0.3667 | 0.3667 |
| Charts | 0.0942 | 0.0024 |
| Visual grounding | 0.4680 | 0.4680 |

Chart tables on 91 of 566 chart pages; 330 of their cells agree with the ground truth, and the 5 that
do not are two errors in it — a value the chart prints as 3.6 named 4.5, a rule that omits which of
two panels it means — and three rules about another chart on the same page. No chart table on any
table, text or layout page but the charts among them.

### After `ruled-rects-v8` (2026-10-04)

Where a page's rectangles as one lattice are refused, each group of them that touch is a candidate
of its own ([`31-TABLE-TRACKS-SCOPE.md`](../../31-TABLE-TRACKS-SCOPE.md) §13). All 2,078 pages:

| Dimension | Score | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6627 | 0.6627 |
| Semantic formatting | 0.4063 | 0.4063 |
| Tables | 0.4092 | 0.3667 |
| Charts | 0.0977 | 0.0942 |
| Visual grounding | 0.4687 | 0.4680 |

46 table pages rise and none falls.

### After decision #43 (2026-10-05)

`declared-font-codes-v3` reads a code the declared map leaves unmapped through what the font itself
states; `Q` restores the text state; `ruled-rects-v9` narrows `-v8`'s unruled-rows clause
([`33-UNMAPPED-CODES-SCOPE.md`](../../33-UNMAPPED-CODES-SCOPE.md)).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6627 |
| Semantic formatting | 0.4080 | 0.4063 |
| Tables | 0.4148 | 0.4092 |
| Charts | 0.0984 | 0.0977 |
| Visual grounding | 0.4695 | 0.4687 |

Omitted runs across the 2,037 documents: 21,600 on 217 -> 10,895 on 143, and one table page refused
whole before is read (GriTS 0 -> 0.1302). Table pages: 10 rise, 2 fall.
Content pages: 22 rise, 11 fall, the largest the Farsi (-0.096) and Hindi (-0.059) pages, whose
characters are now read and are in drawing order, which for those scripts is not reading order.

### After `ruled-rects-v10` (2026-10-05)

A group's grid whose interior lines stop at merged cells is read with them merged, and from here the
adapter takes a table holding a merged cell from the engine's HTML projection, where GFM flattened
the merge ([`31-TABLE-TRACKS-SCOPE.md`](../../31-TABLE-TRACKS-SCOPE.md), the `-v10` paragraph).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4080 | 0.4080 |
| Tables | 0.4502 | 0.4148 |
| Charts | 0.0984 | 0.0984 |
| Visual grounding | 0.4698 | 0.4695 |

Tables 0.4410 with the adapter unchanged; the adapter alone moves the `-v9` engine to 0.4160. 44
table pages rise and 8 fall; no page falls on any other dimension.

### After `ruled-rects-v11` (2026-10-05)

Within one group's rectangles, a rectangle painted twice is read once. Tables 0.4502 -> 0.4578, five
pages up and none down; content 0.6633, formatting 0.4080, charts 0.0984 and visual grounding
0.4698 unchanged. Overall 41.95.

### After `ruled-rects-v12` (2026-10-05)

On a document that declares no author structure, a group's grid leaves out a fill painted over
paint of its own colour and a rule neither of whose ends meets another rectangle.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4080 | 0.4080 |
| Tables | 0.4833 | 0.4578 |
| Charts | 0.1002 | 0.0984 |
| Visual grounding | 0.4707 | 0.4698 |

18 table pages rise and 1 falls (`SERFF_CA` p2069, 1.0 -> 0.94); no page falls on any other
dimension. Overall 42.51.

### After decision #44 (2026-10-05)

`declared-font-codes-v4`: a `/ToUnicode` entry that names no character leaves its codes unmapped
instead of refusing the map. Four refused pages read; charts 0.1002 -> 0.1019, visual grounding
0.4707 -> 0.4708, every other dimension unchanged and no page falling. Overall 42.55.

### After decision #46 (2026-10-05)

`figure-regions-v1` (`docs/34-FIGURE-REGIONS-SCOPE.md`): the paths a page paints, clustered where
they come within 3 points, are figure regions, and the adapter labels each one `Picture`.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4080 | 0.4080 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.4824 | 0.4708 |

73 grounding pages rise and 3 fall, each by at most 0.036: a running head drawn as a band of tabs,
which the ground truth boxes as the page header and a region now covers. No page moves on any other
dimension. Overall 42.78.

### After `line-units-v3` (2026-10-05)

After decision #46, 1,274 of the `Text` elements visual grounding failed still had a predicted item
more than half as tall again as they were: a contents list, a column of labels, a list set without
markers, whose lines end short of their unit's widest by a word or two — too little for `-v2`'s ten
line heights. The cut was measured first as a split of the adapter's items, where a line opens a new
item when its first word, with its space, would have fit some number of times over between where the
line above ends and the item's right edge:

| first word must fit | `layout_element_rule_pass_rate` |
| --- | ---: |
| not cut (`-v2`) | 0.4708 |
| once / **twice** / three / four / six times over | 0.4748 / **0.4822** / 0.4798 / 0.4780 / 0.4743 |

In the engine, cutting every unit scored 0.4816 but parted two-line headings, which the projections
join: formatting 0.4080 -> 0.4072 on three pages. Cutting body text only scored 0.4817 with content
and formatting unchanged on every page, and is what ships.

**Measured and not used: the same test the other way.** A line whose first word would *not* have
fit, read as wrapped by its measure, joining the unit above across up to one line height of space
(half is `-v1`'s): 0.4817 -> 0.4771, and across one and a half 0.4699. Separate paragraphs whose
last line happens to run full joined, and lost more than wrapped lines gained.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4080 | 0.4080 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.4933 | 0.4824 |

72 grounding pages rise and 49 fall: 332 `Text` elements pass that did not and 87 no longer do.
46 of the 49 lose one or two, mostly where the ground truth keeps a list's items as one element and
the cut parts them — the worst `CSR-2024-25-Full-Report` p59, 0.59 -> 0.46. No page moves on
any other dimension, and opendataloader-bench's 200 Markdown files are byte-identical. Overall
43.00.

### After `page-observations-v4` (2026-10-05)

A run's bold and italic are also read from the program its font embeds — `OS/2`'s weight class from
600, or `head`'s macStyle where there is no `OS/2`, and the italic or oblique bit — and a run painted
fill-then-stroke (rendering mode 2 or 6) is bold. Of the 960 `is_bold` rules whose text we drew but
did not mark, 54 sat in fonts whose dictionary names no weight and whose program states one, and
`text_simple__delinea` set all 26 of its bold labels fill-then-stroke.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4296 | 0.4080 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.4933 | 0.4933 |

17 formatting documents rise and none falls — the program alone 13, fill-then-stroke 5, measured
apart — and no page moves on any other dimension. opendataloader-bench: MHS 0.5467 -> 0.5481, NID
0.8839 -> 0.8838 across 12 documents, each a newly bold run gaining `**` or a newly bold title `#`,
TEDS unchanged. The heading bounds of `docs/28-HEADINGS-SCOPE.md` §7.5 are where the owner accepted
them. Overall 43.43.

### After `type-size-v5` (decision #47, 2026-10-06)

On the visual-grounding pages, 1,416 of the elements the ground truth calls section headers were
read as text, and 850 of them are bold lines at the body size set tight over the lines they name —
`Contact person:`, `Loan terms`, `Audience` — which `-v4`'s bold clause leaves alone because they do
not stand apart. `-v5` reads them as **labels**: level 7, below every ranked level, written by both
projections as the bold lines they already were, never with `#`. The adapter labels them
`Section-header`, as it does every inferred heading.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4296 | 0.4296 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.5115 | 0.4933 |

111 grounding pages rise and 38 fall; 32 of the 38 lose `Section-header` precision where a bold
line the ground truth keeps as text — a lead-in, a list item's label — is now a label, the worst
`614c519a-7fe2-4057-a7eb-8a7614148818` p30, 0.73 -> 0.53. No page moves on any other dimension,
and opendataloader-bench's 200 Markdown files are byte-identical.

**Measured and not used: a label's lines joined**, as a heading's are. A label set on two lines is
two labels — `ARTICLE 11` over `DIVIDEND EQUIVALENTS` — and joining them moved formatting 0.4296 ->
0.4303 with 8 documents down (`text_simple__dividend` 1.0 -> 0.5) and content 0.6633 -> 0.6632
with 19 pages down. Overall 43.79.

### After a space in a font of spaces alone carries its line (2026-10-06)

Word sets a document's spaces in fonts of their own, and a font with no glyph measured gave such a
space no reach, so the Markdown and HTML ended the line at it: `text_simple__sunnyslope` read
`**IN**`, `**PERSON**`, `**PUBLIC**` one block each. A font that draws only spaces is now measured
by them (folded into `markdown-blocks-v12`). Semantic formatting 0.4296 -> 0.4310, 3 documents up
and none down; content faithfulness 0.6633 unchanged, 6 pages up and 4 down by at most 0.0063,
where a line now read whole is a sentence the ground truth splits; every other dimension unchanged
on every page, and opendataloader-bench byte-identical. Overall 43.82.

### After a label its column wrapped is one line (decision #48, 2026-10-06)

Of the `is_title` rules we failed, 230 hold text we drew but broke across lines, about a hundred of
them written as bold lines one under the other: `**NOTICE OF PUBLIC**` over `**HEARING**` in a
newspaper's narrow column. Both projections now join a label's next line where its column wrapped it: the line
starts where the first does, opens with no number or marker, follows a first line that ends no
sentence, and its first word would not have fit after the first within the text the label heads —
the body lines below it that start where it starts, measured by the widest of them.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4347 | 0.4310 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.5115 | 0.5115 |

8 formatting documents rise and none falls; 8 content pages fall by at most 0.001, each a joined
title the scorer reads as a sentence its ground truth lacks. opendataloader-bench byte-identical.
Overall 43.89.

**Measured and not used, on the way there.** Cutting the layout units where a label's author broke
it, so the projections could join a unit's lines, cost visual grounding 0.0010 on 7 pages: the
ground truth boxes a title set on several lines as one element however it was broken. Measuring a
label by the lines around it rather than the text it heads joined two centred lines of
`text_simple__edited` and cost that document 0.11. **Emphasis in table cells** (decision #48):
`**` in GFM cells cost opendataloader-bench TEDS 0.4949 -> 0.4777 on 14 documents, whose scorer
keeps the markers in a cell's text, and `<strong>` in HTML cells alone moved nothing — this adapter
reads pipe tables converted to HTML and the HTML projection's table only where it holds a merged
cell. **A body size read from running text** (decision #48) — the size most lines of 40 characters
or more are set in, where the larger common size sets fewer than ten of them — kept the heading
bounds where they are and moved visual grounding 0.5115 -> 0.5152, but 17 pages fell, the worst
`Apple_Environmental_Progress_Report_2025` p5 0.68 -> 0.30, and opendataloader-bench MHS fell 0.5481
-> 0.5438 where chart values and table lines became headings. Taking that size wherever ten such
lines exist read 500 false headings on `nist-sp-800-218` and 4,480 on `nist-sp-800-53Ar5`.

### After a panel holding prose joins no drawing (2026-10-06)

After decision #48, 433 of the pictures visual grounding failed were covered by a picture box more
than five times their size, three in four of those boxes a figure region a shaded panel had
joined to every drawing set on it. `figure-regions-v1` now leaves out of its clusters a path whose
box holds a line of prose, as its cluster clause already reads one — more than 60 characters
(`docs/34-FIGURE-REGIONS-SCOPE.md` §6.1, where the sweep of that length is).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4347 | 0.4347 |
| Tables | 0.4833 | 0.4833 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.5156 | 0.5115 |

25 grounding pages rise and 3 fall, by at most 0.045, each a Ford report page whose running head,
drawn as a band, is now a region of its own. No page moves on any other dimension, and
opendataloader-bench's 200 Markdown files are byte-identical. Overall 43.98.

**Measured and not used, on tables.** Letting `whitespace-tracks-v6`'s header band reach two
pitches above a table's first row, where it reaches one and a half, moved tables 0.4833 -> 0.4840
with 3 pages down (`Apple 10-k` p28 1.0 -> 0.77) and cost opendataloader-bench NID on the two
documents whose TEDS it raised: a header set on several lines was taken in part. Of the tables
TRM scored with no column matched — 0.287 of the 0.517 the dimension loses — 146 hold their
header text in the lines just above our table, which starts at its first data row.

### After half a thousandth of the page (2026-10-07)

269 of the pictures visual grounding still failed had no region near them, 216 under 0.2% of the
page: line-drawn icons beside lines of text. `figure-regions-v1`'s floor on a region's area moves
from a thousandth of the page to half of one (`docs/34-FIGURE-REGIONS-SCOPE.md` §6.2, where the
sweep is). Visual grounding 0.5156 -> 0.5174, 17 pages up and none down; content, formatting,
tables and charts unchanged on every page; opendataloader-bench byte-identical. Overall 44.01.

### After a header set off its columns (`whitespace-tracks-v7`, decision #49, 2026-10-07)

Of the tables TRM scored with no column matched, 146 hold their header text in the lines just
above our table. `whitespace-tracks-v7` gives each cell of a header line of two cells or more, where
they do not each sit on a track, the track whose centre is nearest its own, in order; lets the
band's first line stand two rows' pitch above the table; and builds the table without a header it
cannot be built with (`docs/31-TABLE-TRACKS-SCOPE.md` §14).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4347 | 0.4347 |
| Tables | 0.4932 | 0.4833 |
| Charts | 0.1035 | 0.1019 |
| Visual grounding | 0.5173 | 0.5174 |

48 table pages rise and 5 fall by at most 0.082, four of them stacked headers now split in two; one
chart page rises 0 -> 0.9; content and formatting move on no page. Two grounding pages fall, where a
caption (`Table II:`) and a key figure set over a table (`2023: 85%`) were taken into headers — a
breach of the tracks scope's bound 3 the owner accepted (decision #49). opendataloader-bench TEDS
0.4949 -> 0.5060, 5 documents up and none down; NID 0.8838 -> 0.8839, one document down 0.8632 ->
0.8283. Overall 44.24.

### After a bold body set as display type (`type-size-v6`, decision #50, 2026-10-07)

Of the elements visual grounding calls section headers and we read as text, 276 sit on documents
whose body em is a size set mostly bold — a statement opening the page, set larger than its text —
which closed the bold clause's guard, and 149 more are bold lines set below such a body em.
`type-size-v6` reads bold lines against the largest common size not set mostly bold there; the size
clause still reads the body em (`docs/measurements/headings/README.md` §12).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4356 | 0.4347 |
| Tables | 0.4932 | 0.4932 |
| Charts | 0.1035 | 0.1035 |
| Visual grounding | 0.5252 | 0.5173 |

32 grounding pages rise and 5 fall, the falls slide decks whose bold names over their job titles now
read as labels; of the elements whose verdict moved, 281 section headers are now read right and 39
text elements are read as headings they are not. 3 formatting documents rise and none falls; 3
content pages fall by at most 0.002. opendataloader-bench MHS 0.5481 -> 0.5454, one document. The
owner shipped it with that trade (decision #50). Overall 44.42.

### After two numbers closer than an em are two cells (`whitespace-tracks-v8`, decision #51, 2026-10-07)

Our tables recover less of the ground truth's content than they add that is wrong — recall 0.76
against precision 0.86 — and `whitespace-tracks-v7`'s stop inside the real table on four clauses
of their growth. `whitespace-tracks-v8` splits a cell holding two numbers set closer than an em
where that lets the line join as a row (`docs/31-TABLE-TRACKS-SCOPE.md` §15).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4356 | 0.4356 |
| Tables | 0.4954 | 0.4932 |
| Charts | 0.1035 | 0.1035 |
| Visual grounding | 0.5252 | 0.5252 |

10 table pages rise and none falls, `Goldman Sachs 10-k` p74 0.14 -> 0.58; no page moves on any
other dimension. opendataloader-bench TEDS 0.5060 -> 0.5114 and NID 0.8839 -> 0.8843, none down.
Overall 44.46.

### After a wider line and a tall row (`whitespace-tracks-v9`, decision #52, 2026-10-07)

`whitespace-tracks-v8`'s tables still stop inside the real table at a line with more cells than the
table has tracks — the table opened on a row leaving a column empty — and at a gap past three and a
half pitches, where a row's cell wraps over several lines. `whitespace-tracks-v9` re-tracks the
table at such a line under rows of data, and lets a row its wrapped cell made tall reach past the
pitch (`docs/31-TABLE-TRACKS-SCOPE.md` §16).

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.6633 |
| Semantic formatting | 0.4356 | 0.4356 |
| Tables | 0.5010 | 0.4954 |
| Charts | 0.1035 | 0.1035 |
| Visual grounding | 0.5253 | 0.5252 |

17 table pages rise and 2 fall by at most 0.031; one grounding page rises and none falls; no page
moves on any other dimension. opendataloader-bench TEDS 0.5114 -> 0.5122, none down. Overall 44.57.

### After a cell of several numbers (`whitespace-tracks-v10`, decision #53, 2026-10-07)

A row of data whose cell runs three or four figures a word space apart kept a table from starting
above it, and its header from being found. `whitespace-tracks-v10` splits such a cell into its numbers
where each sits on a track of its own (`docs/31-TABLE-TRACKS-SCOPE.md` §17). Tables 0.5010 -> 0.5026,
2 pages up and none down; every other dimension unchanged on every page; opendataloader-bench
unchanged. Overall 44.61.

### After a right-to-left line read right to left (`right-to-left-lines-v1`, decision #54, 2026-10-08)

The multilingual pages in Hebrew, Arabic and Farsi scored 0.26 to 0.31 on content: their producers
draw each glyph where it sits, left to right, so every word came out reversed and every line in the
order its runs were drawn. `right-to-left-lines-v1` reads a line whose right-to-left letters
outnumber its left-to-right ones right to left, glyph by glyph — each code's characters whole, so a
lam-alef ligature keeps its two letters' order — with numbers and Latin inside left to right, and
each run carries its reading beside the text it was drawn with; the projections read the reading.

| Dimension | After | Before |
| --- | ---: | ---: |
| Content faithfulness | 0.6657 | 0.6633 |
| Semantic formatting | 0.4365 | 0.4356 |
| Tables | 0.5026 | 0.5026 |
| Charts | 0.1035 | 0.1035 |
| Visual grounding | 0.5253 | 0.5253 |

3 content pages rise and none falls: `text_multilang__arabic` 0.29 -> 0.89, `text_multilang__hebrew`
0.31 -> 0.86, `text_multilang__farsi` 0.26 -> 0.32, whose fonts map several glyphs to Latin letters
and to doubled letters, so its lines often hold more left-to-right letters than right-to-left and
stay as drawn. One formatting page rises, `text_multilang__hebrew` 0.00 -> 0.42; no page moves on
tables, charts or grounding. opendataloader-bench and the tree-stripped gate documents carry no
right-to-left text and are unchanged byte for byte. Overall 44.61 -> 44.67.

Measured before it, at the adapter and not used: reversing each line's characters after the
projection — content 0.6648, Arabic only 0.46, because a ligature's two letters were reversed with
the rest; and moving an Indic vowel sign drawn before its consonant after it, which gained 0.005 on
one Hindi page where the sign was unambiguous and broke a Bengali page already in logical order
(0.71 -> 0.33) where it was moved regardless.

### After leaders, the rows above and a long stub (`whitespace-tracks-v11`, decision #55, 2026-10-08)

The header band stopped most often at a row of data the table had not taken — a statement's dot
leaders running up to its first figure, or a row leaving a column empty — and at a header line whose
stub heading ran past thirty characters. `whitespace-tracks-v11` ends a cell after dot leaders,
joins a lone currency sign to its figure, takes the rows of data above a table, lets a stub heading
run long, and reads titles drawn with leaders over page numbers as contents
(`docs/31-TABLE-TRACKS-SCOPE.md` §18). Tables 0.5026 -> 0.5066, 22 pages up and none down; visual
grounding 0.5253 -> 0.5258, 3 up and none down; content, formatting and charts unchanged on every
page; opendataloader-bench unchanged. Overall 44.67 -> 44.76.

### After a label column written as one block (`whitespace-tracks-v12`, decision #56, 2026-10-08)

On seven table pages scoring nothing the tracks rule had grown the whole table and refused it at its
last guard: the label column was written as one block before the values row by row, the order of a
table beside a column of text. `whitespace-tracks-v12` lets the guard stand aside where the first
column alone is the one group and holds a short label in every row (`docs/31-TABLE-TRACKS-SCOPE.md`
§19). Tables 0.5066 -> 0.5128, 7 pages up and none down; every other dimension unchanged on every
page; opendataloader-bench TEDS 0.5122 -> 0.5339, one document's table back. Overall 44.76 -> 44.89.

### After bars drawn twice-cornered, groups from their gaps and colours by category (`bar-labels-v2`, decision #57, 2026-10-09)

Of the printed chart data points whose value the engine reads as text, most failed on charts the
bar-label rule read no table from. `bar-labels-v2` reads bars drawn with every corner named twice,
groups whose colours repeat in no period (a bar left out, a group highlighted), bars coloured one
per category, and a legend set beyond the categories (`docs/32-CHART-LABELS-SCOPE.md` §7). Charts
0.1035 -> 0.1179, 13 pages up and none down; every other dimension unchanged on every page.
Overall 44.89 -> 45.17.

### After a header's last line read as the first row (`whitespace-tracks-v13`, decision #58, 2026-10-09)

A header set on two lines whose lower line has a cell on every column opened the table itself, and
the band took only the upper line: the header row read `Number of` where the column is `Number of
Shares`. `whitespace-tracks-v13` joins such a first row to the header row
(`docs/31-TABLE-TRACKS-SCOPE.md` §20). Tables 0.5128 -> 0.5280, 31 pages up and one down; every
other dimension unchanged on every page; opendataloader-bench unchanged. Overall 45.17 -> 45.48.

### After the Adobe Glyph List (decision #59, 2026-10-10)

Runs whose font names a glyph the profile's table did not hold — `/minus`, `/ellipsis`, Slovak
`/ccaron` — were dropped. The Adobe Glyph List is vendored and reads them
(`docs/33-UNMAPPED-CODES-SCOPE.md` §6): runs omitted 10,895 on 143 documents -> 10,019 on 73.
Content faithfulness 0.6657 -> 0.6669, visual grounding 0.5258 -> 0.5266, charts 0.1179 -> 0.1184;
tables and formatting unchanged. Overall 45.48 -> 45.53.

### After two flows of numbers read side by side (`whitespace-tracks-v14`, decision #60, 2026-10-10)

Two tables set side by side — a schedule's two panels, a two-column page's tables level with each
other — written one panel and then the other were refused as two flows, the shape of a table beside
a column of text. `whitespace-tracks-v14` reads each flow on its own where each holds a column of
numbers and none is text (`docs/31-TABLE-TRACKS-SCOPE.md` §21). Tables 0.5280 -> 0.5312, 6 pages up
and none down; visual grounding 0.5266 -> 0.5268; every other dimension unchanged on every page;
opendataloader-bench unchanged. Overall 45.53 -> 45.60.

### After a run's advance read along the declared x (decision #61, 2026-10-11)

Told "Content on readable pages", the text pages were scored beside PyMuPDF's plain text, run out
of tree as an instrument (decision #14), page by page. Two pages it read and this engine did not —
`text_simple__slide2` and `text_ocr__bg` — are `/Rotate 90` pages whose producer turns every run
upright with its text matrix: each run advanced 0, and the Markdown projection set each run as a
paragraph of its own. The advance is now the run's travel along the declared x
(`docs/22-WORD-BOXES-SCOPE.md`, decision #61). Content faithfulness 0.6669 -> 0.6696, semantic
formatting 0.4365 -> 0.4402, tables 0.5312 -> 0.5313; no page down on any dimension;
opendataloader-bench unchanged. Overall 45.60 -> 45.73.

### After a script joins the line it is set in (`line-units-v4`, decision #63, 2026-10-11)

Told "Grounding: text blocks", the `Text` elements visual grounding could not place were counted
by why (`target`-side census, the scorer's own per-element numbers): nothing of ours over them
0.052, a bigger item of ours covering them 0.041 (figure regions 0.030 — every variant that dropped
the ones holding text scored lower — tables 0.013, text units 0.013), one item barely over them
0.024, several smaller ones 0.014. On mathematics and chemistry each subscript and superscript was
a unit of its own. `line-units-v4` joins a script to the line it is set in. Visual grounding
0.5268 -> 0.5316, 40 pages up and 10 down (the owner took the trade); content one page down by
0.00003; every other dimension unchanged on every page; opendataloader-bench unchanged. Overall
45.73 -> 45.82.

### After a page states the box a viewer shows (decision #62, 2026-10-11)

Seven visual-grounding pages crop: their `/CropBox` is narrower than their media box, the benchmark
draws and labels the crop box, and this engine's coordinates are in the media box's frame by design.
Each page record now states `visible`, the crop box in the declared system, and the adapter places
its items on it. Visual grounding 0.5316 -> 0.5367, the 7 pages up and none down; every other
dimension unchanged. Overall 45.82 -> 45.92.

### After a weight heavier than the text read as bold (`type-size-v7`, decision #64, 2026-10-11)

Told "Headings on layout pages", the section headers visual grounding finds and we read as text
were counted by what sets them apart: 320 are short lines set within 15% of the text's size in no
bold face, 258 of those in a face other than the text's, commonest the text's own family a weight
heavier (`NewFrank-Medium` over `NewFrank-Light`). `type-size-v7` reads each font's weight class and
counts a run a class or more heavier than its page's text as bold for the heading rule, labels
included (`docs/measurements/headings/README.md` §13). Visual grounding 0.5367 -> 0.5435, 43 pages
up and 18 down (the owner took the trade: 49 text elements now read as headings, navigation tabs
and lists set a weight up); content one page down by 0.028, a heading broken after a hyphen now
two `#` lines; formatting, tables and charts unchanged on every page; opendataloader-bench MHS
0.5457 -> 0.5854, 6 documents up and none down. Overall 45.92 -> 46.06. Not used: the weight read
only where a line stands apart, labels as before (0.5389, 19 pages up and 4 down).

### After a heading's number joined to its title (decision #65, 2026-10-12)

Told "Formatting titles", the title checks on the formatting pages were read for why each fails:
of 1,872, 812 pass and 247 sit on pages with no text layer; a title's words absent or changed in
our text (an OCR layer's errors, a curly apostrophe, a broken ligature) 311; a title set on several
lines whose first only is a heading or a bold line, about 150; a section number and its title set
a tab apart, written as two headings; and 235 on 75 tagged documents whose tree tags every title
`/P` and declares no heading. Both projections now join a heading's title to its section number
across the gap where the heading rule read one line, and write a label's lines in one block.
Semantic formatting 0.4402 -> 0.4512, 20 documents up and none down; content 0.6695 -> 0.6700, 9
up and none down; every other dimension unchanged on every page; opendataloader-bench MHS 0.5854
-> 0.5872. Overall 46.06 -> 46.29. Not used: the join across any gap (46.40; it welds two
columns' headings, folios, column headers and twice-drawn text); headings inferred on tagged
documents that declare none (formatting 0.4573, content down on 15 pages — the owner's call, since
it changes documents that declare structure).

### After a line chart's printed values (`point-labels-v1`, `bar-labels-v3`, decision #66, 2026-10-13)

Told "Charts, round 3", the chart points that print their value and fail were read for why: 284 of
846 on pages whose bars the bar rule never found, 328 on pages whose bars it refused, 234 on pages
whose table missed them, each reason small; the largest coherent piece was a line chart printing a
number at each point. `point-labels-v1` reads one (`docs/32-CHART-LABELS-SCOPE.md` §9), and
`bar-labels-v3` names a progress bar's one numbered series by the title over it (§8). Charts
0.1184 -> 0.1248, 7 pages up and none down; every other dimension unchanged on every page;
opendataloader-bench NID 0.8841 -> 0.8838 and TEDS 0.5339 -> 0.5301 on one document whose line reads
right as a table (the owner took the trade). Overall 46.29 -> 46.42. Round 1's line prototype,
re-run here, measured 0.1192: it judged each series alone and so lost the numbers of lines running
close, and refused a tenor row's `3M` as a number.

### After a line read where the reading order reads it (`line-units-v5`, decision #67, 2026-10-13)

Told "Grounding: text, round 2", the `Text` elements visual grounding could not place were counted
again by how our items sit on them: split across several of ours 811 (0.051 of the score), nothing
of ours over them 520 (0.032 — pages drawn as images, figure regions, panels read as ruled tables),
one item of ours far bigger 483 (0.023), ours covering under half 182 (0.015). The largest split
was a page the reading order did not divide, where a line was every run on its baseline across the
page: a newspaper paragraph sharing its baselines with a byline in the next column was read where
the byline was, and fell into five units. `line-units-v5` reads as a line the pieces of one line
that follow each other in reading order, and reads a space where two runs stand a tenth of the
line's height apart, so a bullet set apart by its position opens an item and a first word is a word
on pages that set their words by moving the pen. Visual grounding 0.5435 -> 0.5575, 119 pages up
and 8 down (the owner took the trade); content one page up by 0.0003; every other dimension
unchanged on every page; opendataloader-bench and the gate documents' tables unchanged. Overall
46.42 -> 46.70. The split bucket fell 811 -> 646 with the lines alone. Measured on the way: the
lines alone 0.5546 (109 up, 12 down — the falls were cuts the across-columns edge made by
accident); with the bullets 0.5561; the space read for the first word too, at a quarter of the
line's height 0.5564, at a tenth 0.5575, at a twentieth 0.5577 (2 pages up and 2 down against a
tenth, so the tenth stands). Left as found: newspaper pages whose columns the stream draws row by
row (the reading order reads across them), and Markdown that writes such a page one word per
block — 71 content pages are mostly one-word blocks.

### After words set apart by position joined into one block (decision #68, 2026-10-15)

Told "Markdown: one word per block", the pages whose Markdown is mostly one-word blocks were read
for why: 71 of the text pages, OCR text layers among them, where the page places each word by
moving its pen and draws no space. Of the 8,587 places two runs of one line fell into two blocks
there, 5,549 had both runs in one layout unit with a word gap between them; 967 were gaps wider
than a line, 956 runs drawn over the one before, 610 runs of two units. Both projections now join
the runs of one unit on one line across the gap, with one space (`layout-unit-gap-joins-v1`).
Semantic formatting 0.4512 -> 0.4572, 15 documents up and none down; content 0.6700 -> 0.6696, 28
up and 87 down (the owner took the trade: content's sentence check reads only lines of two words
or more, so one-word blocks hid OCR misreads and inline mathematics from it); tables, charts and
visual grounding unchanged on every page; opendataloader-bench MHS 0.5872 -> 0.5895. Overall
46.70 -> 46.81. Not used: the join bounded at the line's height (formatting 0.4569; it parts a
10-K's `Item 1.` from `Business`, a tab apart).

### After a header read further off its table (`whitespace-tracks-v15`, decision #69, 2026-10-15)

Told "Tables: census round", the table loss (0.469 of the score's 1) was read by where it falls,
with the scorer's own per-table details: the table-record score's share is 0.246, and of the 518
ground-truth tables whose records fail, the column headers sit just above our table for 148 (0.090),
in our first row with the records failing anyway for 108 (0.048), and 127 are paired with no table
of ours. Marking header rows `<th>` in the adapter alone moved tables by -0.0015 (row 0) and +0.0037
(leading spanned rows too). Of the 148, 131 are `whitespace-tracks` tables whose header band
stopped, for many small reasons; told "Header too far above", its first line's reach was measured:
three ems, two and a half rows' pitch, where two were allowed. Tables 0.5313 -> 0.5326, 5 pages up
and none down; every other dimension unchanged on every page; opendataloader-bench unchanged.
Overall 46.81 -> 46.83. Not used: three and four rows' pitch (0.5324 each, a title read as a
header), and any band line reaching four ems where it sits one cell to a track (0.5312).

### After a table open at its sides read as ruled (`ruled-rects-v13`, decision #70, 2026-10-16)

Every dimension's remaining loss was read again by cause. Formatting: of the bold and title rules
failed on pages with text, the font names bold for 357 and 250, and those split into many shapes
(punctuation the font draws regular after a bold word, a bold phrase broken across blocks, bold in
table cells); content: order rules fail when their anchors are misread, not misordered (2,743 of
2,877), and the worst text pages declare a `/ToUnicode` that maps glyph ids to the wrong letters,
in fonts that carry no `cmap` and no glyph names; grounding: Section and Text confused 0.069 each way
evenly. Tables: PyMuPDF's line-based table finder, scored in our place out of tree (decision #14),
beats ours on 96 pages, and the better of the two on each page reads 0.611. 0.045 of that gap is on
pages whose ruled grid was refused for a line not traced end to end, 0.023 of it an outer one. Told
"Tables: open-sided grids": an outer line of a grid traced whole is drawn across a row whose rules
above and below both run out to it, and a rule other rectangles end on is no underline. Tables
0.5326 -> 0.5405, 7 pages up and none down; every other dimension unchanged on every page;
opendataloader-bench unchanged. Overall 46.83 -> 46.99. Not used: closing the sides of a grid read
through merged cells as well (no page more, opendataloader-bench `01030000000064` TEDS 1.00 ->
0.81), and the grid's bounding box as its sides (0.5398, 6 pages up and 5 down).

### After a run placed by its first glyph (decision #71, 2026-10-16)

Among the ruled tables accepted after #70 that the out-of-tree line-based finder reads better,
several had our shape and half the score: a page that widens the space before a word (`Tw`) draws
` None` from where the figure before it ended, its origin in the column before its ink. Told
"Tables: place a run by its first glyph", the ruled rule places a run by its first inked
character, from the pen's own advances; folded into `ruled-rects-v13`. Tables 0.5405 -> 0.5444, 9
pages up and none down; every other dimension unchanged on every page; opendataloader-bench
unchanged. Overall 46.99 -> 47.07. Not used: the whitespace rule's runs placed the same way
(+0.0005, 4 pages down).

### After rows ruled in single strokes (`stroke-ruled-v2`, decision #72, 2026-10-16)

Three Goldman Sachs 10-K pages draw a table as a box of single full-width strokes divided by
vertical ones, and `stroke-ruled-v1` formed no band from rows of one segment. Told "Tables: stroked
rows split by vertical strokes", a row of one stroke is a rule-row, a band's columns are also the
vertical strokes across it, and such a band is refused where it holds a form widget, unruled rows,
or rows of text running on past its rules. Tables 0.5444 -> 0.5506, 4 pages up and none down;
visual grounding 0.5575 -> 0.5577; content, formatting and charts unchanged on every page;
opendataloader-bench NID and TEDS up on one document each, one heading score 0.5027 -> 0.5025
(the trade taken). Overall 47.07 -> 47.20.

### After a box behind the page and stacked tables (decision #73, 2026-10-16)

A box painted behind the whole page counted, in the page's bands, as covering every face of a
grid drawn in rules, and the page's lattice read tables stacked on their own columns as one grid.
Told "Tables: page box + stacked tables", a rectangle spanning every face of the grid is its border
however far past it it reaches, and a page lattice whose rows break at whitespace into blocks drawn
on different column lines is read group by group. Tables 0.5506 -> 0.5555, 6 pages up and 1 down
(`Coca Cola 10-k` p107 0.095 -> 0.082, the trade taken); every other dimension unchanged on every
page; opendataloader-bench NID 0.8849 -> 0.8874 and TEDS 0.5426 -> 0.5784, three documents up each
and none down. Overall 47.20 -> 47.30.

### After a header set above a ruled table's top rule (decision #74, 2026-10-16)

Ruled tables whose rules start under their header began at their first row of values. Told
"Tables: header above a ruled grid", the lines just above the top rule are the table's first row
where the grid's own first row is no header and the lines are one: set apart, within the table's
columns word by word, labelling two or more. Tables 0.5555 -> 0.5601, 8 pages up and none down;
every other dimension unchanged on every page; opendataloader-bench NID and TEDS up on two
documents each and none down. Overall 47.30 -> 47.39.

### After rules up to three points thick read as one line (decision #75, 2026-10-17)

A rule thicker than the lattice tolerance bounded a sliver column between its edges, and the grid
was refused. Told "Tables: thick rules + a guard", such a rule is read along its middle, a grid no
cell of which is narrower than it has no columns, and a ruled row's cells sharing three baselines
hold rows the page did not rule. Tables 0.5601 -> 0.5631, 3 pages up and none down; visual
grounding 0.5577 -> 0.5582; content, formatting and charts unchanged on every page;
opendataloader-bench unchanged. Overall 47.39 -> 47.46.

### After a line drawn across no band is no line of the grid (decision #76, 2026-10-17)

Ruled grids were refused for a line they draw across none of their bands, mostly a white fill's
edge, and rate tables for a label set beside the rows it spans. Told "Tables: untraced ruled
lines", such a line is dropped and the grid read again where it keeps its outline and no white
fill on one of its panels drew the line, and a label whose text holds half the rows it spans or
fewer is one cell. Tables 0.5631 -> 0.5682, 6 pages up and none down; content, formatting, visual
grounding and charts unchanged on every page; opendataloader-bench unchanged. Overall 47.46 ->
47.56.

### After a heading holds thirty words at most (decision #77, 2026-10-18)

Ledes and opening statements set in display type read as headings, and the layout ground truth
labels them text. Told "Grounding: headings vs text", a unit of heading lines past thirty words is
read as text; at twenty, four formatting pages fell for decks the benchmark reads as titles. Visual
grounding 0.5582 -> 0.5606, 19 pages up and none down; tables, charts, content and formatting
unchanged on every page; opendataloader-bench NID one up and none down. Overall 47.56 -> 47.61.

### After Adobe's CID-to-Unicode tables (decision #78, 2026-10-18)

Text set in Adobe-Japan1, -CNS1 and -Korea1 CID fonts with no `/ToUnicode` was omitted: 1,265 runs
on seven Japanese report pages, 182 on three CJK text pages, and `text_multilang__korean2` refused.
Told "Vendor Adobe CID tables", Adobe's CID-to-Unicode mappings are vendored
([`vendor/README.md`](../../../vendor/README.md)), and every one of those runs is read. Content
faithfulness 0.6696 -> 0.6716, semantic formatting 0.4572 -> 0.4603 and visual grounding 0.5606 ->
0.5642, 4, 3 and 5 pages up and none down; tables and charts unchanged on every page;
opendataloader-bench unchanged. Overall 47.61 -> 47.78.

### After a chart's gridlines are no table (decision #79, 2026-10-18)

Every table `stroke-ruled-v2` emitted on the chart pages was a chart's grid: empty, or holding piles
of the chart's own printed values. Told "Gridlines are no table", a stroke-ruled grid that holds no
text, or whose every rule but one carries a number set on it beside the grid as a value axis's tick
labels are, is refused (`docs/31-TABLE-TRACKS-SCOPE.md` §30). 25 grids gone on 14 pages; visual
grounding 0.5642 -> 0.5644, one page up and none down; tables, charts, content and formatting
unchanged on every page; opendataloader-bench unchanged. Overall 47.78 -> 47.79.

### After a bold line its column wrapped joins the line above (decision #81, 2026-10-19)

A bold phrase set on two lines was written as two bold blocks, and the bold rule finds a phrase only
inside one span. Told "Bold: reuse #48 wrap test", a line of bold body text continues the bold line
above it where decision #48's test says its column wrapped it, but not under a line set in capitals
or after one ending in a hyphen. Semantic formatting 0.4603 -> 0.4646, 7 pages up and none down;
content faithfulness unchanged at 0.6716, 13 pages down by at most 0.0023, a trade the owner took;
tables, charts and visual grounding unchanged on every page. Overall 47.79 -> 47.87.

### After a run set heavier than its page's text is bold (decision #82, 2026-10-19)

Of the bold rules failing on pages with Markdown, one cause had a single fix: faces a weight class
heavier than their page's text — `Amplitude-Medium`, `McKinseySans-Medium` — which the heading rule
read as bold since decision #64 and the projections did not emphasise. Told "Census: unread bold",
such a run is bold. Semantic formatting 0.4646 -> 0.4732, 8 pages up and none down; charts 0.1248
-> 0.1255, two up; content, tables and visual grounding unchanged on every page. Overall 47.87 ->
48.06; opendataloader-bench NID 0.8876 -> 0.8872 and MHS 0.5895 -> 0.5893, a trade the owner took.

### After a mark set right after a bold run stays in its span (decision #83, 2026-10-19)

Of the bold rules failing under text already set bold, 84 lost only punctuation the page set in its
text's weight — `**PAMPLONA** –`, `**necessary**?` — and the bold rule finds a phrase only inside one
span. Told "Punctuation stays in span", a run of punctuation alone set right after a bold run is
written inside the span, unless a letter or a digit follows it directly. Semantic formatting 0.4732
-> 0.4771, 14 pages up and none down; content faithfulness, tables, charts and visual grounding
unchanged on every page. Overall 48.06 -> 48.14; opendataloader-bench NID 0.8872 -> 0.8874, 7
documents up and none down.

### After one paragraph's runs are one block across its marked-content sequences (decision #84, 2026-10-20)

A Word-style tagged page opens a marked-content sequence at every change of style and every line,
and the projections opened a block at each: a bold phrase was cut from its sentence. Told "Group by
paragraph element", the reader names the element holding each tagged run's block of text and the
runs of one element are one block. Semantic formatting 0.4771 -> 0.4819, 15 pages up and one down;
content faithfulness 0.6716 -> 0.6737, 22 up and 31 down by at most 0.018, a trade the owner took;
tables and charts unchanged on every page, visual grounding 0.5644 -> 0.5670 with two pages up. Overall 48.14 -> 48.33.

### After a tagged title's lines read on (decision #85, 2026-10-20)

A producer that tags each line of a title as an element of its own left the lines apart, and the
bold rule finds a phrase only inside one span. Told "Lowercase continuation", a bold line on a
tagged page continues the bold line above it where both are children of one kind of element and
it opens lowercase, or #81's test says its column wrapped it. Semantic formatting 0.4819 -> 0.4848,
10 pages up and none down; content faithfulness unchanged at 0.6737, 10 pages down by at most
0.006, a trade the owner took; tables, charts and visual grounding unchanged on every page. Overall 48.33 -> 48.38.

### After a chart's panel is no bar (decision #86, 2026-10-20)

The bar rule refuses a category label set on a bar, and took a chart's filled panel for one, so a
chart drawn on a grey panel read no categories at all. Told "Category labels", a rectangle drawn
round all of a chart's bars is its panel, not a bar. Charts 0.1255 -> 0.1276, 3 pages up and none
down; every other group unchanged on every page. Overall 48.38 -> 48.43.

### After a range is a category and a title may sit over any part of its chart (decision #87, 2026-10-21)

The bar rule refused a category that opens with a value, which a survey's brackets of firm size
(`$1.00bn–$5.00bn`) do, and read a chart's title only where it crossed the chart's centre. A range
of two values is now a category, and a title may be set over any part of its chart. Charts 0.1276
-> 0.1297, 5 pages up and 1 down — `US_Professional_Services_Partner_Compensation_Survey_2024` p25,
whose `2024` the scorer now finds in a new range cell, a trade the owner took; visual grounding
0.5670 -> 0.5671, 1 page up and none down; tables, content faithfulness and semantic formatting
unchanged on every page. Overall 48.43 -> 48.47.

### After a bar with rounded ends is a bar and a legend's dot is its swatch (decision #88, 2026-10-21)

The bar rule read only rectangles, so a chart whose bars have rounded ends read no bars, and its
legend swatches only as squares, so a legend of dots named no series. A bar drawn with its ends or
corners rounded is now a bar, a legend's dot is a swatch, and a rounded bar is never one — a
rounded bullet beside a paragraph had named a series as near as its legend. Charts 0.1297 ->
0.1337, 4 pages up and none down; tables, content faithfulness, semantic formatting and visual
grounding unchanged on every page. Overall 48.47 -> 48.55.

### After the line reader seats every number it can and reads each chart's own axis (decision #89, 2026-10-21)

The line rule kept each point's nearest number, so a line's numbers set nearer the next line's
points were that line's; it read no line stroked segment by segment; it took a series' categories
from below every series at the same places, so charts stacked down a column read the bottom one's
axis. Numbers are now seated so that as many are as can be, of the series' own kind, a line stroked
in segments is one line, and each series reads the first row below its own points. Charts 0.1337
-> 0.1363, 3 pages up and none down; visual grounding 0.5671 -> 0.5670, one page down where a chart
now reads as its table, a trade the owner took. Overall 48.55 -> 48.60.

### After a pie's printed values read as its table (decision #90, 2026-10-21)

No rule read a pie: its slices are curves, not bars or lines, so a pie that prints a number at each
slice read nothing. A new rule, `slice-labels-v1`, reads a slice from its centre, a pie from slices
turning a full circle about one, and matches the numbers set at it to its slices in their order
round the centre, each slice named by its legend or the lines over its number, each pie by its
hole or the line over it. Charts 0.1363 -> 0.1485, 9 pages up and none down; tables, content
faithfulness, semantic formatting and visual grounding unchanged on every page. Overall 48.60 ->
48.84.

### After small multiples read as one table (decision #91, 2026-10-22)

Panels set side by side that share one category column and one legend read as their first panel
alone, its series unnamed, and the rest not at all. They now read as one table: a row per category,
each panel's title over its columns, the legend's names under the first panel's — a printed label
sits in one cell. Charts 0.1485 -> 0.1554, 7 pages up and none down; tables, content faithfulness,
semantic formatting and visual grounding unchanged on every page. Overall 48.84 -> 48.98.

### After names beside a bar, units and wrapped categories (decision #92, 2026-10-22)

A stacked chart that names its series beside its first or last stack, rather than in a legend,
left them unnamed; `4.0bn` set over `600m` read as smaller; and categories of two lines, alike on
their first, were refused as repeats. Each is now read. Charts 0.1554 -> 0.1590, 4 pages up and
none down; tables, content faithfulness, semantic formatting and visual grounding unchanged on
every page. Overall 48.98 -> 49.05.

### After a bare CFF or Type 1 program names its weight (decision #93, 2026-10-23)

Of the bold rules failing on pages with Markdown, 43 lie under faces whose own program says Bold,
Heavy or Demi — a bare CFF program's Top DICT `Weight`, a Type 1 program's `FontInfo` `/Weight` —
under names whose style holds no word the reader reads: `HelveticaNeueLTStd-Bd`, `Futura-Bol`,
`CMBX12`. Told "Census: formatting", such a program's weight is read where the font's name says
neither weight nor slant, and Medium only where the name says Medium too. Semantic formatting
0.4848 -> 0.4952, 9 pages up and none down; visual grounding 0.5670 -> 0.5679, six up and one down
(`sig-alternate-sample` p3, whose bold `CMBX9` captions read as labels), a trade the owner took;
content faithfulness one page up and one down by 0.0002 at most; tables and charts unchanged on
every page. Overall 49.05 -> 49.28; opendataloader-bench unchanged on every document.

### After a tagged document whose tree tags no heading has its headings read (decision #94, 2026-10-24)

Of the titles failing on pages with Markdown, 140 lie on 44 tagged pages whose structure trees tag
every line a `/P` and nothing a heading, where the heading rule never ran. Told "Census: titles
read as text", the rule now runs where a tree tags no heading, and on a tagged page a heading's
next line of its level, straight below it under one parent element, continues it. Semantic
formatting 0.4952 -> 0.5100, 23 pages up and 4 down, a trade the owner took; content faithfulness
0.6737 -> 0.6738, nine pages down by at most 0.017; visual grounding 0.5679 -> 0.5677, one page up
and one down; tables and charts unchanged on every page. Overall 49.28 -> 49.57;
opendataloader-bench unchanged on every document.

### Re-scored with parse-bench 2.1.1, the README's rows (2026-11-19)

ParseBench re-scored its leaderboard on 15–17 November with parse-bench 2.1.0 (`c61ff10`): every row
with published outputs was scored again from them, the dataset unchanged at `2805a1d`. The build of
`0f6c8a3`, run and scored at 2.1.1 (`d7efdbc`, later than the board's), scores exactly as it does
at `1f5b37a`, dimension by dimension, in all four lanes. The assist lanes read decision #147's replies; places are against `leaderboard.csv` at
`d7efdbc`, 157 rows:

| Lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 64.53 | 17.30 | 67.52 | 51.39 | 59.99 | 52.14 | 113th |
| `--ocr` | 64.54 | 17.30 | 75.48 | 52.82 | 63.28 | 54.69 | 108th |
| Product, as written | 60.53 | 64.81 | 83.70 | 54.41 | 63.28 | 65.34 | 69th |
| Product, unwrapped by the adapter | 85.75 | 66.67 | 84.18 | 59.75 | 63.28 | 71.93 | 31st |

Overall is the mean of the five unrounded dimensions, as the leaderboard's own scripts take it; the
52.15, 54.68 and 65.35 quoted for `26244de` were means of the rounded columns, and the scores under
them are the same. Other rows moved with the re-score (PyMuPDF4LLM 53.49 → 50.47, Warp Ingest
40.18 → 39.33); rows with no published outputs (`Verified=no`) keep their submitted numbers.

### After a footnote mark set against its label joins its line (decision #119, 2026-11-08)

Alone on `6be3031`: a mark raised up to three fifths of an em joins its line where set against the
text before it, an amount opening with its sign after a figure opens its own cell, and small
numbers beside a column of numbers key a table. Tables 0.6224 -> 0.6258, 8 pages up and none down:
`SERFF_TX_random_pages 1` p1124 0 -> 0.49, `BXP.2008` p112 0 -> 0.40, `SERFF_CA_random_pages 1`
p1201 0.67 -> 0.98 and p2884 0.52 -> 0.75, `walmart-earnings-release-fy24-q4` p4 0.33 -> 0.52.
Charts, content faithfulness, semantic formatting and visual grounding unchanged on every page;
overall 51.49 -> 51.56. opendataloader-bench's 200 Markdown files byte-identical, 0.7999.

### After a header over a section's label heads the table (decision #118, 2026-11-08)

Alone on `6be3031`: a header set above a section's label or a units note heads the table, the
label a row under it, and a band naming few columns joins the header over its last line. Tables
0.6224 -> 0.6313, 25 pages up and 3 down by under 0.004 each: `METLIFE-10Q-20240205 unrestricted`
p16 0.45 -> 0.90, `NEE.2011` p47 0.44 -> 0.88, `SERFF_TX_random_pages 1` p1220 0.66 -> 1.00,
`Apple 10-k` p30 0.69 -> 1.00, `Goldman Sachs 10-k` p94 0.30 -> 0.61. Charts, content
faithfulness, semantic formatting and visual grounding unchanged on every page; overall 51.49 ->
51.67. opendataloader-bench's 200 Markdown files byte-identical, 0.7999.

### After a ruled row holding unruled rows refuses the page's grid (decision #117, 2026-11-08)

Alone on `6be3031`: the page's lattice is refused where a ruled row holds rows the page did not
rule, and the page read group by group; and a line of two cells or more setting a number under a
number of the row above opens a row. Tables 0.6224 -> 0.6326, 24 pages up and 5 down:
`SERFF_CA_random_pages 1` p46 0.01 -> 1.00, `SERFF_TX_random_pages 1` p650 0.03 -> 0.83,
`SERFF_CA_random_pages 1` p106 0.00 -> 0.66 and p168 0.20 -> 0.85, `synthetic_invoice` p2 0.01 ->
0.35; down, `Apple 10-k` p45 0.74 -> 0.66 and four pages by 0.03 or less. Visual grounding 0.5915
-> 0.5987, frames round prose no longer tables, `llama` p6 and p7 down. Charts, content
faithfulness and semantic formatting unchanged on every page; overall 51.49 -> 51.84.
opendataloader-bench 0.7999 -> 0.8004, one document up.

### After a sign set after a figure opens the next amount's cell (decision #116, 2026-11-08)

On top of #115: in a line that sets its signs before its figures, a sign set alone within an em
after a figure, a percentage or a closing parenthesis opens the next column's cell instead of
joining that figure's. Tables 0.6188 -> 0.6224, 19 pages up and 1 down: `Goldman Sachs 10-k` p74
0.58 -> 0.87, `USPS 10-k` p36 0.62 -> 0.90, `Apple 10-k` p50 0.78 -> 0.96, p25 0.85 -> 0.98, p26
0.87 -> 1.00, `Coca Cola 10-k` p107 0.74 -> 0.88; down, `Goldman Sachs 10-k` p94 0.307 -> 0.301,
whose labels' digits, set as glyphs of their own, read as the first figure of three rows. Charts,
content faithfulness, semantic formatting and visual grounding unchanged on every page; overall
51.42 -> 51.49. opendataloader-bench's 200 Markdown files byte-identical, 0.7999.

### After two tables drawn side by side are two tables (decision #115, 2026-11-07)

Told "tables cut apart or run together", a whitespace-rule table that stood is cut where the page
draws each side its own horizontal ink — a box round each, or a rule over each and one under its
last row — with none across the gap, and each side is read on its own; and a line of years set
off below rows of data heads the table under it. Tables 0.6141 -> 0.6188, 8 pages up and 1 down:
`FBLB-134215544` p113 0.26 -> 0.76, p15 0.27 -> 0.70 and p14 0.21 -> 0.62, `Apple 10-k` p51 0.22
-> 0.65, `SERFF_TX_random_pages 1` p1057 0.33 -> 0.58; down, `SERFF_TX_random_pages 1` p173 0.47
-> 0.45, one table its page draws as two boxes. Visual grounding 0.5912 -> 0.5915; charts, content
faithfulness and semantic formatting unchanged on every page; overall 51.32 -> 51.42.
opendataloader-bench's 200 Markdown files byte-identical, 0.7999.

### After a rule drawn in pieces at a thick rule crossing it is one line (decision #114, 2026-11-06)

Told "Drawn-grid refusals", in a group's lattice a run of edges each within a point and a half of
the next, spread no wider than three points, is one line at its middle: a rule drawn in pieces that
stop at the edges of a thick rule crossing them, whose two edges stood as two lines bounding a
column nothing is set in. A grid so joined stands on its lines alone, and each band of a grid read
through its merged cells is asked only of the ink within it. Tables 0.6086 -> 0.6141, 8 pages up
and none down: `SERFF_CA_random_pages 1` p96 and p995 0 -> 1.00, `SERFF_TX_random_pages 1` p847
0.50 -> 0.95, `BRWS-134565917` p1420 0.72 -> 0.97, and four pages whose tables lose a sliver row of
empty cells. Charts, content faithfulness, semantic formatting and visual grounding unchanged on
every page; overall 51.21 -> 51.32. opendataloader-bench's 200 Markdown files byte-identical,
0.7999.

### After a header cell set over several columns heads them all (decision #112, 2026-11-06)

Told "ParseBench table header rows", a cell of a header's lines, or of the lines just above it,
centred over the header's names on two columns or more, heads them: the table gains a first row of
cells, each spanning the columns it heads. Measured on top of #113: tables 0.5965 -> 0.6086, 28
pages up and 1 down. `SERFF_CA_random_pages 1` p2104 0.54 -> 0.99, `SERFF_TX_random_pages 1` p43
0.55 -> 1.00 and p865 0.55 -> 0.99 and `JNPR.2018` p212 0.59 -> 0.99 are each a group row over a
body unchanged cell for cell; `JNPR.2017.page_127`, the striped table #113 reads whole, 0.68 ->
0.82; `VRSK.2018` p141 0.480 -> 0.478, a table whose header lines and first figures the band had
already mixed. Charts, content faithfulness, semantic formatting and visual grounding unchanged on
every page; overall 50.97 -> 51.21. Alone on 0.65.0's code: tables 0.5875 -> 0.5993, overall 50.79
-> 51.02. opendataloader-bench 0.7999, unchanged: its two tables that gain a group row rise in NID
and fall a little in TEDS, as Markdown cannot carry the span.

### After a ruled grid drawn only in part is refused, and rules a fill outlines are read (decision #113, 2026-11-06)

Told "Fill bands and mitred rules", a ruled grid inside which text no cell holds is set, in two of
its columns or more, is refused, and the rules after it read the text; and a rule a fill outlines
as a polygon, with bevelled ends or as a frame in one path, is read as the rectangle it outlines.
Tables 0.5875 -> 0.5965, 7 pages up and none down: `Coca Cola 10-k` p51 0.11 -> 1.00, p39 0.14 ->
1.00, p50 0.21 -> 0.87 and p107 0.10 -> 0.74, two tables on one set of columns with a header
between that read as one grid, now apart with their headers; `BRWS-134565917` p1171 0.00 -> 0.78,
five such tables; `JNPR.2017.page_127` 0.30 -> 0.68, a striped table whose unpainted rows were
prose; `blackrock-funds-i-icav-annual-report-2022` p13 0.14 -> 0.45. Visual grounding 0.5911 ->
0.5912, one page up and `938c3dc8…` p19 down 0.33 -> 0.32, where the whitespace rule reads the last
two rows of a table whose header the ruled grid had read. Charts, content faithfulness and semantic
formatting unchanged on every page; overall 50.79 -> 50.97. The outlined rules alone move no page
here; opendataloader-bench 0.7910 -> 0.7999, eight documents up and none down.

### After word runs with no reach go on along their line (decision #111, 2026-11-05)

Told "Two small fixes", a stream's indirect `/Filter` and `/DecodeParms` are read through their
references, which moves nothing here, and a run with no reach goes on along its line from a space it
ends with. Content faithfulness 0.6751 -> 0.6750: `text_ocr__ups` down 0.0014 as a line that was two
blocks reads whole. Everything else unchanged on every page; overall unchanged at 50.79;
opendataloader-bench unchanged on every document.

### After a run painted over what the page already painted is written once (decision #110, 2026-11-05)

Told "Stacked text", a run is left out, and counted, where the characters already painted across its
own extent, in its font and size and on its baseline, are its own in order. Content faithfulness
0.6747 -> 0.6751, 10 pages up and none down — `text_misc__crash` 0.84 -> 0.91, which painted its
whole narrative twice, `text_sparse__conductivity` 0.88 -> 0.91; semantic formatting 0.5127 ->
0.5131, `text_multicolumns__newspage` 0.68 -> 0.97 and `text_multilang__bengali` 0.83 -> 0.72, whose
title rules name only the first line of a two-line title and passed because the stray copy left that
line alone; the page now reads each title once, whole. Tables, charts and visual grounding unchanged
on every page. Overall 50.77 -> 50.79; opendataloader-bench unchanged on every document.

Measured on the way, and why reading the pages that moved is part of the measure: whole runs read
against the last 64 of their text scored 0.6750 with `crash` reading `A A A`, its frequent letters
having no twin in reach; characters read against a place scored 0.6751 and took the second `l` of
`celle`, a digit of `22166` and letters of Khmer and of `https://`, because a font's stated advance
runs past the next glyph. A preference for a bold copy gained no page and cost four.

### After a paragraph's lines are one block (decision #109, 2026-11-04)

Markdown wrote every body line as a block of its own. Plain body lines of
one unit are now one block, keeping their line breaks; a bold line and a heading keep their own. A
join with a space lost content on 170 pages here (decision #38); a line break inside the block loses
no word. Joining units as they stood merged columns, so units are cut first, under `line-units-v6`: at a
gap of any width where the reading order went back left, after an ideograph or a kana as a first
word, and at a body line set in by half its height where the next returns. Visual grounding 0.5859
-> 0.5911, 32 pages up and 9 down by at most 0.0345 — `20201212_ECR_UKPB_089` p1 0.48 -> 0.85,
`pdf_f270146f8ca7` p17 0.41 -> 0.68, `2601.11385v1` p3 0.58 -> 0.79; content faithfulness 0.6746 ->
0.6747, 5 up and 29 down by at most 0.0085, each on the rule against unexpected sentences with no
rule on words moving; tables, charts and semantic formatting unchanged on every page. Overall 50.67
-> 50.77. opendataloader-bench four documents up on reading order and none down, tables and headings
unchanged on every document.

### Re-scored at ParseBench `1f5b37a`, the README's row (2026-11-01)

ParseBench moved from `afb36bd` to `1f5b37a`: 239 commits, which changed how tables, formatting,
visual grounding and repetition are scored, and left the dataset alone. The build that ships as
0.64.0, unchanged since decision #107, re-scored on every page: tables 0.5875 (0.5871 under the old
scorer), charts 0.1726, content faithfulness 0.6746, semantic formatting 0.5127, visual grounding
0.5859 — overall **50.67**. This is the row the README's Benchmarks section shows (decision #108);
its other rows are ParseBench's own `leaderboard.csv` at the same commit.

### After a number on a bar and one past its end, a series coloured by category, bars that overlap (decision #107, 2026-11-01)

Of the chart data points the page prints and no table of ours holds, the E-Government Survey held
0.49 overall points, the most of any one document. Its figure 2.3 draws a grey 2022 bar and, three
points over it, a 2024 bar in each region's own colour, its values on the bars and a change over
the grey ones. Told "Build both if trades hold": bars may overlap by a quarter of the narrower's
width; one colour every group of two holds, beside a bar in a colour no other group holds, is two
series, the second named by the one name its colours' swatches carry; a bar left a number on it and
one past its end reads the one whose reading of the chart stands, and neither where both readings
stand and differ, or neither does — the prototype, taking the number on the bar first, read
`SSIF-Visa-Report` p7's line percentages as its bars' values. Charts 0.1683 -> 0.1726, 5 pages up
and none down; tables, content faithfulness, formatting and visual grounding unchanged on every
page. Overall 50.57 -> 50.66; opendataloader-bench unchanged on every document.

### After a line that prints its ends alone is read at its ends (decision #106, 2026-10-31)

`Digital_News-Report_2022`'s line charts print each line's value at its first and last year only,
which the line rule's six-in-ten guard never let through, and some name only those two years under
the plot. Told "Build P106", a line that prints a number at its first and last points and nowhere
else keeps those two, and its category row may name its two ends alone; a higher end still never
carries the smaller number. Charts 0.1650 -> 0.1683, 4 pages up and none down; tables, content
faithfulness, formatting and visual grounding unchanged on every page. Overall 50.51 -> 50.57;
opendataloader-bench unchanged on every document.

### After a line stroked wide is a bar, and what the page clips away feeds no chart (decision #105, 2026-10-29)

Of the chart data points no table of ours holds, 0.41 overall points sat on no bars the rule
finds; `Consultancy-in-Spain` draws every bar as a straight line stroked 28 points wide or more.
Read as bars they moved nothing: each page also carries a copy of its legend in another language,
in the bars' exact colours, where its clip hides it, and the legend a reader sees is painted two
thousandths off the bars' colours. Told "Build all three if trades hold": a straight line stroked
solid a point wide or more is a bar; a run, or a path whose middle, lies outside a clip that is one
rectangle is no chart's; a legend's swatch matches its bars within five thousandths. Charts 0.1633
-> 0.1650, 3 pages up and none down (`Consultancy-in-Spain` p16, two E-Government Survey pages
whose duplicate labels sit outside their clips); tables one page up (`Coca Cola 10-k` p107, a
clipped-away fill no longer the paint beneath a ruled table's cells); content faithfulness,
formatting and visual grounding unchanged on every page. Overall 50.47 -> 50.51;
opendataloader-bench unchanged on every document.

### After a number another bar reads alone is not this bar's (decision #104, 2026-10-29)

The chart data points whose value the page prints and no table of ours holds were read for the
bar-labels rule's own reason, from a scratch build naming it: of 2.19 overall points, 0.41 sit on
no bars the rule finds, and 0.31, 54 data points on 26 pages, on a bar that could read two numbers —
thin bars side by side, the longer one's number lying past the shorter's end as well. Told "Build
P104", a segment that could read two numbers or more sets aside each that just one other segment
reads alone and reads the one left; where the chart is then refused, it is read with none set
aside. Charts 0.1590 -> 0.1633, 9 pages up and none down (four of them the E-Government Survey's
paired horizontal bars, 0.4-0.8 -> 1.0); the data points on a bar that could read two numbers
54 -> 42; tables, content faithfulness, formatting and visual grounding unchanged on every page.
Overall 50.39 -> 50.47; opendataloader-bench unchanged on every document.

### After a line set at its page's own leading continues its unit (decision #103, 2026-10-28)

Of the `Text` elements visual grounding could not place, 697 would be placed by the units of ours
inside each, joined; a scratch build naming the clause that opened each unit found the gap clause
alone parting 57 of them, on 28 pages that set their lines a line and a half apart. Raised on every
page, half a line joins as many lines of two elements as of one. Told "Build P103, trades taken",
a line further below its unit than half its height continues it where its gap is within its page's
body leading — the median gap between body lines, read from three gaps or more — and a twentieth
more, opening with a letter or a digit on a piece of more than one glyph, and starting no more than
its height right of where the unit starts. Visual grounding 0.5806 -> 0.5859, 8 pages up and 2 down
(an unmarked list at its paragraph's leading, two numbers inside an infographic); content
faithfulness one page down by 0.0003 and one up by 0.0001; tables, charts and formatting unchanged
on every page. Overall 50.28 -> 50.39; opendataloader-bench unchanged on every document.

### After a string under wide character spacing is a run per glyph (decision #102, 2026-10-27)

Some producers set a table's figures into columns with character spacing (`Tc`) of two to seven ems
inside one string, a `TJ` number as wide closing it between strings: `KEY.2014` p103's `(32)` is the
`3` ending one value and the `2` starting the next. A run per string boxed each across the gap
between two columns, and the whitespace rule read the row as one cell, `32483380`. 40 of the 503
table pages set strings so. Told "Build P6, trades taken", a string shown under `Tc` of an em or
more is a run per glyph, each its own width. Tables 0.5833 -> 0.5871, 10 pages up and none down;
content faithfulness 0.6739 -> 0.6746, 8 up and 1 down; visual grounding 0.5805 -> 0.5806; charts
and formatting unchanged on every page. Overall 50.19 -> 50.28; opendataloader-bench's reading order
and headings lower by at most 0.0005 on two documents, a math font's spaced parentheses read apart.

### After tables stacked on one set of columns stand (decision #101, 2026-10-26)

A ruled grid read group by group was left out where three grids or more shared their column lines,
as the bands of one shaded table — and so were a rate filing's tables set one under another on the
same columns, each boxed with its own title and whitespace between (`AZ LIC Rate Tables` p60,
`SERFF_CA_random_pages 1` p22). Told "Build P5, trade taken", grids are bands only where text no
grid holds sits between a grid and the nearest of the others in two of their columns or more. Tables
0.5821 -> 0.5833, 2 pages up and 1 down (a trade the owner took); every other score unchanged on
every page. Overall 50.16 -> 50.19; opendataloader-bench unchanged. Measured and not used: the bands
clause dropped (+1.08 page-points, opendataloader-bench TEDS -0.007).

### After a band of abutting fills is one cell (decision #100, 2026-10-26)

`1 timetable (1)` sets each timetable's title on two fills of one grey that abut with nothing drawn
between them, `Weekdays` at the band's left and `to The Bronx` at its right, and the ruled grid read
two cells over its stations where the ground truth reads one title over all of them. Told "Title
band of abutting fills", two cells side by side are one where each holds text over columns the row
under it divides, each box a rectangle a fill alone painted, the two of one colour and abutting, and
nothing else draws the edge they share. Tables 0.5783 -> 0.5821, 4 pages up and none down; every
other score unchanged on every page. Overall 50.09 -> 50.16; opendataloader-bench's Markdown
byte-identical. Measured and not used: the first build, asking each half only to span two columns or
more (4 pages up and 3 down: a cash-flow statement striped row by row read each row's label and
value as one cell).

### After a column group's head is the HTML header (decision #99, 2026-10-26)

A table holding a merged cell reaches the scorer through our HTML projection, so that its spans
survive, and every cell there was a `<td>`: the scorer then promotes only the first row it finds a
ground-truth column name in, and a header of two rows — a group's head over the columns it names —
matched no column, however exactly the grid was read. 88 such tables stood on 65 pages. Told
"Census: table title rows, spans", the HTML writes a first row of cells spanning columns, each
divided by the row under it into cells that span no rows, and that row as `<th>` in a `<thead>`;
the adapter takes a table from the HTML wherever a `<th>` or a `<td>` spans. Tables 0.5740 ->
0.5783, 7 pages up and 1 down (a trade the owner took); every other score unchanged on every page.
Overall 50.00 -> 50.09; opendataloader-bench's Markdown byte-identical. Measured and not used: every
such table's first row as its header (-0.73 page-points: the scorer reads a ground truth with no
header against our positions, and a header row breaks it), and that row only where #96's header
test reads it as one (-0.004).

### After a section number set beside its title (decision #98, 2026-10-25)

Of the titles semantic formatting failed with their text split across blocks, 34 on 12 documents
had their number in a block of its own: set in a size or a weight of its own — a bold `5` before a
heading `Fund Type`, a display `2.1` before a smaller heading — it was no heading of its title's
level, and decision #65's join reads only those. Told "Census: number beside title", a number that
stands out and is set just before its title, its title's baseline inside its box, takes it.
Semantic formatting 0.5100 -> 0.5127, 4 pages up and none down; content faithfulness 0.6738 ->
0.6739; every other score unchanged on every page. Overall 49.95 -> 50.00; opendataloader-bench's
Markdown byte-identical.

### After figures and images name their runs (decision #97, 2026-10-24)

Visual grounding passes an element only where our item's text matches the ground truth's, and the
adapter gave every `Picture` empty text, which the scorer reads as none: 216 pictures we placed
right failed on their labels alone. Told "Pictures carry their text", a figure record and an
image's attributes name the runs whose origin their box holds (`runs_inside`, an index only), and
the adapter gives each picture the text of the units with a run it names. Visual grounding 0.5782
-> 0.5805, 31 pages up and none down; every other score unchanged on every page. Overall 49.90 ->
49.95; opendataloader-bench's Markdown byte-identical.

### After headers set row by row (decision #96, 2026-10-24)

Of the table pages whose grid our rules read right (GriTS 0.8 or more), 59 matched almost no
records, and on 50 tables the scorer matched no column: the ground truth writes a column name
wrapped onto two lines as one header cell, where `whitespace-tracks` read the lines as two rows —
a header whose every line names every column opens the table at its first line, and a header's
last line naming years failed `-v13`'s no-digit test. Told "Table headers on several lines", the
first rows of a table that each read as a header's line and sit closer to each other than the
first row below are one header row, and a header's line may name two years or more. Tables
0.5682 -> 0.5740, 8 pages up and none down; every other score unchanged on every page. Overall
49.78 -> 49.90; opendataloader-bench's Markdown byte-identical.

### After icons, and the panels of a column of text (decision #95, 2026-10-24)

Of the pictures visual grounding failed, 484 sat inside one of our figure regions far larger than
they, where a shaded column panel holding text in short lines joined every icon on the page, and
183 were icons drawn in one path or two. Told "Census: vector figures", a path holding 120
characters of text is a panel that joins no drawing, and a compact, text-free cluster of one or two
paths, one of them shaped, is a figure. Visual grounding 0.5677 -> 0.5782, 61 pages up and 3 down,
a trade the owner took; tables, charts, content faithfulness and semantic formatting unchanged on
every page. Overall 49.57 -> 49.78; opendataloader-bench's Markdown byte-identical.

### Ethos + OCR pass (decision #45, 2026-10-05)

Under `ETHOS_BENCH_OCR=1` the adapter reads scans through Tesseract outside the engine (English
only; `gs`, `tesseract` and `qpdf` on PATH). These are not engine numbers and are reported beside
them:

| Dimension | Engine only | Ethos + OCR pass |
| --- | ---: | ---: |
| Content faithfulness | 0.6633 | 0.7747 |
| Semantic formatting | 0.4080 | 0.4167 |
| Tables | 0.4833 | 0.4882 |
| Charts | 0.1019 | 0.1019 |
| Visual grounding | 0.4708 | 0.4922 |

137 pages rise and none falls. Overall 42.55 engine-only, 45.47 with the pass.

### The engine's own OCR, `--ocr` (decision #120, 2026-11-10)

Under `ETHOS_BENCH_OCR=engine` the adapter runs `extract --ocr` on every document, and the engine
reads each page that shows no text and places one image, and each PNG or JPEG file, through
`ethos-parser-ocr` (`docs/35-OCR-SCOPE.md`). On `0e4eade` plus that recognizer, against the same
tree without the flag:

| Dimension | Without `--ocr` | With `--ocr` | Pages up / down |
| --- | ---: | ---: | ---: |
| Content faithfulness | 0.6750 | 0.7524 | 57 / 0 |
| Semantic formatting | 0.5131 | 0.5261 | 13 / 0 |
| Tables | 0.6453 | 0.6454 | 1 / 0 |
| Charts | 0.1726 | 0.1726 | 0 / 0 |
| Layout | 0.5987 | 0.6004 | 4 / 0 |

Overall 52.10 -> 53.94; it read 53.91 until PR 53's review found a recognized word whose box ran
past its page's edge refusing `text_ocr__cramer` whole, and the fix let that page be read. **The layout figure counts the image files as zero, and ParseBench's own
aggregate does not:** `ground` refuses an image file by name (decision #16), so the adapter sends
those pages no layout items, the evaluator reports "No layout data for page 0" and leaves them out
of its average, which then reads 0.6415. A page that failed is a page that scored nothing, so the
table divides by all 500. The reference Python pipeline's 55.88 (`docs/35-OCR-SCOPE.md` §3) read
every textless page by rendering it; the difference is composite pages, pages that need a renderer,
and the image files' layout boxes.

### Image files grounded from `extract` (decision #124, 2026-11-12)

42 of the 500 layout pages are image files. `ground` refuses each by name, since Ethos's
`ethos.grounding.v1` lists no image media type, so the adapter sent them no text items: 32 had no
layout at all and scored nothing, 7 scored only on a detected table, and 3 are refused by the OCR lane.
Their boxes and layout units are in `extract`'s own output — its `geometry` list and each run's
`layout_unit` — and the adapter now reads them there: each text run with a measured box stands in for
the element `ground` would make of it, and units and labels follow as on any page. On `bdcebe6`
with `--ocr`:

| Dimension | Before | After | Pages up / down |
| --- | ---: | ---: | ---: |
| Layout | 0.6004 | 0.6282 | 31 / 0 |

No other dimension holds an image file. Overall 53.94 -> 54.49, 109th -> 108th of 157. The 32 pages
scored for the first time average 0.371, against 0.65 for the rest, and 7 of them score 0: a
recognized word carries the recognizer's misreads, and a word without a unit is an item of its own.
The 3 refused image files and one PDF fail on a recognized word whose box encloses nothing, read in
the padding past a short line's end; keeping such a word's text without a box reads them, measured
at +0.07 overall alone and +0.12 beside this change, and the owner holds that fix.

### Two OCR-lane fixes from the grounding census (decision #125, 2026-11-13)

That held fix shipped with a second the census found: every table `whitespace-tracks-v16` read on
the scanned layout pages it opened was false, three columns of prose taken for a table of their lines
because a recognizer writes every page row by row and the rule read that order as a table's. On a
page of recognized text a word whose box encloses nothing now keeps its text, and row order is no
evidence of a table there. On #124's tree with `--ocr`:

| Dimension | Before | After | Pages up / down | Refusals |
| --- | ---: | ---: | ---: | ---: |
| Layout | 0.6282 | 0.6312 | 5 / 1 | 6 -> 2 |
| Content faithfulness | 0.7524 | 0.7546 | 9 / 1 | 6 -> 5 |
| Semantic formatting | 0.5261 | 0.5275 | 1 / 0 | 6 -> 5 |
| Tables | 0.6454 | 0.6454 | 0 / 0 | 6 -> 6 |
| Charts | 0.1726 | 0.1726 | 0 / 0 | 0 -> 0 |

Overall 54.49 -> 54.63, 108th -> 107th of 157. The rises are the refused documents read, and scanned
pages freed from a false table — a German customer letter, 0.41 of content, among them; the layout
page down by 0.067 holds a table no longer read on the scan's columns, and the content page down by
0.0005 loses two false tables of the recognizer's misreads. A born-digital page takes neither change. Measured and not built, on the same
pages: reading a recognized page's columns where its first cut fails (four variants, none netting more
than +0.002: a full-width title peeled off finds the columns of three scans, and false gutters in short
justified blocks break others), and a bold label joining the lines it names (net 0, 64 pages up and
59 down, the answer key keeping some labels apart and merging others).

## Scores reused, and a held-out split measured (decision #121, 2026-11-10)

Two lessons from articles on extraction pipelines, measured on the stored runs of the last six
decisions before either was built (2,553 examples a run).

**Scores are reused (`ETHOS_BENCH_LEDGER`).** Between one decision and the next, 93-97% of examples
hand the scorer byte-identical output (42% across a Markdown rule's new version), and scoring is
half to two thirds of a run. ParseBench's scorer is deterministic: of 13,225 examples whose output
repeated, none scored differently. So the adapter stores each result under the SHA-256 of what the
scorer receives (the test case and the output, ParseBench's commit and uncommitted diff, its
arguments) less the run's clock and the four fields every engine version changes, and reuses it
where they repeat. Checked against fresh scoring:

| Run | Extract | Score and report | Scored differently from a fresh run |
| --- | ---: | ---: | --- |
| `0e4eade`, no ledger | 164 s | 307 s | — |
| Same, filling an empty ledger | 168 s | 304 s | 0 of 2,553 |
| `--ocr` after PR 53's fix, reusing it | 327 s | 38 s | `text_ocr__cramer` alone, which the fix reads |

A ledger holds only what its scorer gave: moving ParseBench changes every key, so the old entries
are never read again.

**A held-out split was measured and not built.** A fixed 30% of documents, hash-picked and kept
from every census, with its change reported beside each decision's:

| Decisions | All pages | The 70% | The 30% held out | Any 30%, p5 to p95 |
| --- | ---: | ---: | ---: | ---: |
| #109-#111 | +0.12 | +0.14 | +0.07 | 0.05 to 0.21 |
| #112-#114 | +0.53 | +0.55 | +0.51 | 0.30 to 0.83 |
| #115 | +0.10 | +0.12 | +0.06 | 0.00 to 0.21 |
| #116 | +0.07 | +0.09 | +0.03 | 0.02 to 0.13 |
| #117-#119 | +0.60 | +0.64 | +0.53 | 0.37 to 0.86 |
| #120, scanned pages | +1.82 | +2.03 | +1.32 | 1.21 to 2.45 |

It never disagreed in sign. A typical decision, +0.07 to +0.12, lies inside what any 30% of the
pages shows by chance, so the split could neither confirm nor refute it; and the fixed 30% read
7-67% lower than the rest on all six though every census read its pages too, which is what it
holds, not tuning. The count of pages up and down beside every decision stays the stronger check.

## ethos-parser + assist, outside the engine (decision #123, 2026-11-12)

Under `ETHOS_BENCH_ASSIST=<answers.json>` the adapter puts a model's reading of each page into the
Markdown ParseBench scores. The model is LightOnOCR-3-0.8B (`lightonai/LightOnOCR-3-0.8B` at
`36d8636`, Apache-2.0), a document reader of 0.8 billion parameters that ParseBench's leaderboard
places 18th of 157 on its own, at 74.74. **These are not engine numbers.** They are reported as
"ethos-parser + assist (LightOnOCR-3-0.8B)", beside the engine's, and what the model wrote is not the
engine's evidence: the engine and its artifacts are unchanged, and in the product lane that may
follow, the model's text would be `Proposed` beside the engine's, never in its place
([`00-NORTH-STAR.md`](../../00-NORTH-STAR.md) row 12).

**The lane, page by page.** The model's answer is rendered to Markdown by ParseBench's own
LightOnOCR-3 provider code, as its leaderboard row is.

- The engine's Markdown stays, and the model's table and chart blocks follow it, each with the title
  or caption block set right before it.
- Where the engine's Markdown holds under 30% of the distinct words the model reads, and the model reads at
  least half as many words as the engine, the page is the model's instead. On ParseBench these are
  scans under a stray text layer, scripts and hands the engine's OCR does not read, and fonts whose
  `/ToUnicode` misleads: one maps every code to itself while its glyphs sit 29 places off, another
  names only its punctuation. Ghostscript reads both wrong too.
- Grounding reads the engine's boxes, so it does not move. A page the engine refuses stays refused.

**How to run it.** The answers come from a Python of their own, and Ghostscript renders the pages.
From the ParseBench checkout, on Apple silicon:

```bash
uv venv --python 3.12 ~/lighton && uv pip install --python ~/lighton mlx-vlm==0.7.12 mlx==0.32.4 transformers==5.22.2 pillow==13.0.0
~/lighton/bin/hf download lightonai/LightOnOCR-3-0.8B --revision 36d8636925327c671bd8e479c517a004f7566bd9
~/lighton/bin/python -m mlx_vlm convert --hf-path <the snapshot it printed> --mlx-path ~/lighton-mlx
cp <this checkout>/docs/measurements/parsebench/lightonocr_answers.py .
LIGHTON_MLX=~/lighton-mlx ~/lighton/bin/python lightonocr_answers.py answers.json chart table text_content text_formatting
ETHOS_BENCH_ASSIST=answers.json ETHOS_BENCH_OCR=engine ETHOS_PARSER_BIN=<this checkout>/target/release/ethos-parser uv run --with aiohttp python ethos_bench.py run ethos_markdown
```

Elsewhere, install `transformers==5.22.2`, `torch` and `torchvision` instead and leave `LIGHTON_MLX`
unset; the runner takes CUDA, then MPS, then the CPU. Its answers differ slightly from mlx-vlm's.
ParseBench's LightOnOCR-3 provider imports `aiohttp`, which its project does not declare, hence
`--with aiohttp`. The layout pages need no answers.

**Measured** on the engine at `bdcebe6` with `--ocr`, against the same run without the assist flag,
which scores as decision #120's `--ocr` run above does, on every page:

| Dimension | Engine only | ethos-parser + assist | Pages up / down |
| --- | ---: | ---: | ---: |
| Tables | 0.6454 | 0.8636 | 298 / 10 |
| Charts | 0.1726 | 0.6553 | 443 / 0 |
| Content faithfulness | 0.7524 | 0.8394 | 77 / 17 |
| Semantic formatting | 0.5261 | 0.5950 | 51 / 2 |
| Layout | 0.6004 | 0.6004 | 0 / 0 |

Overall 53.94 -> 71.07: against ParseBench's `leaderboard.csv` of 2026-11-11, 157 rows, 109th ->
35th, where 49th reads 69.12. The model's whole page stands in for the engine's on 3 chart pages, 1
table page, and 51 content and 46 formatting pages, mostly the same documents; everywhere else its
blocks follow the engine's Markdown. The rises are readings: a scan the engine read nothing from is
transcribed, a misleading font's page reads as words, a table page gains its table. The worst table
fall (0.647) is a page holding two expected tables, which the scorer paired with the wrong copies;
content's 17 falls are each 0.16 or less; and two formatting pages fall from 1.0 to 0, where the
engine's few words held what the rules ask, a bold heading and three numbered titles, and the
model's page wrote them plain. The 100-page samples projected 72.78; tables and content came in
lower on the whole benchmark.

**What it costs.** The model took 14.3 hours over the 1,578 pages on an Apple M4 Pro's GPU, median
24.7 s a page and 56.5 s at the 90th percentile, in up to 3.15 GB of GPU memory, unquantized under
mlx-vlm; 30 answers stop at the 12,288-token cap, which ParseBench's own pipeline sets too. The
engine reads every page of the benchmark, OCR included, in minutes.

**Repeatable on one machine.** Decoding is greedy. On one Mac with one set of versions (Python
3.12.13, mlx 0.32.4, mlx-vlm 0.7.12, Ghostscript 10.06.0), a second run of 20 chart pages gave
byte-identical answers, 21 pages answered by two runs agreed, the committed runner reproduced two
stored answers byte for byte, and so did a fresh Python holding only the four pinned packages above.
Three chart pages first rendered at 221 dpi from a 144 dpi probe were answered again at the 222 dpi
the runner's 72 dpi probe gives, so every answer is the runner's.

**Measured first, on 100 pages of each dimension.** Appending the model's chart and
table blocks took charts 0.1756 -> 0.6555 and tables 0.6377 -> 0.8942 on their samples, content
0.7062 -> 0.7188 (3 pages up, 3 down); the page fallback took content 0.7062 -> 0.8314 (19 up, none
down) and formatting 0.4532 -> 0.5212. A titles merge — a line of the engine's made a heading at the
model's level where its text matched one of the model's titles — added 0.4 to the overall for the
most code, and cost content a little on 9 of 100 pages; the owner chose the lane without it. The
whole model page appended to the engine's read charts 0.6385 against 0.6555 for its chart blocks
alone. Before it, a first assist measurement scored Qwen2.5-VL-7B's tables appended to the engine's
chart pages: charts 0.1726 -> 0.3982, overall 58.45.

## ethos-parser + assist, through the product (decision #147, 2026-11-16)

The same model's reading, merged and placed by the engine itself instead of by this adapter: each
document is read with `extract --ocr --assist-answers <replies file>`, and its `markdown` and `html`
are scored as the engine-only lane's are. The record holds the model's blocks as `Proposed`, the guard
(decision #146) leaves out the lines the page contradicts, and the projections (decision #147) swap a
page the engine barely read, add tables and charts at their reading position, leave out an exact copy
of an engine table, and write every insertion as one block quote: its label `> **Proposed:** … by
<model>@<version>` first, the model's blocks one quote deeper (`> > `), their text escaped, and
`> **End of proposed text.**` last. These are still "ethos-parser + assist (LightOnOCR-3-0.8B)"
numbers, not engine numbers.

**The replies.** Decision #123's 1,578 pages, rendered again by hayro as `ethos-parser-assist` renders
them and answered by the same model, revision and request (a run begun 2026-11-14; 1 page, a JPEG 2000 image hayro
cannot decode, has no answer). `assist_replies.py` writes one replies file per document, page 1 only,
as #123 asked; `ethos-parser-assist render` drew all 1,577 pages byte for byte as the PNGs the model
read. `render` prints no points, so `points` comes from the pixels and the dpi: at most 0.48 pt from
the record's box, inside the 1 pt it is checked against. Every file loads; the 11 documents the engine
refuses are refused with or without it. No trigger runs yet: every answered page is merged.

```bash
python3 -I assist_replies.py answers.json <the PNGs the model read> replies/ <ethos-parser-assist>
ETHOS_BENCH_ASSIST_PRODUCT=replies/ ETHOS_BENCH_OCR=engine ETHOS_PARSER_BIN=<ethos-parser> uv run python ethos_bench.py run ethos_markdown
```

ParseBench hands the provider a copy of each source under a random name, so the adapter finds a
document's replies file by the example's id. `ETHOS_BENCH_ASSIST_STRIP=1` unwraps each insertion in
the Markdown scored, before its pipe tables are converted: the label and end lines and the quote
markers go, and the escapes the product writes into model text (`&amp;`, `&lt;`, a `\` before `[`
and `]`, before a fence's run of backticks or tildes, and before a `\` that precedes one of those)
are undone, so the model's text reads as it wrote it. **The product never does**, and the row under
it is reported as such. Checked on every page with an insertion: each of 26,392 unwrapped lines is
the model's text as its reply wrote it, but for the tags the engine rewrites (`<br />` as `<br>`);
437 of them the unwrap changed: 316 holding `&`, 40 `<`, 160 `[` or `]`.

**Measured** on the engine of this tree with `--ocr`, the score ledger on; place against
`leaderboard.csv`'s 157 rows (49th reads 69.12):

| Lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| #123, Ghostscript pages, engine `bdcebe6` (the official row) | 86.36 | 65.53 | 83.94 | 59.50 | 60.04 | 71.07 | 35th |
| #123's lane, hayro pages, engine `bdcebe6` | 86.41 | 66.17 | 83.83 | 59.44 | 60.04 | 71.18 | 34th |
| #123's lane, hayro pages, this engine | 86.41 | 66.17 | 84.07 | 59.59 | 63.25 | 71.90 | 30th |
| **Product, as written** | **60.53** | **64.81** | **83.71** | **54.34** | **63.25** | **65.33** | **68th** |
| Product, unwrapped by the adapter | 85.75 | 66.67 | 84.19 | 59.68 | 63.25 | 71.91 | 30th |

**As written, ParseBench reads past the quote.** The product scores 65.33 as it writes its Markdown,
and 71.91 unwrapped, level with #123's lane on this engine (71.90) and 0.84 over #123's 71.07. The
6.58 between them is the block quote, not the model's text: of the 236 pages that fall more than
0.3 against #123's lane on this engine, 230 score as that lane does once unwrapped.

- **Tables -25.22 for the quote**: the adapter converts a pipe table only where its line starts with
  `|`, as every local provider's converter does, so a model table in `> > ` is never a table to the
  table scorer. 191 table pages fall, each one whose model table the product added or swapped in;
  190 recover unwrapped.
- **Formatting -5.34**: ParseBench reads a title only from a `#` at a line's start, so the 33
  swapped text pages that fall lose every heading in the quote.
- **Charts -1.86**: 7 chart pages fall whose chart table is quoted, and recover unwrapped.
- **Content -0.48**, 86 pages each a little: the quote markers are text to the content scorer.
- **Two pages go the other way**, 1.0 as written and lower unwrapped (a table page 0.35, a chart page
  0): the quote hides a model insertion that #123's lane scores just as low.
- **Unwrapped, against #123's lane on this engine**: tables -0.66 (2 pages up, 36 down), charts
  +0.49 (22 up, 16 down), content +0.12, formatting +0.10. The guard left out 329 contradicted lines,
  16 unsupported lines and 30 cut last blocks on the table, chart and content pages; de-duplication
  left out 185 model tables equal to an engine table cell for cell.
- **Swap parity**: the product swaps every page #123's lane swaps (4 table, 3 chart, 78 text pages),
  plus a Telugu and a Marathi page, where Python's `\w` and Rust's alphanumerics part words at
  combining marks differently.

**Pages that fall more than 0.3**, unwrapped, against #123's lane on this engine: 6, none from the
engine. One table page is the guard's: it leaves out 30 cells of a table whose `Total` column and
2027–2031 rows the engine does not read, while the page's prose and its totals row bear the model's
values out. Five chart pages are the titles and placement: #123's lane writes each chart right after
the model's own title, as a heading, while the product leaves out a title whose words the engine
already holds and places the chart where it stands on the page. ParseBench takes a chart's labels
only from a heading, bold text or a caption near the table, so four lose the chart's title, and one,
four panels, places two panels out of order without their titles.

## ParseBench-2 (2026-11-19)

ParseBench-2 (`llamaindex/ParseBench-2`, Apache-2.0) is the same project's second set: 4,317 pages
in 13 subsets, scored on six dimensions (text, formatting, tables, charts, visual grounding, forms)
by the same harness, through the same adapter. Its leaderboard, `leaderboard-v2.csv`, is scored at
the dataset revision `leaderboard/results-v2.yaml` names, `f0757ac` (v2.04), by parse-bench 2.1.0
(`c61ff10`), and so is the row in `docs/BENCHMARKS.md`:

```bash
uv run hf download llamaindex/ParseBench-2 --repo-type dataset \
  --revision f0757ac998ef9eb9c3c346ef170fee175b6a7d75 --local-dir data_parsebench-2
ETHOS_PARSER_BIN=<ethos-parser> uv run python ethos_bench.py run ethos_markdown --dataset parsebench-2
```

`ETHOS_BENCH_OCR=engine` gives the `--ocr` lane. The scores are in `<output>/parsebench-2/_score/ethos_markdown/_next_score.json`. To score a finished run with
another harness, call the adapter, never `parse-bench` directly: `python ethos_bench.py evaluation
run <output>/parsebench-2 --next '{<subset>: {"output_dir": …, "test_cases_dir": …}}' --next_only`.
Run without it, nothing registers the layout reader for provider `ethos`, and visual grounding
scores 0 on every page.

**`--next` is the only scoring path for this set, and the other one fails quietly.** Score a
finished ParseBench-2 output directory through the per-group pipeline instead and it discovers the
groups from the result dirs, then expands `text` into ParseBench's own `text_content` and
`text_formatting` evaluation categories. ParseBench-2 names that subset `text`, so no test case
carries either category: every result it found is reported `skipped` — 503 of the subset's 508
documents, the other 5 being refusals that produced none — and both categories write a report
saying `"total_examples": 0` with no metrics in it. Nothing errors, the dashboard lists both, and
the run looks complete. The text dimension is that subset alone and three quarters of formatting
is too, so the two dimensions that read running prose are the two that go missing. A per-subset
score also needs a test-case root holding only that subset: given the whole dataset root, the
scorer marks every document of every other subset "no inference result", scores it 0.0, and
silently drowns the subset's own 508 pages in roughly 3,800 zeros.

**Measured** on `0f6c8a3`, placed against `leaderboard-v2.csv` at `d7efdbc`, 56 rows, every one a
hosted parsing service or an AI model:

| Lane | Text | Formatting | Tables | Charts | Grounding | Forms | Overall | Place |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 57.58 | 71.36 | 49.98 | 17.94 | 67.25 | 67.20 | 55.22 | 54th |
| `--ocr` | 61.74 | 77.57 | 51.71 | 17.94 | 66.75 | 67.20 | 57.15 | 54th |

- **parse-bench 2.1.1** (`d7efdbc`) changed how forms are scored after the board was: forms read 67.39
  under it, the overalls 55.25 and 57.18. The board's 2.1.0 is the one quoted.
- **The earlier figures were on an earlier set.** The ParseBench-2 numbers in `CHANGELOG.md` for
  decisions #154 and #155 (53.46, 53.91) were measured at dataset revision `d4e0eaa` with
  parse-bench 2.0.4. Revision `f0757ac` corrects annotations, and with 2.1.0 it raises grounding
  (61.76 → 67.25) and forms (64.80 → 67.20) on this engine, as it raises them on the leaderboard's
  rows.
- **The assist lane has not been run on ParseBench-2.**

## Re-measured on `31e4f4d` (2026-11-22)

The README's rows after decisions #156 to #159: a scan stored as several images read with `--ocr`,
a form filler's values read beside their captions, `--unstyled` (opendataloader-bench's adapter
only), and one label heading a document nothing else heads, with their review's fixes (`31e4f4d`).
Both sets run at 2.1.1 (`d7efdbc`);
ParseBench-2 scored again at the board's 2.1.0 (`c61ff10`) through the adapter, as above. The
assist lanes were not run again; their rows stay those of `0f6c8a3`.

| ParseBench lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place of 158 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 64.53 | 17.30 | 67.52 | 51.40 | 59.99 | 52.15 | 113th |
| `--ocr` | 64.54 | 17.30 | 77.39 | 53.17 | 63.30 | 55.14 | 107th |

| ParseBench-2 lane | Text | Formatting | Tables | Charts | Grounding | Forms | Overall | Place of 57 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 57.58 | 71.39 | 49.98 | 17.94 | 67.25 | 69.72 | 55.64 | 54th |
| `--ocr` | 62.51 | 78.97 | 51.71 | 17.94 | 66.76 | 69.72 | 57.94 | 53rd |

Under 2.1.1 ParseBench-2's forms read 69.86 and the overalls 55.67 and 57.96. Against `b3030f8`,
scored the same way: no ParseBench page down in any lane, one formatting page up; ParseBench-2
forms 67.39 -> 69.86 (#157, after its review: 70.14 before the caption rule kept values beside long
captions with no colon where they were) and formatting 71.36 -> 71.39 (#159), nothing else moved.

## Re-measured on `0ee4b4c` (2026-11-23)

The README's rows after decisions #160 to #168: a line's last hyphen closing up its word, the form
and table facts of #162 to #167, which no projection reads, and a form's empty boxes written `☐`.
Both sets run at parse-bench 2.1.0 (`c61ff10`), the board's scorer, through the adapter, as above.
The assist lanes were not run again; their rows stay those of `0f6c8a3`.

| ParseBench lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place of 158 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 64.53 | 17.30 | 67.65 | 51.43 | 59.99 | 52.18 | 113th |
| `--ocr` | 64.54 | 17.30 | 77.52 | 53.19 | 63.30 | 55.17 | 107th |

| ParseBench-2 lane | Text | Formatting | Tables | Charts | Grounding | Forms | Overall | Place of 57 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 57.58 | 71.39 | 49.98 | 17.94 | 67.25 | 71.25 | 55.90 | 54th |
| `--ocr` | 62.51 | 78.97 | 51.71 | 17.94 | 66.76 | 71.25 | 58.19 | 53rd |

Under 2.1.1 ParseBench-2's forms read 71.51 and the overalls 55.94 and 58.23. Against `31e4f4d`:
ParseBench content 67.52 -> 67.65 and formatting 51.40 -> 51.43, with `--ocr` 77.39 -> 77.52 and
53.17 -> 53.19 (#160); ParseBench-2 forms 69.72 -> 71.25 (#168); no other dimension moved.

## Re-measured on `dc625f6` (2026-11-23)

The README's `--ocr` rows after decision #161, a scan carrying a few drawn words read beside them,
with the six rounds of its review (PR 58). Without `--ocr` the Markdown is byte-identical to
`0ee4b4c`'s on all 6,545 benchmark PDFs, so the engine rows above stand. Scored at parse-bench
2.1.0 (`c61ff10`), the board's scorer, through the adapter, network denied; the places are on the
leaderboards at `d7efdbc`, as above.

| ParseBench lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place of 158 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `--ocr` | 64.54 | 17.30 | 79.12 | 53.55 | 63.30 | 55.56 | 107th |

| ParseBench-2 lane | Text | Formatting | Tables | Charts | Grounding | Forms | Overall | Place of 57 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `--ocr` | 63.71 | 81.16 | 51.71 | 17.94 | 66.76 | 71.25 | 58.76 | 53rd |

Against `0ee4b4c`: ParseBench content 77.52 -> 79.12 and formatting 53.19 -> 53.55; ParseBench-2
text 62.51 -> 63.71 and formatting 78.97 -> 81.16; no other dimension moved. One page falls, an
Arabic scan the recognizer cannot read (content −0.018). parse-bench 2.1.1's harness (`d7efdbc`) was
not at hand to score these rows under it.

## Re-measured on `caf1b7c` (2026-11-26)

The README's rows after decisions #169 to #175: HTML's `<th>` where the record flags a header cell,
a TrueType glyph its program names `Euro` read as `€`, a whole bold, underlined line written
`**<u>X</u>**`, a scan stored as a CMYK or indexed JPEG read with `--ocr`, two columns written down
the page with a number in every row read as a table, an appendix's number and any script's digits
opening a section, and a drawn table's outer line its rules close beside merged cells; with the
performance and cleanup changes made alongside. Without `--ocr`, the build measured writes the same
bytes as `caf1b7c`'s: the Markdown, HTML and scanned-page notes of all 6,545 benchmark PDFs, and
`extract`, `markdown`, `html`, `elements`, `ground` and `markdown --source` on 630 of them (the 200
opendataloader-bench PDFs and every tenth ParseBench-2 PDF) and the eight gate documents, at one
thread and at twelve. Both sets run at parse-bench 2.1.0 (`c61ff10`), the board's scorer, through
the adapter, network denied; the places are on the leaderboards at `d7efdbc`, as above. The assist
lanes were not run again; their rows stay those of `0f6c8a3`.

| ParseBench lane | Tables | Charts | Content | Formatting | Grounding | Overall | Place of 158 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 65.00 | 17.30 | 67.65 | 51.72 | 60.00 | 52.33 | 113th |
| `--ocr` | 65.02 | 17.30 | 79.38 | 53.84 | 63.32 | 55.77 | 106th |

| ParseBench-2 lane | Text | Formatting | Tables | Charts | Grounding | Forms | Overall | Place of 57 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Engine | 57.78 | 71.39 | 50.79 | 17.94 | 67.25 | 71.25 | 56.07 | 54th |
| `--ocr` | 64.06 | 81.43 | 52.52 | 17.94 | 66.76 | 71.25 | 59.00 | 53rd |

Against `bbb66e8`, run again beside it and reproducing the rows of `0ee4b4c` and `dc625f6` above:
ParseBench tables 64.53 -> 65.00, formatting 51.43 -> 51.72 and grounding 59.99 -> 60.00, with
`--ocr` tables 64.54 -> 65.02, content 79.12 -> 79.38, formatting 53.55 -> 53.84 and grounding
63.30 -> 63.32; ParseBench-2 text 57.58 -> 57.78 and tables 49.98 -> 50.79, with `--ocr` text
63.71 -> 64.06, formatting 81.16 -> 81.43 and tables 51.71 -> 52.52. No other dimension moved by
0.01, and the only one to fall is ParseBench-2 grounding, by 0.0004 points in each lane: one
layout page, `fh_2025_004e` p7, 0.632 -> 0.630 in both lanes, where decision #173 reads a list of
major shareholders as a table. No other page falls on a scored metric. With `--ocr`, ParseBench now
places above Extend (55.75): 106th of 158, and above 43 of the 148 hosted and model rows.
parse-bench 2.1.1's harness (`d7efdbc`) was not at hand to score these rows under it.

## What it found that is not fixed

- **Content on readable pages** (decision #61's census, 2026-10-11). Of the content lost on text
  pages with a text layer, most is order rules whose sentence is not found at all: text no font
  states (`text_misc__marks` draws its words as outlines and an image), OCR layers that are
  themselves wrong, and ground-truth conventions — `text_simple__caldera`'s index entries quote
  their names and write underscores as spaces. Measured and not used: a flagged space at every
  word-sized pen move between two runs on a baseline, the `TJ` rule's 0.18 em applied between
  strings (content +0.0003, 13 pages up and 30 down: a letter-spaced heading, each letter its own
  string, reads `L U N C H T I M E`). Kept: `<sup>` and `<sub>` (decision #40) cost 59 order rules,
  because the scorer turns a tag into a space inside the word it marks. And the scorer reads an
  empty Markdown as no output at all and a page of whitespace as text: a blank page scores 0 here
  and 0.38 for a reader that prints the page's spaces. This engine prints none, and will not print
  whitespace for a score.
- **Tables.** Phrases before the unruled fold do not recover them; see
  [`../opendataloader-bench/tables-why-zero.md`](../opendataloader-bench/tables-why-zero.md), the
  2026-10-03 amendment.
- **Fonts that state no character.** `text_multilang__mandarin4` and `text_simple__grayson` are
  still refused after decision #43 (2026-10-05), because none of their fonts states one: they ship
  a `/ToUnicode` holding a codespace and no mapping, over a Type 1C program whose glyph names are
  indices (`/G21`) and a two-glyph TrueType stub. `text_multilang__korean2`, refused with them
  until decision #78, sets its text in a CID-keyed CFF program under the `Adobe-Korea1` ordering
  with no `/ToUnicode`, and is now read through Adobe's published table for that collection.
- **Two streams `lopdf` does not load**, `text_ocr__mix` and `text_ocr__012-25`: a tab before
  `endstream` that qpdf reads. That is the `lopdf` boundary the 2026-09-25 review named as this
  engine's top risk, and it was left alone.
- **Reading order where a form's text fills a gutter**: opendataloader-bench `01030000000042`,
  `docs/30-FORM-XOBJECTS-SCOPE.md` §12.

## ExtractBench was not run

`run-llama/ExtractBench` scores schema-guided extraction into JSON, which needs a language model.
This engine could only be that model's parse stage, so the score would mostly measure the model.
Its word-level grounding also needs word boxes, which
[`22-WORD-BOXES-SCOPE.md`](../../22-WORD-BOXES-SCOPE.md) refused.
