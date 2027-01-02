# Tables from whitespace tracks — scope (decision #38, slice D)

**Status: scoped 2026-10-04, before code.** Decision #38 chose four inferences so the engine can
compete with LiteParse on ParseBench; this is the fourth, and the one that decides the result.
Fabrication stays 0: a cell holds only text the page drew, and no table is emitted where the
ground truth holds none.

## 1. Why

On ParseBench, run locally with one scorer, tables are **8.1 of the 12.2 points** between this engine
and LiteParse: `grits_trm_composite` **0.0212** against **0.4241**, because the engine emits a table on
34 of 503 table pages. On opendataloader-bench TEDS is **0.1728**, 28 of 42 documents at zero.

The four rules in force read evidence most producers do not leave. `ruled-rects-v6` and
`stroke-ruled-v1` need a drawn grid; `tagged-tables-v1` needs a structure tree; `unruled-align-v1`
needs every cell's *origin* on a shared column line, and refuses at its 12pt gutter floor on every
real table it has met (`table-gate-v1.md`, "The recommendation, named not taken";
`measurements/opendataloader-bench/tables-why-zero.md`, 2026-10-03): it reads left origins, so a
right-aligned or centred column of numbers opens a column line per width. The 2026-10-03 prototype
of phrases before that fold moved ParseBench 0.0212 → 0.0245 and was not kept.

## 2. The rule, `whitespace-tracks-v1`

Its own profile field, `table_detection.tracks`, beside the four: the evidence differs — *where the
author left whitespace across rows* — and an artifact says which evidence built its table. It runs
last, on runs no other rule claimed, and **not on a page whose structure tree declares a `/Table`**:
there the author's table wins, as a declared heading does, and an inferred one would take its place
in the position pairing `tagged-tables-v1` relies on.

1. **Lines.** Runs whose baselines lie within `blocks::LINE_TOLERANCE` (1.5pt) are one line, page
   wide. Not per `region`: the reading-order cut can divide a table's columns into regions, and a
   row is a row across them. **Only upright runs**: a run's measured box must start at its origin
   and run right of it, with the baseline crossing the box. A document number set up the margin,
   one glyph per baseline, has its box across the page and its baseline at the box's edge, and is
   no column. The box and not the pen advance gives a run's extent: some documents state a zero
   advance for every glyph and draw them at the font program's widths.
2. **Cells of a line.** Its runs in x order, joined while the gap from one run's pen end to the next
   run's origin is at most one rendered em of the line; a wider gap starts a cell. Whitespace runs
   join and never start a cell.
3. **A table starts** at a line of at least **3** cells. Its **tracks** are that line's cells' x
   extents.
4. **It grows down** line by line while the next baseline is at most 3.5 line pitches — 1.2 ems
   each — below the first line of the row above, and the next line is one of:
   - **a row**: as many cells as tracks, at most one of them off its track;
   - **a sparse row**: fewer cells but at least two, each on a distinct track, at least 1.5
     pitches below — the missing cells are empty;
   - **a wrap**: fewer cells, each on a distinct track, closer than that — its runs join the cells
     of the row above.

   A cell is on a track when its centre lies within the track (±6pt), or its left or right edge
   meets the track's (±6pt) — so left-, right- and centre-aligned columns are all columns. **And no
   cell may reach a neighbouring track**: a line of prose under a table is one wide cell whose
   centre lands on some track, and it ends the table instead of joining a cell as a wrap.
5. **At least 3 rows**, and the row pitch varies by at most half its mean.
6. **The content stream wrote it row by row**: every run of row *r* is emitted before any run of
   row *r* + 1. Columns may interleave within a row, because a wrapped cell's second line comes
   after the next cell's first. This is `unruled-align-v1`'s rule 5 — author evidence rather than
   a threshold — taken at row grain. Detection runs before reading order, as that rule's does, so
   it reads the order the content stream produced. **On a page of recognized text that order is the
   recognizer's** — row by row down the whole page, across any columns — so it is no evidence there
   (decision #125): such a grid stands only on the waiver's clauses (§7), three rows and three
   columns or more with no column of running text, and no column of numbers is asked — or as a
   form's fields (decision #152, §42). **Nor is it evidence where every column is running text**
   (decision #127, §41) and the first column is no column of labels, each under thirty characters:
   such a grid is refused, and its lines passed over whole. **Two columns written down the page
   stand where every row's second cell is a number** beside a first column that names its rows,
   each row on one line and nothing drawn between them, on a page of no recognized text (decision
   #173, §43).
7. **Fabrication 0 by construction.** A cell's text is its runs' text concatenated, in content
   order; no run is in two cells; a run in no track ends the table rather than being dropped.

What it does not do: merged cells, header rows beyond the first row's projection as GFM's header
(as every rule's), nested tables, a table split across pages, and a table with fewer than three
columns or rows.

## 3. The prototype, measured (2026-10-04)

A Python prototype of exactly §2 over `extract` output — a scratch build kept the content-stream
order for rule 6 and was discarded — scored with the benchmarks' own evaluators:

| variant | ParseBench pages with a table | ParseBench tables | ODL documents with a table, ground truth has one | **ODL documents with a table, ground truth has none** |
| --- | ---: | ---: | ---: | ---: |
| rules 1–5, two rows, no rule 6 | 361 | 0.2523 | 31 | **19** |
| rule 6 on the reading order, two rows | 235 | 0.1588 | 26 | **2** |
| rule 6 on the content order, two rows | 306 | 0.2124 | 26 | **2** |
| **§2: rule 6 on the content order, three rows** | **263** | **0.1906** | **24** | **0** |

Without rule 6 the false tables are two-column prose (a footnote number makes the third column),
equations with their numbers, and justified lines whose spaces open into gaps. Rule 6 removes all
but two; the third row removes those two, a chart's axis labels and one justified line pair.

## 4. Bounds, set before the code

1. **opendataloader-bench**: no table on any of the 158 documents whose ground truth holds none.
2. **The gate corpus** (`table-gate-v1.md`): fabricated cells stay 0, and every table this rule
   emits there is read and named; one whose cells are the lines of a paragraph is a breach.
3. **ParseBench**: tables measured with `grits_trm_composite`; content faithfulness and visual
   grounding may not fall, since a false table would take text out of the prose.
4. Every cell's text equals the concatenation of its runs — the invariant every rule already holds.
   Since decision #54 a run read right to left contributes its reading, in reading order.

A breach of 1 or 2 is not shipped and is the owner's call.

## 5. The rule, measured (2026-10-04)

The Rust rule first missed tables the prototype found: on `01030000000078` the line
`Source: World Bank and KNOMAD (2021)` under a seven-column table was one cell centred on a track,
joined the last row as a wrap, and stretched its column until the bands inverted and the table was
dropped — the prototype had kept the table with the source line inside a cell. Rule 4's
neighbour clause is the repair. Reading the gate corpus then found two more things, both repaired
before these numbers: 46 inferred tables on tagged pages had paired with the author's `/Table`
tags and displaced them (hence the declared-page clause), and all 47 on `nist-sp-800-53Ar5` owed
their third column to the vertical margin text (hence upright runs). A first form of that test
compared the box with the pen advance, and cost ParseBench 0.0049 of tables on SERFF filings whose
every glyph states a zero advance; the box alone decides now.

**opendataloader-bench**, `score.py`: TEDS **0.1728 → 0.3918**, non-zero on 14 → 26 of 42, band
0.0000..1.0000, median 0.0000 → 0.3579, worst `01030000000088`; **15 documents rose and none fell**.
NID 0.8793 → 0.8849, because a table is now one atom in reading order. MHS 0.4703 → 0.4712, one
document down (`01030000000150`, 0.3131 → 0.3036). **Bound 1: met** — 20 tables on 15 documents,
every one holding a table in ground truth, none on the 158 that hold none.

**The gate corpus**, the eight gate documents and the ten gate-zero ones: 65 tables on five
documents, every one read — control-baseline matrices on `nist-sp-800-161r1` and
`nist-sp-800-53r5`, parameter tables on `nist-sp-800-171r3`, an errata log, author grids — and on
pages whose tree declares no `/Table`. **Bound 2: met**: none is prose, and fabricated cells are 0.
What reading them shows is imperfect, not invented: where a row has fewer cells than the one above
and sits close under it, it is taken as that row's wrap, so two short rows can share one row.

**ParseBench**, the benchmark's own scorer: tables `grits_trm_composite` **0.0212 → 0.1936**, overall
25.11 → 28.70; content faithfulness 0.6619 → 0.6627 and visual grounding 0.2224 → 0.2267. **Bound 3:
met** — neither fell, so no inferred table took text out of the prose. 184 table pages still score
zero where LiteParse scores: most are two-column tables (a glossary, a key and its value) under
the three-column floor, two-row tables under the three-row floor, and drawn forms whose header
words sit on lines of their own. Both floors are fabrication guards, and lowering either is a
measurement of its own.

**Bound 4: met**: every cell's text equals its runs' concatenation, 0 of 962 on
opendataloader-bench, and the unit tests hold it with no run in two cells.

## 6. `whitespace-tracks-v2`: two columns, two rows, and only undeclared documents (2026-10-04)

`-v1` is the rule of §2–§5. Of its 184 zero-scoring ParseBench pages, most were two-column tables —
a glossary, a key and its value — under the three-column floor, or a header and one row under the
three-row floor. `-v2` lowers both floors, each with the guard its false tables called for, measured
on a scratch build reading the floors from the environment, and ships under a new id:

| floors | opendataloader-bench documents with a table, ground truth has none | ParseBench tables |
| --- | ---: | ---: |
| three columns, three rows (`-v1`) | 0 | 0.1936 |
| three columns, two rows | 1 — a chart's axis labels over its legend | — |
| … two rows only with no empty cell | 0 | 0.2174 |
| two columns, three rows | 12 | — |
| two columns, two rows, two-row guard | 20 | 0.2746 |
| **… two columns need three rows, no first column of list labels, no second column of rising page numbers** | **0** | **0.2630** |

The two-column false tables were lists (a bullet, a number or a note number beside its text),
tables of contents (an entry beside page numbers that never fall) and pairs of prose fragments; the
guards are those three, and each is a unit test. A list's labels stand on the left, so a right-hand
column of small numbers stays a column of values.

**Two changes after the full run, both measured again.** The shipped build's first ParseBench run
lifted tables to 0.2631 but cost content faithfulness 0.0002 and visual grounding 0.0016 — bound 3 —
through two-row false tables: a line of authors over its affiliation numbers, and the top of a
page's three columns of prose (headings over the first lines of their paragraphs). LiteParse's own
two-row test answers both: a pair stands only apart from the lines around it, under a first row
whose cells open with a letter or digit that is not lower-case and end with no comma — adapted from
its "upper-case" so a script without case passes. And the engine's gold negative
`unruled-near-miss`, three rows of two columns with one value five points off its column, became a
table: its note refuses it because the alignment rule would have to move a coordinate, which this
rule does not do, but a gold negative is a safety rail and retiring one is the owner's call. So two
columns need **four** rows, and the rail holds.

**And `-v2` runs only where the document declares no author structure.** Read on the gate corpus,
the two-column variant re-read lists the documents declare — reference lists, glossaries, 438
assessment-objective lists on `nist-sp-800-53Ar5` — as tables, which is an inferred structure
overriding a declared one. A tagged document says what is a table; the gate is the one headings and
layout units use. Every ParseBench table page and every opendataloader-bench document declares no
structure, so the gate costs neither benchmark a table, and on the gate corpus this rule now emits
none (bound 2 by construction).

Measured with the shipped build: ParseBench tables **0.1936 → 0.2375**, overall 32.23 → 33.11
(with layout units); content faithfulness 0.6627 unchanged, visual grounding 0.4028 → 0.4030 and no
page of it fell, formatting unchanged — **bound 3 met**. opendataloader-bench reads exactly as
under `-v1` (TEDS 0.3918, NID 0.8849, no table on its 158 documents without one): the two-column
tables it gained under three rows were the ones the four-row floor now refuses. The gate corpus
gets no table from this rule. The two-column, three-row variant (ParseBench 0.2631) waits on the
owner's word on `unruled-near-miss`. **Decided 2026-10-04** (decision #39): the rail stays the
alignment rule's and stops being this rule's, on a re-measurement under `-v3`.


## 7. `whitespace-tracks-v3`: the amount's sign, the row's footnote mark, and row order only where prose could be (2026-10-04)

Of the 158 ParseBench table pages where `-v2` scored zero and LiteParse did not, 23 held a ruled
grid with no cell in it — a defect of the ruled rule, fixed on its own as `ruled-rects-v7`. On the
rest a scratch build logged, for each candidate, the clause that ended it. **49 had a candidate of
three rows or more refused by the row-order clause alone**; 12 a two-column candidate under four
rows; and most of the others stopped within two rows, for three reasons that recur through financial
statements:

- **a `$` set flush left in its column** and the amount flush right are further apart than an em,
  so the line had a cell more than the table had tracks;
- **a footnote mark raised on a row** — `amortization¹` — stood on a baseline of its own between two
  rows, a line of one short cell that ended the table or joined the row above;
- **a header centred over a column of `$` and amount** held no track the next row's bare amount sat
  on, by centre or by either edge, because a track kept its first line's extent.

`-v3` joins a lone currency sign to the cell after it, joins a superscript to the line it is raised
on — set smaller than that line, its baseline above it by less than half that line's em — and
grows each track to hold every full row's cell.

**The row-order clause** is what tells two columns of prose from a table, and what it refuses besides
was measured by waiving it on the scratch build, before the three fixes:

| row-order clause | opendataloader-bench documents with a table, ground truth has none | ParseBench tables |
| --- | ---: | ---: |
| always asked (`-v2`) | 0 | 0.2375 |
| waived | 18 — two or three columns of prose, and a chart's labels | 0.2743 |
| waived where every column's median cell is ≤ 20 characters | 1 — the chart's labels | 0.2559 |
| … ≤ 30 characters | 1 | 0.2605 |
| … ≤ 40 characters | 4 | 0.2669 |
| waived where no column opens a third or more of its cells lower-case | 1 | 0.2700 |
| … a fifth or more | 1 | 0.2687 |
| … and the table has four rows or more | 0 | 0.2647 |

The tables it found were rate tables exported cell by cell, written down their columns or in no
order a reader would recognise, and tables whose multi-line cells interleave rows in the stream.
Length is the weaker signal: prose set in narrow columns runs 31–40 characters a line. **A paragraph's
continuation lines open lower-case**, and every prose column the waived clause took opened two in
five of its lines lower-case or more. The chart's labels — `Company`, `A` and a raised `2` stacked
under four bars — stopped being a table once a superscript joins its line: the pair left is two
rows, and two rows keep row order. A brochure's panel of bullets beside its panel of headings, two
columns written down each panel, is why the waiver asks for **three columns**: two columns written
down the page are the very shape of two columns of prose.

**Then the first full run of that build lost elsewhere.** Tables rose 0.2375 → 0.3322 with
`ruled-rects-v7`, but content faithfulness fell 0.6633 → 0.6614, semantic formatting 0.3623 →
0.3587 and visual grounding 0.4034 → 0.3911, every fallen page a page set in columns: a radio
schedule, a directory of contact cards, a board's names set in four columns, a newspaper in
traditional Chinese. Each column of such a page is its own text written top to bottom, which is
exactly what a rate table exported down its columns looks like — and a script without letter case,
or a column of names, gives no lower-case line away. On ParseBench's 966 text and layout pages the build emitted
189 tables from this rule where `-v2` emitted 92. **What a table of values has and those pages do
not is a column of numbers**, so the waiver asks for one: a column at least half of whose cells hold
a digit and nothing but digits, spaces, a currency sign and the marks a number is written with.

| on top of `ruled-rects-v7` and the three fixes | tables from this rule on text and layout pages (`-v2`: 92) | ParseBench tables | content | formatting | visual grounding | opendataloader-bench TEDS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| no waiver | — | 0.3025 | 0.6633 | — | 0.4053 | 0.4254 |
| waiver, no column of running text | 189 | 0.3322 | 0.6614 | 0.3587 | 0.3911 | — |
| … and a column of numbers | 121 | 0.3304 | 0.6633 | 0.3623 | 0.4031 | 0.4471 |
| **… and no two groups of columns each written row by row** | **109** | **0.3224** | **0.6633** | **0.3623** | **0.4042** | **0.4254** |

`-v2`'s own figures are 0.2375, 0.6633, 0.3623 and 0.4034 on ParseBench, and 0.4254 TEDS with
`ruled-rects-v7`. **The numbers guard leaves content and formatting where `-v2` had them, but visual
grounding still falls 0.0003** — fifteen pages down and six up, the fallen ones annual reports, an
insurance illustration and a datasheet. That is bound 3 breached. The
last guard refuses a grid whose columns divide into two groups each written row by row — a table
beside a column of text, two flows side by side, whatever the text's letters say — and visual
grounding returns above `-v2`'s, ten pages down and four up, with no content or formatting page
moving: **the shipped rule**. What it costs is stated too. A table that writes its label column as one block
before its values row by row has the same order, and is refused with the flows: on
opendataloader-bench that is the whole of the waiver's gain there (TEDS 0.4471 back to 0.4254, one
document from 0.16 to 0.86 among them). The variant without the last guard is measured above, and
taking its bound-3 breach for those tables is the owner's call. **Declined 2026-10-04** (decision
#39); it reopens on a test that tells a label column written as one block from a column of text.
**Reopened 2026-10-08** (decision #56, §19): a first column holding a cell in every row, each
shorter than a line of prose, is the table's.

Five of the documents that gained a table on text and layout pages under the numbers guard were read
by hand. Under the shipped rule two lose theirs — a table of contents set in two pairs of columns,
whose section numbers count as a column of numbers, and two tables set side by side read as one.
Three keep theirs: real tables, though another such pair is still read as one; a chart's axis read
with the table beside it; and a list of features beside a footnote, which the three fixes find
without the waiver. They are named here; no measure moved for them.

With their trees stripped, the gate documents gain two tables from `-v3`, both control matrices
`nist-sp-800-161r1` declares, and nothing false; the table gate does not move. opendataloader-bench
reads exactly as under `ruled-rects-v7` alone, with no table on a document without one.

Each of the three fixes was measured by taking it out of the three-column variant before
`ruled-rects-v7`, at 0.2898: without the currency join ParseBench tables fall 0.021, without growing
tracks 0.006, without superscripts 0.002. Growing a track on sparse rows and wraps too added 0.0002
and is not done.

## 8. Two columns at three rows, measured under `-v3` (2026-10-04) — not shipped

Decision #39 let two columns stand at three rows if a re-measurement under `-v3` kept fabrication at
0 and bound 3. It did not, and the four-row floor stays.

- **The floor at three rows alone** put a table on one opendataloader-bench document whose ground
  truth holds none: `01030000000014`, a line of one column's prose over two footnotes, `51` and
  `52`, read across the page's columns.
- **With the two-row test's header clause** — a first row whose cells open with a letter or digit
  that is no lower-case letter — fabrication is 0 again, TEDS 0.4254 → 0.4359, and
  `unruled-near-miss` reads as the 3 × 2 table it shows, the alignment rule still refusing it by
  name. ParseBench tables 0.3224 → 0.3263; content and formatting unchanged; **visual grounding
  0.4046 → 0.4030**, two pages of one performance report falling 0.41 and 0.36: its key-value
  fact boxes (`Investment Type: | Private Equity`, `Vintage: | 2015`) read as tables, and each
  box's third row took the next box's label.

That is bound 3, and 0.0039 of tables does not buy it back.


## 9. `whitespace-tracks-v4`: tables inside a page's columns (2026-10-04)

Of the 107 ParseBench table pages where `-v3` scored zero and LiteParse did not, 53 have a
vertical gutter down the page that two or fewer line fragments cross, and 25 are divided by the
reading-order rule's own column cut. On those the page's lines interleave: a table in one column
shares no baseline with the other column's prose, so its rows alternate with prose lines, and the
candidate either breaks at the first prose line or takes the prose in as a column — which the
row-order clause then rightly refuses. Six pages of one 10-K scored zero for that alone.

**`-v4` runs the rule again inside each of the page's columns, where one of them is prose.** The
columns are the reading-order rule's first vertical cut (`crate::reading_order::columns`): the
gutter every run left free by a table leaves clear, between bands that sit beside each other —
the cut alone, never its recursion, which would go on to cut a table's own columns apart. A column
is **prose** with three lines or more, at least half of them thirty characters or more. The test
is what keeps a page that is one wide table from being cut at the gutter between its labels and
its values: neither side of that gutter is prose, so the page stays the page-wide pass's.

Measured on a scratch build: nine of the 107 pages gained a table — the six 10-K pages and three
others — and on ParseBench tables rose 0.3224 → 0.3319, eleven pages up and none down; content
and formatting did not move, visual grounding 0.4042 → 0.4043, three pages down and five up.
opendataloader-bench did not move at all. Of the thirteen tables it added on ParseBench's text and
layout pages, most are tables those pages hold; the false ones were a company-facts block read
as one column of the shareholder table beside it, a row of key-figure tiles, and a list of icon
bullets — the icon font mapping its bullet to `Ȟ`, which the two-column label clause did not take
for a label because it accepted a single letter only from ASCII.

**So any single character is a list label.** An icon font's bullet can map to any letter, and a
first column of single characters beside running text is a list whatever the characters are.
That took the bullet list out (visual grounding 0.4043 → 0.4045) and changed nothing else
measured.

With their trees stripped, the gate documents gain three tables from `-v4`: a 4 × 4
security-impact grid and a questionnaire `nist-sp-800-161r1` declares, and a reference list on
`nist-sp-800-37r2`; `nist-sp-800-53Ar5` gains 110 more of the two-column objective lists it
already yields 262 of without the cut, which its tree declares as lists and which this rule never
reads on the tagged original. The gate corpus itself declares its structure, so the rule emits
nothing there and the table gate does not move.

Measured with the shipped build, all 2,078 pages: ParseBench tables **0.3224 → 0.3319**, eleven
pages up and none down; visual grounding 0.4042 → 0.4045, two pages down and five up; semantic
formatting unchanged; content faithfulness unchanged at 0.6613, one page 0.0006 lower — the page
whose table sits in the middle of two columns, now read as a table. Overall 35.94 → 36.14.
opendataloader-bench unchanged on all three measures, no table on any of its 158 documents
without one.


## 10. Measured under `-v4` and not taken (2026-10-04)

Of the 98 ParseBench table pages still at zero under `-v4`, 28 have a candidate of three rows or
more that the row-order clause refuses with no waiver, 18 stop within two rows because the next row
sits more than 4.2 ems below, 14 stop on a cell off every track, and 11 are two columns under the
four-row floor (§8). Two changes were measured for the first two and refused:

- **The two-flow guard only where one flow is prose** (§7's guard narrowed with `-v4`'s prose test):
  opendataloader-bench TEDS 0.4254 → 0.4471 — `01030000000120`'s table, whose label column is
  written as one block, comes back — and ParseBench tables 0.3319 → 0.3343, but visual grounding
  0.4045 → 0.4041: a property-facts block beside a tenant table, and two columns of a contents
  page, are two flows neither of which is prose. Bound 3.
- **The 4.2-em reach measured from the last line taken, not from the row's first line**, so a row
  whose cells wrap does not leave the next row out of reach: ParseBench tables 0.3319 → 0.3368, but
  29 pages fell against 26 that rose — tables growing on past their end into what follows — and
  visual grounding 0.4045 → 0.4041; on opendataloader-bench `01030000000090` lost its table
  entirely (TEDS 0.36 → 0). Bound 3.

Both are the same shortfall: a row here is a line and the lines that wrap under it, so a table
whose rows are paragraphs, or whose cells sit on baselines a few points apart, is out of this
rule's reach. Rows read from the whitespace across every column at once is a different rule.


## 11. `whitespace-tracks-v5`: the header above the rows, and a cell's ink (2026-10-04)

Of the ParseBench pages where both this engine and the other parser find a table, the
table-record half of the score — records matched by their header — was zero on 26 that the other
parser scored above 0.3. Most had no header row at all: a header's cells are set centred on a row
of their own and stacked unevenly — `Line` and `Type of Data` on one baseline, `Most Recent
Calendar` and `Year` above and below it over the third column — so no line of the header has a
cell for every column, none opens or joins the table, and the table began at its first row of
values.

**The header band.** After a table is accepted, the lines just above its first row join it as one
row — each column's cells from every line, top to bottom — while each line, climbing:

1. sits within a row and a half's pitch (nine fifths of an em) of the line below it;
2. has every cell on one of the table's tracks, clear of its neighbours, no two on one track — the
   rule `grow` already applies to a sparse row;
3. has no cell of thirty characters or more (`PROSE_LINE_CHARS`): a caption or a sentence ends
   the band;
4. repeats no value its column holds below: a row the table did not take ends the band;

and the band is taken only where it names more than half of the table's tracks — a title centred
over one column names one. No line before an earlier table's end is read.

Each clause was measured on ParseBench tables and visual grounding, against `-v4`'s 0.3319 and
0.4490 (measured on the build before `line-units-v2`):

| band | tables | grounding |
| --- | ---: | ---: |
| clause 2 alone, 3.5 pitches | 0.3351 | 0.4479 |
| and half the tracks named | 0.3518 | 0.4482 |
| at 2 pitches / 1.5 / 1 | 0.3521 / 0.3525 / 0.3315 | 0.4485 / 0.4490 / 0.4490 |
| at 1.5 pitches, every band line bold | 0.3467 | 0.4490 |
| at 3.5 pitches, at most 3 / 2 lines | 0.3493 / 0.3465 | 0.4485 / 0.4489 |
| **at 1.5 pitches, clauses 3 and 4, more than half named** | **0.3504** | **0.4493** |

At 1.5 pitches without clauses 3 and 4, the tree-stripped gate documents' tables took twenty header
rows, among them rows of `nist-sp-800-161r1`'s control matrix the table had not taken, joined into
one cell, and a questionnaire's question tails; with them and at half the tracks, three — a word
of a wrapped question, a question's tail and a line whose glyphs did not decode; at more than half,
none. Bound 2 is why the last clause is "more than half".

**A cell's ink.** A cell's extent was its runs' measured boxes, and a box spans its run's trailing
whitespace: a producer that sets a table with a space drawn wide after each value — the SERFF rate
tables do it from their third row on — carried `3 ` across the gap to the next column, three cells
read as one, the row fell off the tracks, and the table stopped there. Where a run is upright and
its codes are its characters one for one, its extent now ends where its trailing whitespace's
advance begins; the box on the wire is unchanged. Alone it moved ParseBench tables 0.3319 →
0.3342, eight pages up and three down, and nothing on the gate documents.

**Measured with the shipped build**, all 2,078 pages: ParseBench tables **0.3319 → 0.3533**,
visual grounding 0.4676 → 0.4677, content faithfulness and semantic formatting unchanged, overall
37.43 → 37.86. opendataloader-bench TEDS 0.4254 → 0.4283 (`01030000000187` 0.6053 → 0.7241),
NID 0.8835 → 0.8834, MHS unchanged; no table on any of its 158 documents without one, and every
cell's text its runs'. On the tree-stripped gate documents every table and its first four rows
are as under `-v4`.

**A correction.** The ink change was first recorded as refused, for 403 more tables on the
tree-stripped gate documents (51 with a guard against a second column of running text). That
compared against a list of tables made before those documents were stripped again on
2026-10-04, from a far earlier build; against `-v4` on the documents as they are, the change adds
no table there.


## 12. `whitespace-tracks-v6`: a row with cells missing, and a column of bullets (2026-10-04)

**What `-v5` missed.** A line with fewer cells than the table's tracks, closer than a row and a
half's pitch to the row above, was read as that row's wrapped second line. A table set at a tight
pitch with empty cells had its sparse rows folded into the rows above: an invoice's items read
`2 3 | Widget B Widget C | 15 | $4.00 | $60.00 $45.00`, and `nist-sp-800-161r1`'s control matrix
read `MA-5(4) MA-6` as one control wherever a row left a column blank.

**The change.** A line with a cell on the first track and another beside it opens a row however
close it sits — a first column is where a row names itself — unless its first cell opens
lower-case, as a label's second line does. A line with no first cell, or a single cell, closer
than a row and a half's pitch, is still a wrap. Split rows also let a list through: a first column
of bullets beside its items and the lines of the next column's paragraph, three rows of three. So
a grid whose first column is nothing but bullets — single characters, none a letter or a digit —
is no table at any width, as a two-column one already was not.

Measured on ParseBench, against `-v5`'s tables 0.3533 and visual grounding 0.4677: the sparse row
alone 0.3667 and 0.4675 — `lm555`'s feature list beside its description, and two pages like it,
read as tables; with the bullet column 0.3667 and 0.4680. The lower-case clause moved no ParseBench
score and is kept for the wrapped labels of statements, which the gate corpus holds.

**Measured with the shipped build**, all 2,078 pages: ParseBench tables **0.3533 → 0.3667**,
75 pages up and 15 down; visual grounding 0.4677 → 0.4680; content faithfulness and semantic
formatting unchanged; charts 0.0031 → 0.0024 — the table on
`(Web_version)_E-Government_Survey_2024_1392024_p63`, whose region labels wrap onto a second line
level with each region's 2022 row, is no longer read, the wrapped label now opening a row of its
own; overall 37.86 → 38.12. opendataloader-bench unchanged on all three measures, no table on
any of its 158 documents without one. On the tree-stripped gate documents no table is added, and
the tables that change are rows folded together under `-v5` standing apart: `MA-5(4)` and `MA-6`,
`AC-17` and `AC-17(6)`, `PT-04`'s consent rows.


## 13. `ruled-rects-v8`: a grid read among the page's other ink (2026-10-04)

**What the census found.** Of the table pages the engine still scored zero, 75 carried a
`ruled-table-candidate-refused` — and on most the grid was drawn whole. `ruled-rects-v7` reads every
rectangle a page painted as one lattice, so a footer's rule, a logo's box or a second table puts a
line into the grid that nothing traces across it: the European Medicines Agency's research-needs
tables (`203924…`, twelve pages) are ruled in full, every joint filled, and were refused for
*"column boundary 1 of 7 is not traced end to end"* — the boundary at the end of the page's footer
rule.

**The change.** Where the page-wide lattice is refused, each group of rectangles that touch
(within 2pt) is a candidate of its own, built and accepted exactly as a page's was. Where the
page-wide lattice stands, nothing changes, so every table `-v7` accepted is untouched. A group's
grid stands only where it is the table's, each clause measured before it was written:

1. **Not one of three or more grids sharing their column lines.** A table shaded in bands
   (opendataloader-bench `01030000000078`) is one table, and each band read alone is a fragment:
   TEDS on that document fell 0.87 -> 0.40 without this. Two such grids are allowed — two small
   tables one above the other with a caption between (`AZ LIC Rate Tables` p89, p93).
2. **Not a grid with a ruled row whose cells each hold three or more lines on shared baselines.**
   A table ruled only round its outside and between its columns is one header row and one body row
   to the lattice, and sixty rows of rates folded into one: `FBLB-134215544` p19 and p84 fell 1.0 ->
   0.02 without this.
3. **Not a grid whose rows mostly run on beside it on their own baselines**, in text no other grid
   holds and within its width of its edge: the grid is part of a wider table. Text another grid
   holds is that grid's — two tables side by side are two tables.
4. **Not a grid with a column that holds no letter or digit in any row**: a row's shading drawn
   piece by piece around a currency sign splits `$` from its amount (`Home Depot 10-k` p33, p58,
   p71).

Ids are given only to grids that stand, so a page where none does keeps every id it had.

**Measured** — the gap swept on ParseBench's table pages: 0.3989 at no gap, 0.4061 at 1pt, 0.4066
from 2pt to 4pt, 0.3998 at 8pt, where neighbouring tables start to join. With the four clauses,
at 2pt:

| | `-v7` | `-v8` |
|---|---:|---:|
| ParseBench tables | 0.3667 | 0.4092 |
| ParseBench charts | 0.0942 | 0.0977 |
| ParseBench visual grounding | 0.4680 | 0.4687 |
| ParseBench content, formatting | unchanged | unchanged |
| opendataloader-bench NID, TEDS, MHS | 0.8819, 0.4283, 0.5458 | unchanged |

46 table pages rise and none falls; no table on an opendataloader-bench document whose ground
truth holds none, and every cell its runs' text. On the eight tree-stripped gate documents 60 grids
`-v7` refused are read — `nist-sp-800-53Ar5`'s boxed assessment procedures, one per control, three
of them replacing a smaller whitespace table over the same text; `nist-sp-800-207`'s acronym list,
one table of 22 rows where the whitespace rule read two; two of `nist-sp-800-161r1`'s.

**`ruled-rects-v9` (2026-10-05).** Clause 2 asked any two cells of a ruled row; once
`declared-font-codes-v3` read the text a producer's `q … Q` had hidden, two cells of wrapped prose
beside a one-line label shared their baselines and the EMA research table lost its grid. It now asks
every cell of the row that holds text ([`33-UNMAPPED-CODES-SCOPE.md`](33-UNMAPPED-CODES-SCOPE.md) §4).

**`ruled-rects-v10` (2026-10-05).** A grid accepted by its lines had to have every line traced end
to end, so a row spanning every column refused its table — the European Medicines Agency's
research-needs tables on eleven ParseBench pages, a focus-area row across each. For one group's
rectangles an undrawn segment of an interior line now joins the faces either side into one cell
(`Lattice::merged_cells`), under four clauses: every other line drawn end to end; every interior
line drawn across one band at least; no segment drawn inside the rectangle a cell so formed spans;
no cell spanning rows with lines on the baselines of the one-row cells beside it in two rows — a
column the page left unruled, as on `FBLB-134215544` p122, where without the clause 63 rows of zip
codes read as one cell. Each band is asked alone, so a gap where a merge crosses a line in one band
says nothing about the next, and a rectangle a fill alone painted white draws no line: on
`text_dense__underline` a white panel behind a source note closed a second row under a boxed
passage and the passage read as a table. **Never on the page-wide lattice**: merged there,
`FBLB-134215544` p19 and p84 folded sixty unruled rows into one, because clause 2 of `standing()`
asks only after a group's grid.

Measured on ParseBench's table pages: 0.4148 -> 0.4410, 34 up and 5 down; 0.4502 with the adapter
reading a table that holds a merged cell from the engine's HTML projection, 44 up and 8 down. The
falls are pages the whitespace rule had read better: `AZ LIC Rate Tables` p48 (a two-line header the
truth holds as one cell), `FBLB-134215544` p16 and p43 (unruled rows under a merged header),
`SERFF_TX` p1051 and p92, `SERFF_CA` p1201, and two of under 0.003. Measured and refused: asking an
interior line to be drawn across most of its bands (-3.0 page units, losing true row spans).

**`ruled-rects-v11` (2026-10-05).** Within one group's rectangles an exact duplicate is one
rectangle: a cell filled and stroked in two paths was two cells over one slot, and the cross-check
refused the grid. Not on the page-wide lattice, whose duplicates' refusal leaves a page of boxed
goal cards to the group guards. ParseBench tables 0.4502 -> 0.4578, five pages up, none down.

**`ruled-rects-v12` (2026-10-05).** Within one group's rectangles, decoration is left out before
the grid is read: a fill painted over paint of its own colour (the last fill beneath that contains
it — a cell's padding over its background), and a rule neither of whose ends meets another
rectangle (an underline). The first cut columns of padding that hold no text, and clause 4 of
`standing()` refused the grid; the second drew a segment inside a cell, and `merged_cells` refused
it. **Only on a document that declares no author structure**, as the whitespace and chart rules
run: on the tagged gate documents a grid read through its decoration took a declared table's place
in the pairing, and combined micro recall fell 474‰ -> 386‰. ParseBench tables 0.4578 -> 0.4833,
18 up and 1 down; opendataloader-bench TEDS 0.4322 -> 0.4949; on the gate documents with their
trees stripped, whole ruled tables replace whitespace fragments.

## 14. `whitespace-tracks-v7`: a header set off its columns (2026-10-07, decision #49)

**What `-v6` missed.** Of the ParseBench tables whose records the scorer could match on no column —
0.287 of the 0.517 the dimension lost — 146 held their header text in the lines just above the
table, which began at its first data row. Of the 136 such tables this rule built, `-v5`'s band
stopped short most often because the header line sat more than a row and a half's pitch above the
first row (30), a cell sat on no track (27), a cell reached into its neighbour's track or the line
read as no header (26), or the band named half its tracks or fewer (23). The second
is the shape a reader knows: a column name centred over figures set flush right — `Change` over a
column of percentages, `Year` over a column of years, `Shares` and `Stock` over narrow columns of
numbers — and the first, a header set off its first row by a rule and its padding.

**The change.** A header line of two cells or more whose cells do not each sit on a track clear of
its neighbours gives each cell the track whose centre is nearest its own, where they come out
strictly left to right, one to a track; a single cell off every track — a caption, a units note —
still heads nothing. The band's first line may stand two rows' pitch above the table; the lines
above it still climb a row and a half at most. Every other clause of `-v5`'s band holds: fewer than
thirty characters a cell, no value its column holds, more than half the tracks named. **And a header
the table cannot be built with is none**: the rows stand as they would without it. Two column names
set closer than an em are one cell, and where that cell covers a neighbour's column no cell of that
column can be told from it; the table was refused, and the rule opened it again a line lower with
the lines above as its header — `SERFF_TX` p384 lost its first three rows that way.

**Measured**, with the shipped build on all 2,078 pages, against `bec130b`: ParseBench tables
**0.4833 → 0.4932**, 48 pages up and 5 down; charts 0.1019 → 0.1035, one page 0 → 0.9; content
faithfulness and semantic formatting unchanged on every page; visual grounding 0.5174 → 0.5173, 1
page up and 2 down; overall 44.01 → 44.24. opendataloader-bench TEDS
**0.4949 → 0.5060**, 5 documents up and none down; NID 0.8838 → 0.8839, 4 up and 1 down; MHS
unchanged. The tree-stripped gate documents' 542 tables, 422 of them this rule's, are unchanged,
cell for cell.

**Bound 3 is breached, and the owner accepted it** (decision #49), as decision #39 accepted the
waiver's: the two grounding pages lost a line the ground truth boxes as text — `Table II:` set on
one baseline with the group headers beside it, and a key figure set over a table, `2023: 85%` — and
opendataloader-bench `01030000000130`'s NID fell 0.8632 → 0.8283 where a header set on three lines
was taken in part. Of the 5 table pages that fell, four are stacked headers whose bottom line the
table already held as its first row: the band now adds the lines above it as a row of its own — on
`SERFF_TX` p1213 a title block with them — the header splits in two, and a scorer reading one
header row keys the columns by its upper half: `IBM_Annual_Report_2018` p32 by 0.082, the rest by
0.051 or less. The fifth, `SERFF_CA` p1221, took a chart's lowest axis labels, `0.0%` at its left
and `0` past the table's right edge, set just above the header, into it: 0.97 → 0.93.

**Measured and not used.** A band reaching two rows' pitch at every step, not only the first, took
a units note over the header — `(dollars in millions):` on `Apple 10-k` p28, 1.0 → 0.77. Keeping the
two-pitch first step to lines of two cells or more moved one page the other way and nothing else.
Refusing a header cell that stands beyond the table's outer tracks gave `SERFF_CA` p1221 its header
back and cost `SERFF_TX` p453 0.60 → 0.43, whose last column name stands wider than its column of
percentages.

## 15. `whitespace-tracks-v8`: two numbers closer than an em (2026-10-07, decision #51)

**What `-v7` missed.** ParseBench's table pages lose recall more than precision — 0.76 against 0.86
over the tables we find — and this rule's tables stop inside the real table on four clauses of
`grow`: a sparse line's cell reaching a neighbour's track (39 pages), a line with more cells than
the table has tracks (38), a sparse cell on no track (30), a gap over three and a half pitches (25).
The owner chose to work on them (decision #51). Among the first are two amounts a space apart — a
financial statement setting one year's figure beside the next's in narrow columns — which the cut
of a line at an em reads as one cell reaching across two tracks, ending the table there or keeping
it from opening.

**The change.** A line the table would end at, a cell of which holds two numbers — cut at the widest
gap between its runs — joins as the row it is with them split, where the split line joins the
tracks as a row: each cell on a track of its own and clear of its neighbours. Two words are not
split, and a line that joins as it is stays as it is.

**Measured**, with the shipped build on all 2,078 pages, against `f9dd109`: ParseBench tables
**0.4932 → 0.4954**, 10 pages up and none down — `Goldman Sachs 10-k` p74 0.14 → 0.58, a table read
as prose till now; visual grounding, charts, content faithfulness and semantic formatting unchanged
on every page; overall 44.42 → 44.46. opendataloader-bench TEDS 0.5060 → 0.5114 and NID 0.8839 →
0.8843, one document up each and none down; MHS unchanged. The tree-stripped gate documents' 542
tables are unchanged, cell for cell. Every bound of §4 holds.

**Measured and not used.** A single cell on no track between two rows — a rate sheet's section
label — read as a row spanning the table: one Axos rate sheet's seven tables became one, but
ParseBench tables fell 0.4932 → 0.4927, 22 pages up and 10 down (one 1.0 → 0.007, where a label
joined two tables into one), visual grounding 0.5252 → 0.5238 and charts 0.1035 → 0.1004, and on the
tree-stripped gate documents it read a form's section and a bulleted list as tables. And two amounts
drawn as one text run — `(349,497,206) (577,466)` on an AXA statement — are out of this rule's
reach: it cuts between runs, never inside one.

## 16. `whitespace-tracks-v9`: a line wider than the table, and a row made tall (2026-10-07, decision #52)

**What `-v8` missed.** Two more of `grow`'s stops inside the real table (§15). **A line with more
cells than the table has tracks** — 282 stops on ParseBench's low-scoring table pages — ends a table
that opened on a row leaving a column empty, or whose long cell reached across one: the first full
row has more cells than the opening row gave tracks. **A gap over three and a half pitches** ends a
table at a row whose cell wraps over several lines, since the next row is measured from that row's
first line: a catalogue of feed materials whose descriptions run on, an exhibit index.

**The change.** A line wider than the table, set within a row and a half's pitch of the row above
it, re-tracks it — its cells become the tracks — where the table holds three rows or more, each with
a digit, and every cell of every row sits on one of the line's cells, a track of its own, clear of
its neighbours. And a full row more than three and a half pitches below the row above it joins where
it sits within them of that row's last wrapped line, the row's wraps fell on some of its tracks and
not all, the line is set within a tenth of the row's size, and the table has three tracks or more; a
table that reach cannot keep — its pitch no longer steady — stands without it, as before the reach.

**Measured**, with the shipped build on all 2,078 pages, against `e7d121f`: ParseBench tables
**0.4954 → 0.5010**, 17 pages up and 2 down by at most 0.031 (`SERFF_CA` p1492, where a wider table
set right under another was joined to it); visual grounding 0.5252 → 0.5253, 1 page up and none down; charts,
content faithfulness and semantic formatting unchanged on every page; overall 44.46 → 44.57.
opendataloader-bench TEDS 0.5114 → 0.5122, one document up and none down; NID and MHS unchanged; no
table on any document whose ground truth holds none. The tree-stripped gate documents' 542 tables are
unchanged, cell for cell. Every bound of §4 holds.

**Measured and not used**, each against `e7d121f`:

- **Re-tracking under any rows**: tables 0.4954 → 0.4943, 43 pages up and 53 down — a stacked
  header's lines, each wider than the one above, became rows of the table where the header band had
  joined them (`METLIFE-10Q` p8 0.98 → 0.43).
- **Under rows that each hold a digit, two or more**: a header set on two lines holds digits too —
  `2024 | 2023` over `€'000 | €'000` — and was split (`xl-re-europe-se-sfcr-2024` p10 0.80 → 0.57);
  under one row, `Apple 10-k` p23's `September` over its years fell 0.90 → 0.38.
- **At any gap**: a three-row trend table re-tracked onto the next section's header set below it
  (`SERFF_TX` p384 0.15 → 0.07).
- **The reach with no fallback**: a table it grew past its end lost its pitch and every row
  (`SERFF_TX` p503 0.93 → 0.46).
- **To a row of another size**: a block of key figures, their captions and the section headings
  under them read as a table (`Lancashire-Annual-Report-and-Accounts-2024` p2, visual grounding down).
- **In two columns**: 96 new tables on the tree-stripped gate documents, nearly all
  `nist-sp-800-53Ar5`'s lists of parameters, references and terms beside their definitions — a breach
  of bound 2.
- **Only where the wraps fell on one track**: the catalogues whose names wrap as well as their
  descriptions kept stopping at their first tall row — tables 0.4967, against 0.4992 with wraps on
  some tracks, both before the size guard and the three-column floor.

## 17. `whitespace-tracks-v10`: a cell of several numbers (2026-10-07, decision #53)

**What `-v9` missed.** Of the ParseBench tables whose header lies above our table and that the
scorer matched on no column, the header band stopped most often — 45 tables — at a line it could not
read as a header because it is a row of data: the table had begun below it. On `1212.1661v1` p7 that
row runs four figures a word space apart in one cell, `9 -1.515 69.428 15`; `-v8` splits a cell of
two numbers, at its widest gap, and no more.

**The change.** Failing `-v8`'s pair, a cell cut at every gap between its runs wider than a fifth of
an em — a word space — joins as that many cells, where each piece is a number on a track of its own,
the tracks left to right. A sign set against its digits stays with them; words are never split.

**Measured**, with the shipped build on all 2,078 pages, against `eb393d0`: ParseBench tables
**0.5010 → 0.5026**, 2 pages up and none down (`SERFF_CA` p2248 0.20 → 1.00); every other dimension
unchanged on every page; overall 44.57 → 44.61. opendataloader-bench unchanged, no table on a
document without one; the tree-stripped gate documents' 542 tables unchanged, cell for cell. Every
bound of §4 holds.

**Measured and not used.** A header line's cells cut into their words, each word given the track
whose centre is nearest it and neighbours on one track joined — for the 40 tables whose band
stopped at a single cell off every track or cells out of order: tables 0.5026 → 0.4944, 15 pages up
and 19 down, visual grounding down on 4 pages — a caption over a table read word by word as its
header (`Goldman Sachs 10-k` p122 0.85 → 0.44).

## 18. `whitespace-tracks-v11`: leaders, the rows above, a long stub, contents (2026-10-08, decision #55)

**What `-v10` missed.** Asked for table headers again ("Table headers, round 3"), the header band's
stops were read on the 171 ParseBench tables whose header lies just above ours and that the scorer
matched on no column. The commonest, 45 tables, was a line the band could not read as a header — and
on 21 of them it was a row of data the table had not taken. Two causes: a statement draws its dot
leaders from a label up to the first figure, within an em of it, so the label took the figure and
the row came a cell short (`AMZN.2005` p32 `Net sales......$8,490`, `JNPR.2008` p50, `VRSK`, `WU`,
`SYK`); and a row leaving a column empty could not open the table, which began at the first row
below every cell of which sat on a track. On others it was a genuine header line whose stub heading
ran past thirty characters — `(in millions of dollars, except ratios)`, `Selected financial and
sales data:`, `Consolidated Statements of Income`.

**The change.**

- **Dot leaders end a cell**: a run ending with three dots or more, set solid or spaced (or an
  ellipsis), ends its cell however close the next run sets, unless that run is leaders and nothing
  else — `JNPR` draws one leader as several runs, and cutting after each made the dots cells.
- **A sign set alone joins the figure after it** in a cell of several numbers, as
  `join_currency_signs` joins it to the cell after it: `AMZN`'s `$ 0.81 $ 1.45 …` run together within
  an em.
- **The rows above a table**: once a table stands, each line above its first row, within a row and a
  half's pitch of the line below it, that fits its tracks (as it is, or with its numbers split), has
  two cells or more, names itself on the first track and holds a number in half its cells or more,
  joins at the top; then the header band climbs. A header line leaves the first track empty: measured
  without that clause, the second line of a two-line header (`2025` under `September`, `€'000`
  under a year) was taken as a row and split the header — `Apple 10-k` p23 0.90 → 0.38.
- **A long stub heading**: a header line of two cells or more whose first cell heads the first track
  ends no band for that cell's length. A long cell alone on its line, or past the stub, still ends
  it: that is a caption or a units note.
- **Contents at any width**: titles drawn with dot leaders, each holding a letter, followed by a last
  column of numbers, are a table of contents. With the leaders ending each title's cell, a contents
  page's page numbers came out a column of their own, and contents read as tables:
  `text_simple__strikeUnderline` (formatting 0.56 → 0.47, its bold entries written in cells) and
  three pages of `nist-sp-800-207` among the gate documents.
  Titles must hold a letter: a schedule leads its years or ranges to its figures (`SERFF_CA` p283,
  `1653739079` p39), and those stay tables.

**Measured**, with the shipped build on all 2,078 pages, against `30820ba`: ParseBench tables
**0.5026 → 0.5066**, 22 pages up and none down (`Goldman Sachs 10-k` p79 0.62 → 0.96, `UNM.2007`
p51 0.41 → 0.68, `long-table` p1 0.48 → 0.71); visual grounding 0.5253 → 0.5258, 3 pages up and
none down; content, formatting and charts unchanged on every page; overall 44.67 → 44.76.
opendataloader-bench unchanged byte for byte in its Markdown, no table on a document without one.
On the tree-stripped gate documents 539 of the 542 tables are unchanged cell for cell, and the three
that `-v10` read off tables of contents (`nist-sp-800-161r1` p7 twice, `nist-sp-800-171r3` p8) are no
tables now: their page numbers stand apart, and the contents clause reads them as what they are.
Every bound of §4 holds.

**Measured and not used.** The rows above with no first-track clause (tables 0.5017, 7 pages down);
the leader cut opening a cell after every leader run (`JNPR` p50 0.40 → 0); contents read from
leaders alone, without a letter in the title (`SERFF_CA` p283 0.06 → 0, `1653739079` p39 down).

## 19. `whitespace-tracks-v12`: a label column written as one block (2026-10-08, decision #56)

**What `-v11` missed.** Told "Refused ruled grids", the ParseBench table pages that score nothing
were read for what refused their table. Where the ruled rule refused a grid the refusal was right: a
box of one column, a form whose merged cells its lines do not bound. But on seven pages this rule had
grown the whole table and refused it at its last guard (§7), its columns dividing into two groups
each written row by row — and the two groups were the label column and the rest. A spreadsheet's
export writes its labels as one block and then its values row by row, the order of a table beside a
column of text; §7 stated that cost when it shipped the guard, and decision #39 kept the guard until
a test told such a label column from a column of text.

**The change.** The guard stands aside where the two groups are the first column and the rest, and
the first column holds a cell in every row, each shorter than a line of prose (thirty characters, as
the header band counts one). A column of text runs its lines long, and a label column names every
row. Two groups of several columns each, or a first column with a row left empty or a line of prose
in it, are still two flows.

**Measured**, with the shipped build on all 2,078 pages, against `9d47dcb`: ParseBench tables
**0.5066 → 0.5128**, 7 pages up and none down (`SERFF_CA` p1377 0 → 0.49; `BRWS` p987, p990, p1017
and p1028 0 → 0.45–0.48; `JNPR.2010` p167 0 → 0.44; `BRWS` p953 0 → 0.29); content, formatting,
charts and visual grounding unchanged on every page; overall 44.76 → 44.89. On opendataloader-bench
one document moved, `01030000000180`, whose revision history comes back as a table (TEDS 0 → 0.91,
NID 0.91 → 0.97, MHS 0.91 → 0.96): TEDS 0.5122 → 0.5339, NID 0.8843 → 0.8846, MHS 0.5454 → 0.5459,
and no table on a document without one. On the tree-stripped gate documents all 539 tables are
unchanged cell for cell, and the heading bounds read as under `-v11` on all 11 documents. Every bound
of §4 holds.

## 20. `whitespace-tracks-v13`: a header's last line read as the first row (2026-10-09, decision #58)

**What `-v12` missed.** Told "Table headers, round 4", the ParseBench tables whose header text lies
just above ours and that the scorer matched on no column were read again — 122 of them, the band
stopping for many reasons, none of them most. One pattern ran across them instead: a header set on
two lines whose lower line has a cell on every column opens the table itself — `Shares` and
`Exercise Price` under `Number of` and `Weighted Average` (`Home Depot 10-k` p71), `Years`,
`Incurred Loss` and `Incurred Count` under `BI Earned Car` and the rest (`BRWS` filings), `December
31,` under `Year Ending` (`Kimco` p41) — and the band above takes only the upper line. The header
row read `Number of` where the column is `Number of Shares`, and the lower line stood as the first
row of data. Of the tables the scorer matched on no column, 31 had a first row so made and would
match once it joined the header.

**The change.** Where the band names more than half the tracks on its own, a first row joins the
header row — each column's lines top to bottom — when a column of the rows below holds a digit in
half its rows or more and, on every such column, its cell holds no digit, runs shorter than a line
of prose and repeats no value of the column. A first row saying one word in
three cells or more past the first — `NA` across every column — is a row of placeholders and stays
a row.

**Measured**, with the shipped build on all 2,078 pages, against `d47784c`: ParseBench tables
**0.5128 → 0.5280**, 31 pages up and one down (`BRWS` p1017, p1028, p1087 and p938 0.45–0.49 → 1.0,
`Goldman Sachs 10-k` p1 0.45 → 0.97, `USPS 10-k` p49 0.43 → 0.82; `FBLB` p106 0.489 → 0.477, whose
band already set its year headings a column off); content, formatting, charts and visual grounding
unchanged on every page; overall 45.17 → 45.48. opendataloader-bench unchanged, its Markdown byte for
byte, no table on a document without one. The gate documents' 539 tables are unchanged cell for cell,
and the heading bounds read as before on all 11 documents. Every bound of §4 holds.

**Measured and not used.** The first row joining under any band, the band's naming more than half
the tracks not asked (tables 0.5287, 44 up and 11 down: a caption — `Exhibit V`, a surcharge's name —
over a single-line header read into it, `SERFF_TX` p455 and `BRWS` p875 1.0 → 0.79); no guard for
placeholders (`SERFF_TX` p1036 0.72 → 0.70, a row of `NA` read as a header line); the placeholder test
over the columns of numbers alone (`BRWS` p938 and p1028 back to 0.49 and 0.46: four columns ending on
`Relativity`, a header's last line, said one word).

## 21. `whitespace-tracks-v14`: two flows of numbers side by side (2026-10-10, decision #60)

**What `-v13` missed.** Told "Tables never found", the 52 ParseBench table pages that got no table
were read for why, page by page, with a scratch build naming where each candidate stopped and what
refused it. Six documents are refused outright — the `Apple Def 14a` pages draw every glyph from a
CID-keyed CFF program under `Adobe-Identity-0`, which names none — and four are scans. On the other
42 a rule found a candidate and refused it, and the reasons were many and each small: a sparse grid
whose rows fill different columns of a header of 28 days (`synthetic_invoice`), header names set
closer than an em and read as one cell (`HDHP 3000HDHP 5000`, `SERFF_CA` p96), ruled grids with a
boundary not traced end to end, two-row fragments of tables stopped by a line off their tracks. One
shape recurred and was this rule's own refusal: two tables set side by side — a schedule's two
panels (`fqr-retail-blackrock…` p4 and p8, `Security | Shares | Value` twice), a two-column page's
tables level with each other (`Goldman Sachs 10-k` p84) — written one panel and then the other.
Each panel is written row by row and the whole is not, the shape §7 names two flows, a table beside
a column of text, and refuses.

**The change.** Where a candidate divides into two flows of two columns or more, each written row
by row and holding a column of numbers none of which ends in dot leaders, with no column of running
text, each flow is read on its own: the page from the last table's end down, cut at the gutter
between them. Neither flow is text, so the refusal's reason is absent; each side then stands or
falls by every clause of this rule on its own, its header band included. §10 measured accepting
such flows as one table and refused it on bound 3 — a property-facts block beside a tenant table,
two columns of a contents page; this reads them as two, and a contents list's page numbers, drawn
with leaders, are no column of values.

**Measured**, with the shipped build on all 2,078 pages, against `81d6f75`: ParseBench tables
**0.5280 → 0.5312**, 6 pages up and none down (`Goldman Sachs 10-k` p84 0.07 → 0.72,
`fqr-retail-blackrock…` p8 0 → 0.43 and p4 0 → 0.33, `synthetic_duplicate_tables` 0.21 → 0.36,
`Goldman Sachs 10-k` p118 0.32 → 0.35); visual grounding 0.5266 → 0.5268, 2 pages up and none
down; content, formatting and charts unchanged on every page; overall 45.53 → 45.60.
opendataloader-bench unchanged, its Markdown byte for byte, no table on a document without one. The
gate documents' 539 tables are unchanged cell for cell, and the heading bounds read as before on all
11 documents. Every bound of §4 holds.

**Measured and not used.**

- **A line of nothing but spaces read as no line** where the lines around it stand within a row and
  a half's pitch — the spacer a producer draws between rows at a size of its own, which ends a table
  at a line of no cells (`CINF` p93 0.11 → 0.63; tables +0.0014). It also let a director's biography
  be read as a three-by-three table of prose (`pdf_d47bf4ce95f6` p71, visual grounding 0.61 → 0.52),
  carried a header band past a spacer into a spanning header (`01030000000064`, TEDS 1.0 → 0.96), and
  grew and merged the two-column lists of `nist-sp-800-53Ar5`. Read as no line at any distance, it
  also merged two tables set an empty line apart (`SERFF_CA` p2005 0.67 → 0.11,
  `IBM_Annual_Report_2018` p17 0.69 → 0.33).
- **Each flow read only to the candidate's last line**: a side whose table runs on below where the
  other's ended the candidate was cut in two (`CSR-2024-25-Full-Report` p20, visual grounding 0.65 →
  0.59; `Goldman Sachs 10-k` p118 0.32 → 0.23).
- **Numbers drawn with dot leaders taken for values**: a contents list set in two panels,
  `07.... | About Marico`, read as two tables (`Marico_Annual_Report_FY24` p4, visual grounding
  0.74 → 0.64 in both its copies).
- **The candidate's rows split at the gutter**, without reading each side's own lines: neither
  table kept its header (tables +0.0013, `Goldman Sachs 10-k` p85 0.80 → 0.62).
- **Two columns, labels beside numbers, waiving the row order as three do**: tables +0.0019, 5 pages
  up and none down, but a chart's labels beside its values were read as a table before the chart
  rule could read them (`us-global-outsourcing-survey-2024-report` p13, charts 0.6 → 0.2).
- **Two flows tested before a reach past the pitch is given up**: no page moved.

**Still not read.** A sparse grid whose rows fill different columns of their header
(`synthetic_invoice`); header names set closer than an em (`SERFF_CA` p96); ruled grids whose
lattice is not traced end to end, which `ruled-rects-v12` refuses by design; two-row fragments of
tables stopped by a line off their tracks; `SERFF_TX` p1124's two panels of ages and rates, each a
two-column candidate whose first column, numbers of up to three digits, reads as a list's labels;
the six documents whose fonts name no glyph, and the four scans.

## 22. `whitespace-tracks-v15`: a header further off its table (2026-10-15, decision #69)

**What `-v14` missed.** Told "Tables: census round", the ParseBench table loss was read by where
it falls: of the 0.469 lost, half the table-record score's share is tables whose records fail, and
for 148 of those the ground truth's column headers sit in our text just above our table, outside it
— 131 of them this rule's. A scratch build naming where each header band stopped found the stops
many and each small: the first line further above the table than the band's reach (47), a cell long
enough to read as prose or repeating its column's value (38), a line whose cells sit on no track
(22), a group header spanning columns (18), columns merged under it (8). Told "Header too far
above", the reach was measured.

**The change.** The band's first line may stand two and a half rows' pitch above the table —
three ems — where `-v7` allowed two; the lines above it still climb a row and a half at most. A rate
table's `CLASS CODE`, `RATE` and `MIN. PREM. L/C CODE`, set off its rows by a rule and its padding,
were bold paragraphs over a table headed by its first row of figures, and are its header.

**Measured**, with the shipped build on all 2,078 pages, against `fc9022c`: ParseBench tables
**0.5313 → 0.5326**, 5 pages up and none down (`SERFF_CA_random_pages 1` p316 0.08 → 0.66, three
pages of `myco hierarchical table header`); content, formatting, charts and visual grounding
unchanged on every page; overall 46.81 → 46.83. opendataloader-bench unchanged, no table on a
document without one, every cell its runs' text; the gate documents' 539 tables unchanged cell for
cell. Every bound of §4 holds. **Measured and not used**: a reach of three rows' pitch and of four
(0.5324 each: `xl-re-europe-se-sfcr-2024` p19 0.40 → 0.23, its title read as a header); any
line of the band reaching four ems where its cells sit one to a track clear of their neighbours and
name more than half the tracks (0.5312, three pages down).


## 23. `ruled-rects-v13`: a table open at its sides (2026-10-16, decision #70)

**What `ruled-rects-v12` missed.** Every score's remaining loss was read again by cause, and the
one sizable pool left was ruled tables. PyMuPDF's line-based table finder, run out of tree as an
instrument (decision #14), was scored in our place on each table page: it scores higher than ours
on 96 of the 503, and the better of the two on each page would read 0.611 against 0.533. Of that
gap, 0.045 lies on the 169 pages where the ruled rule refused a drawn grid for a line not traced end
to end, and a scratch build naming which clause refused each grid found an outer line the largest
share (65 pages, 0.023): a table ruled across its rows and between its columns, but never down its
sides.

**The change.** Two clauses, and neither supplies a line:

- **An outer line is drawn across a row its rules close.** Where the rules above and below a row both
  run out to where the side would be, the grid is open there, not undrawn; a row whose rule stops
  short of the side stays undrawn, and the grid is refused as before. For a grid traced whole only:
  a grid read through merged cells keeps its sides as `-v12` asked them.
- **A rule another rectangle ends on part-way along it is no underline.** Closing the sides alone
  moved one page: such a table's top and bottom borders meet nothing at their ends, and `-v12`'s
  decoration clause left them out of the group, so its first and last rows had no rule to be closed
  by. Its column rules end on them; nothing ends on an underline.

**Measured**, with the shipped build on all 2,078 pages, against `28a9a17`: ParseBench tables
**0.5326 → 0.5405**, 7 pages up and none down (six pages of `1657221585`, 0.00–0.63 → 0.84–0.97,
and `SERFF_TX_random_pages 1` p783 0.50 → 1.00); content, formatting, charts and visual grounding
unchanged on every page; overall 46.83 → 46.99. opendataloader-bench unchanged, no table on a
document without one, every cell its runs' text; on the gate documents with their trees stripped,
539 tables unchanged cell for cell and two new, `nist-sp-800-161r1`'s procurement table on p53 and
its continuation on p54, both open at their sides. Every bound of §4 holds. **Measured and not
used**: closing the sides of a grid read through merged cells too — no ParseBench page more, and
opendataloader-bench `01030000000064` TEDS 1.00 → 0.81, its banded rows drawing no column line
across their shading and reading as merged cells; taking the grid's bounding box as its sides,
whatever its rules reach (0.5398: 6 pages up and 5 down, `BRWS-134565917` p953 0.66 → 0.02).

**Still not read** in the same pool: an outer line beside a column some rows lack (`SERFF_CA` p2561);
ink beyond the table on its side (`FBLB-134215544` p115); a merged first column along an open side
(`sizingchart` p1, p2); a grid accepted through its merges and then refused for a column holding no
letter or digit (13 pages, 0.005); grids the instrument reads better that `-v13` reads only in part
(136 pages, 0.016).

## 24. A run placed by its first glyph (2026-10-16, decision #71)

**What `ruled-rects-v13` still misread.** Of the ruled tables accepted after §23 that the line-based
instrument reads better, several had our shape and half the score, their text one cell off: a page
that sets a word apart by widening the space before it (`Tw`) draws ` None` from where the figure
before it ended, so the run's origin lies in the column before and its ink in its own, and
`SERFF_CA_random_pages 1` p1800 read `12/31/2008 Non` | `e` where the truth reads `12/31/2008` |
`None`.

**The change**, folded into `ruled-rects-v13` before any release carried it: the ruled rule places a
run by its first inked character — its origin moved past its leading whitespace by the pen's own
advances, where the run's travel runs forward along the page's x (as decision #61 reads it) and
its codes are its characters one for one; by its origin otherwise. The run's locator is untouched,
and the stroke-ruled and alignment rules read origins as before: none of the pages gained holds
their tables.

**Measured**, with the shipped build against `4feeb99`: ParseBench tables **0.5405 → 0.5444**,
9 pages up and none down (`SERFF_CA_random_pages 1` p1800 0.35 → 1.00, `DS5795A-06` p13 0.35 →
0.85); content, formatting, charts and visual grounding unchanged on every page; overall 46.99 →
47.07. opendataloader-bench unchanged, no table on a document without one, every cell its runs'
text; the gate documents' 541 tables unchanged cell for cell. Every bound of §4 holds. **Measured
and not used**: the whitespace rule's runs placed the same way, their boxes starting at the first
glyph too (+0.0005, 4 pages down). **Still not read**: the same widened space inside a run
(`683.0 8.8`, a header's `rage ELR*`), which straddles two cells — 377 such runs on 24 table pages.

## 25. `stroke-ruled-v2`: rows ruled in single strokes (2026-10-16, decision #72)

**What `stroke-ruled-v1` missed.** Of the table pages where we emit nothing and the line-based
instrument reads a table, `Goldman Sachs 10-k` pages 411, 432 and 433 draw a box of single
full-width strokes divided by vertical ones. `-v1`'s second step asks each row of rules for two or
more abutting segments, so no band formed and the page reported no candidate; the rectangle rule
never reads stroked lines.

**The change.** A row drawn as one stroke is a rule-row. A band's columns are also the vertical
strokes run across the whole of it, strictly between its ends — a stroke crossing only part of the
band divides nothing, and a lone underline still bounds one column, under the 2 × 2 floor. And a
band one of whose rows is a single stroke stands only where:

- **it holds no form field's widget** — a form's boxes are drawn so (a W-9's address boxes read as
  a table on the gate documents without this clause);
- **no ruled row of it holds rows the page did not rule** — the ruled rule's own clause, now shared
  as `tables::rows_not_ruled`: `SERFF_CA_random_pages 1` p513 rules its header and first row and
  sets twenty-two more below, unruled, and read as a band its second row held all of them;
- **no line of text set on two or more of its columns, three runs to a column at most, stands
  within a row's height above or below it** — a table whose rules stop before its rows do, which
  the whitespace rule reads whole; a paragraph's line drawn glyph by glyph is no such row.

Each is a declared refusal, and a refused band moves no table id.

**Measured**, with the shipped build against `fe62c64`: ParseBench tables **0.5444 → 0.5506**, 4
pages up and none down (`Goldman Sachs 10-k` p411 and p432 and `Layout with Boxes and text` p1, 0.00
→ 1.00; `tabular_2` p2 0.12 → 0.22); visual grounding 0.5575 → 0.5577; content, formatting and
charts unchanged on every page; overall 47.07 → 47.20. opendataloader-bench NID 0.8838 → 0.8849
and TEDS 0.5301 → 0.5426, one document up each, and `01030000000182`'s heading score 0.5027 →
0.5025, the trade the owner took; no table on a document without one, every cell its runs' text;
the gate documents' 541 tables unchanged cell for cell. **Measured and not used**: the band without
step 8 (4 pages down: heads-only ruled tables reading their ruled rows alone) and without its form
clause. **Still not read**: `Goldman Sachs 10-k` p433, whose two wrapped paragraphs side by side
read as rows the page did not rule.

## 26. A box behind the page, and tables stacked on their own columns (2026-10-16, decision #73)

**What `ruled-rects-v13` missed.** Two shapes, both of the page's lattice.

- **A box painted behind the whole page.** The face test leaves out the grid's own border — a
  rectangle covering every face is no evidence those faces were drawn — but it counted a
  rectangle's span in the page's bands, not in the grid's faces. A box behind the whole page spans
  more bands than a grid drawn in rules keeps, so it was no border: it covered every face, and the
  grid then took its cells from the rectangles alone, which for a grid of rules are none.
  `Victoria Secret 10-k` p1 draws its cover's 2 × 3 table of securities so, and read no table.
- **Tables stacked on their own columns.** The page's lattice is every rectangle's edges at once,
  and band selection drops the whitespace between two tables one above the other: two tables drawn
  on different columns read as one grid whose cells span columns only the other drew.
  `FBLB-134215544` p6, a rate table above a schedule, read as one 9 × 10.

**The change.** A rectangle spanning every face of the grid is its border however far past the
grid it reaches: grid faces are counted, as the test's own executable spec
(`tests::the_coverage_grid_is_the_per_pair_scan_by_another_route`) always stated it. And where the
page lattice's rows break at whitespace into blocks, two neighbouring ones each drawing a column
line the other does not, the page's lattice is refused and its rectangles read group by group; the
refusal, `tables stacked on their own columns`, is the page's only where no group's grid stands. A
block's lines are the edges of the rectangles lying within its rows, and a block drawing a subset of
its neighbour's lines is no other table: a heading or total row spanning the columns, rows drawn
apart on one table's columns. Asked of the page's lattice only: a group is one table's rectangles or
none's, and the group pass is the page's last reading.

**Measured**, with the shipped build against the #72 tree: ParseBench tables **0.5506 → 0.5555**, 6
pages up and 1 down (`Victoria Secret 10-k` p1 0.00 → 1.00, `JNPR.2011.page_82` 0.05 → 0.72,
`FBLB-134215544` p6 0.12 → 0.70, `BRWS-134565917` p6 and `SERFF_TX_random_pages 1` p649 0.13 →
0.24, `SERFF_TX_random_pages 1` p650 0.00 → 0.03); content, formatting, charts and visual grounding
unchanged on every page; overall 47.20 → 47.30. opendataloader-bench NID 0.8849 → 0.8874 and TEDS
0.5426 → 0.5784, three documents up each and none down (`01030000000081`, `083` and `127`, TEDS
1.00 each); headings unchanged; no table on a document without one, every cell its runs' text; the
gate documents' 541 tables unchanged cell for cell. **The trade the owner took**: `Coca Cola 10-k`
p107 0.095 → 0.082 — its upper table, shaded in full-width bands, had been divided only by the
lower table's column lines, and on its own divides none. **Still not read**: the upper tables of
`BRWS-134565917` p6 and `SERFF_TX_random_pages 1` p649, whose header sits above a single ruled row.

## 27. A header set above a ruled table's top rule (2026-10-16, decision #74)

**What `ruled-rects-v13` missed.** A table whose rules start under its header: the grid the rule
reads begins at the first row of values, the header stands above it as loose lines, and a reader
keying records by the header finds none. `SERFF_TX_random_pages 1` p1 read its schedule's first
filing as the header, and the tables #73 read apart (`FBLB-134215544` p6, `BRWS-134565917` p6)
each lost one so.

**The change.** The lines just above a ruled table's top rule are its first row where every clause
holds:

- **the document declares no structure** — the inference reads the text's alignment, as the
  whitespace rule does, and a tagged document says what its header is;
- **the grid's own first row is no header**: no word over a column whose other cells hold numbers,
  most of them. Six `BRWS-134565917` rate tables are headed inside their rules and carry a title
  above, and the census's first reading, without this clause, set the title over each (1.00 →
  0.50);
- **the lines stand within two and a half ems of the rule, three at most, with no further line
  within a line's pitch above them** — prose over a narrow table runs on upward;
- **no table holds them, each word lies inside one column, and they label two columns or more** —
  a word drawn glyph by glyph is one, so a `Proposed` across a column line reads as no header.

Its cells span the columns from the header's ink to the rule and hold its runs; nothing else
changes.

**Measured**, with the shipped build against `a23544a`: ParseBench tables **0.5555 → 0.5601**, 8
pages up and none down (`SERFF_TX_random_pages 1` p1 0.45 → 1.00, `FBLB-134215544` p10 0.40 →
1.00 and p6 0.70 → 1.00, `SERFF_TX_random_pages 1` p649 and `BRWS-134565917` p6 0.24 → 0.50,
`Coca Cola 10-k` p68 0.41 → 0.62); content, formatting, charts and visual grounding unchanged on
every page; overall 47.30 → 47.39. opendataloader-bench NID 0.8874 → 0.8876 and TEDS 0.5784 →
0.5827, two documents up each and none down; one heading score up; no table on a document without
one, every cell its runs' text; the gate documents' 541 tables unchanged cell for cell. **Not
read**: stroke-ruled tables' headers (one page, +0.01, left out).

## 28. A rule drawn up to three points thick (2026-10-17, decision #75)

**What `ruled-rects-v13` missed.** A rule thicker than `LATTICE_TOLERANCE`'s point and a half
has two edges that do not fold into one lattice line, so between them it bounded a sliver of a
column or row that nothing else draws, and the grid was refused for it — or split.
`SERFF_CA_random_pages 1` p2747 and p965 draw their tables in two-point rules.

**The change.** Three clauses, each its own:

- **A rectangle thin on one axis, past the tolerance and up to three points, and longer on the
  other is a rule, read as the one line along its middle** (`tables::one_line`, before the page's
  lattice is built).
- **A grid no cell of which is narrower than it has no columns**, and is no candidate — as
  `Lattice::divided_on_both_axes` decides for a stack it never divided. `SERFF_TX_random_pages 1`
  p398, with its thick rules read as lines, was a 5 × 10 whose every cell spanned all ten
  columns: full-width boxes across rules that bound no cell of their own. The whitespace rule
  reads it whole (1.00).
- **A ruled row's cells sharing three baselines or more hold rows the page did not rule**
  (`tables::rows_not_ruled`, shared with `stroke-ruled-v2`), where it asked four in five of the
  fewer cell's. `SERFF_TX_random_pages 1` p414 rules its vision plans' headers and leaves their
  rows unruled, some empty in one column; its cells shared five of seven baselines and read as
  one row.

**Measured**, with the shipped build against `9d4e9a5`: ParseBench tables **0.5601 → 0.5631**, 3
pages up and none down (`SERFF_CA_random_pages 1` p2747 0.00 → 0.83, p965 0.37 → 0.87, p2467
0.00 → 0.19); visual grounding 0.5577 → 0.5582 (`National Grid_ARA24` p12 0.38 → 0.63, a panel no
longer read as a ruled table); content, formatting and charts unchanged on every page; overall
47.39 → 47.46. opendataloader-bench unchanged; no table on a document without one, every cell its
runs' text; the gate documents' 541 tables unchanged cell for cell. **Measured and not used**:
the guard first offered — a cell spanning columns whose words sit in separate columns, each inside
one, an em or more apart — refused `FBLB-134215544` p106's year headers (`Year:` over Amount,
`2019` over %, 0.48 → 0.17) and, finding no one-column cell to measure columns by, missed p398.

## 29. A line drawn across no band, and a label beside rows (2026-10-17, decision #76)

**What `ruled-rects-v13` missed.** 29 table pages refuse a ruled grid for "a grid line the ink
does not trace", losing 0.046 of the table score between them. Read page by page for the clause
that refused each, two merged-cell clauses (`Lattice::merged_cells`) refused grids whose drawn
lines all stand:

- **A line drawn across none of the grid's bands** (clause 2). Most such lines are the edges of
  white fills — a cell's white background ending between two of the rows or columns the rules
  draw — and one is a rule beyond the grid in line with one inside it. `SERFF_TX_random_pages 1`
  p824 and `FBLB-134215544` p110 read no table at all for them.
- **A cell spanning rows that holds, in two of them, a line on the baseline of text beside it**
  (clause 4). `SERFF_CA_random_pages 1` p2905 sets its rate tables' label — "Preferred / 24 001 -
  36000 / miles" — on the first three of the 25 rows it spans.

**The change.**

- **A line the grid draws across none of its bands is no line of it** (`Lattice::build`): where
  the document declares no structure — as a group's decoration is left out only there — the grid
  is read again without it, and without each such line the next reading finds, and stands where
  every reading keeps the first one's outline. A loop, not a recursion: each pass drops a line no
  pass dropped before. Two guards, each found by measuring without it:
  - **The outline.** Dropping a line the grid's own rectangles end on unmaps them, and
    `SERFF_CA_random_pages 1` p2069 then lost its header and first row (0.94 → 0.49): its header
    rule is one `ruled-rects-v11` and `-v12` together drop, painted twice. A grid whose outline
    changes keeps the first reading's refusal.
  - **A white fill on a panel.** White painted on one of the grid's own panels is a gap a reader
    sees, not a line nothing drew. El País's front page parts its banner with one, and read
    without it the banner was a 2 × 2 table of a teaser and two empty cells (formatting 0.51 →
    0.14 on that page). It also keeps `tabular_2` p2's grey header refused, which the drop had
    read whole (tables 0.22 → 0.49) through its white separators.
- **A label whose text holds half the rows it spans or fewer is one cell** (clause 4): a column
  left unruled holds text down most of its rows. Across every refusal of clause 4 on ParseBench's
  table pages, p2905's label is the only cell holding text on half its rows or fewer.

**Measured**, with the shipped build against `3c845b4`: ParseBench tables **0.5631 → 0.5682**, 6
pages up and none down (`SERFF_TX_random_pages 1` p824 0.00 → 0.89, `SERFF_CA_random_pages 1`
p2905 0.17 → 1.00, `FBLB-134215544` p110 0.00 → 0.59, p112 0.20 → 0.34, p14 0.16 → 0.21,
`20250401_Axos_Bank_SFR_Correspondent_Rate_Sheet` p1 0.59 → 0.65); content, formatting, visual
grounding and charts unchanged on every page; overall 47.46 → 47.56. opendataloader-bench
unchanged; no table on a document without one, every cell its runs' text; the gate documents' 541
tables unchanged cell for cell. **Measured and not used**: an outer line missing across only a
grid's first or last band read as drawn — its pages failed next on another clause, and it moved
five others, two of them to fewer columns or merged tables; a fill repeating the fill beneath it
exactly read as one rectangle painted twice rather than an inset — it restores p2069's header rule
(0.94 → 1.00) but costs `Home Depot 10-k` p31 its contents box (0.39 → 0.17).

## 30. A grid that holds no text, and a chart's gridlines (2026-10-18, decision #79)

**What `stroke-ruled-v2` read that was no table.** Counting every table the engine emits on
ParseBench's chart pages for the post-#78 census, `stroke-ruled-v2` emitted 21 there and every one
was false: a chart's horizontal gridlines are rules each drawn as one stroke, divided by the
vertical stroke of its axis or frame, and so make a band step 8 lets stand. Thirteen held no text
at all — `MonthlyTreasuryStatement` pages draw a bar chart's grid with its labels outside it — and
eight held piles of a chart's own printed values (`GWR-2024` p27 read eight rows of a line chart's
numbers, every year's value of a band in one cell). Five more empty 2 × 2 grids stood on
`2023-Sappi-Annual-Integrated-Report` p2. And because the chart rules read only the
runs no table holds, a false grid also took the labels a chart rule would have read.

**The change, step 9 of the rule.**

- **A grid none of whose faces holds text is no table.** A face enclosing no run is still emitted
  empty where others hold text — `cfpb-home-loan-toolkit` p13's worksheet holds its labels in 24
  of its 28 cells — but rules with nothing written between them are ruling.
- **A band every rule of which but one at most carries a number set on it just beside the band is
  a chart's gridlines**: the number's baseline under its rule by a third of a row at most, its
  origin within two rows of the band's left or right end — where a value axis sets its tick labels.
  A table's text sits between its rules. Measured on every band the rule emits across ParseBench,
  opendataloader-bench and the gate documents: on a chart's gridlines every rule carries one, or
  all but one (6 of 6 to 11 of 11); anywhere else one rule of five at most
  (`cfpb-home-loan-toolkit` p25).
- Both are declared refusals, under `stroke-ruled-table-candidate-refused`.

**Measured**, with the shipped build against `1369974`: 25 grids gone on 14 pages — 18 that held
no text, 7 a value axis ruled — and none on any other page; visual grounding 0.5642 → 0.5644, one
page up (`(Web_version)_E-Government_Survey_2024` p81 0.5 → 0.6) and none down; tables, charts,
content and formatting unchanged on every page; overall 47.78 → 47.79. opendataloader-bench
unchanged; no table on a document without one, every cell its runs' text; the gate documents' 541
tables unchanged cell for cell. **Not freed**: the chart rules read none of the charts whose
labels the grids had held — line charts of three series (`GWR-2024`) and paired bars and points
(`cimquarterlychartbook` p15) are each their own reading. **Not caught**: `Consultancy-in-Spain`
p19's bar charts, whose gridlines carry no axis numbers, keep their grids.

## 31. A header set row by row, and years naming columns (2026-10-24, decision #96)

**What `-v15` missed.** Offered after #95, the owner chose "Table headers on several lines". Of the
ParseBench table pages whose grid our rules read right — GriTS 0.8 or more — 59 matched almost no
records (record match under 0.2), and on 50 of their tables the scorer matched no column at all.
The ground truth writes a column name wrapped onto two lines as one header cell — `Year Ending
December 31,` — where this rule read two rows, the upper the header and the lower a row of data.
Two shapes: a header whose every line names every column opens the table at its first line, each
line a row, and `-v13`'s clause reads only a first row under a band (`Kimco-Realty-2023` p41, a
rate filing's `Asset or revenue size` / `in Millions`); and a header's last line naming years —
`2024 | 2023` under `Fiscal` — failed `-v13`'s no-digit test (`Home Depot 10-k` p45, p57, p58,
`Goldman Sachs 10-k` p106, `IBM_Annual_Report_2018` p32).

**The change.** Two clauses, folded into `-v15`, which no release carries:

- **A header set row by row is one row.** The first two to four rows of a table, or the header a
  band made and the rows under it, that each hold a cell on every column repeating no value its
  column holds below them, read as a header's line as `-v13` reads one — no digit on a column of
  numbers, shorter than a line of prose, not one word said across the row — and sit closer to each
  other than the first row below sits to them, are one header row, each column's lines top to
  bottom. Each line is measured from where the one above it ends, a wrapped line from its last; the
  most such lines are taken. A header a band made that the table cannot be built with is none, and
  its lines stand as rows again, every one (`-v7`).
- **A header's line may name years**: two cells or more of it each a year and nothing else, 1900 to
  2099, over columns of numbers that hold none. A single year set beside words is still a value.

**Measured**, with the shipped build on every ParseBench group, against `f91cceb`: ParseBench
tables **0.5682 → 0.5740**, 8 pages up and none down (`Kimco-Realty-2023` p41 0.46 → 0.99,
`SERFF_CA_random_pages 1` p330 0.49 → 0.98, `SERFF_TX_random_pages 1` p301 0.24 → 0.80 — three
lines, `Issue` / `Age` / `(Male or Female)` — `Home Depot 10-k` p45 0.39 → 0.84, p57 0.49 → 0.87 and
p58 0.30 → 0.48, `Goldman Sachs 10-k` p106 0.40 → 0.59, `IBM_Annual_Report_2018` p32 0.15 → 0.28);
content, formatting, charts and visual grounding unchanged on every page; overall 49.78 → 49.90.
opendataloader-bench's 200 Markdown files byte-identical; no table on a document without one,
every cell its runs' text; the gate documents' 541 tables unchanged cell for cell. Every bound of
§4 holds. **Measured and not used**: the first row holding no value joined to its header in the
Markdown alone, whatever drew the table — 0.5722, 23 pages up and 22 down, rows of words in ruled
tables read as headers; a single year as a header's (0.5700: `SERFF_CA_random_pages 1` p2867's
`Calendar Year | 2015` row, 1.00 → 0.58); header lines with no spacing test (0.5712: `Coca Cola
10-k` p1's cover table, bold throughout, its first row of securities read into its header, 1.00 →
0.58); the block only where no band stands (0.5719); and no test of a repeated value
(`text_simple__clilogs`, a log's `COMMENT` lines read as a header, content faithfulness −0.003).

## 32. A band of abutting fills, one cell (2026-10-26, decision #100)

**What `ruled-rects-v13` missed.** Found while measuring #99: `1 timetable (1)` sets each
timetable's title — `Weekdays` at the band's left, `to The Bronx` at its right — on two fills of
one grey that abut with nothing drawn between them, and the grid read them as two cells, five and
eight stations wide. The ground truth reads one title over every station, and on p2, p6, p7 and
p27 the table scored 0.45 to 0.50. The owner chose "Title band of abutting fills".

**The change**, folded into `-v13`, which no release carries:

- **Two cells side by side are one** where they sit in one row and over the same rows, each holds
  text over columns the row under it divides — two of that row's cells or more start within each
  — each box is a rectangle a fill alone painted, the two of one colour (the one painted last) and
  abutting, and nothing else draws the edge they share: no stroked segment and no other painted
  rectangle runs along it over half their height, and no paint but those fills drew either
  rectangle. A band of three fills is one cell. The joined cell holds the cells' runs in the page's
  order, and the table's cross-check is taken again over the cells it then has.

**Measured**, with the shipped build on every ParseBench group, against `0d7a876`: ParseBench tables
**0.5783 → 0.5821**, 4 pages up and none down (`1 timetable (1)` p2 0.50 → 1.00, p6 0.49 → 0.87, p7
0.50 → 1.00, p27 0.45 → 1.00); content, formatting, charts and visual grounding unchanged on every
page; overall 50.09 → 50.16. Across ParseBench's 2,037 documents, opendataloader-bench's 200 and the
eight gate documents, those four bands — and p2's again in the layout group — are the only cells
joined. opendataloader-bench's 200 Markdown files byte-identical; no table on a document without
one, every cell its runs' text; the gate documents' 541 tables unchanged cell for cell. **Measured
and not used**: the first build, asking each half only to span two columns or more — 4 pages up and
3 down (tables 0.5820): a cash-flow statement striped row by row (`Home Depot 10-k` p47, 0.20 →
0.17) read 37 rows' labels and values as one cell each, and a rate filing (`SERFF_TX_random_pages 1`
p92, 0.26 → 0.24) and a segment table (`Coca Cola 10-k` p51, 0.114 → 0.109) the same. **Not
guarded**: group heads centred over their columns on one shading, with no line between them, would
join; none stands in the three corpora.

## 33. Tables stacked on one set of columns (2026-10-26, decision #101)

**What `ruled-rects-v13` missed.** The census after #100 found 147 of ParseBench's ground-truth
tables read as text, 40 of them where a ruled grid was refused for a line not traced end to end.
Read group by group (§13), several of those pages' grids were found and then left out by `-v8`'s
first clause, which reads three or more grids sharing their column lines as one table shaded in
bands: `AZ LIC Rate Tables 2.0.v2` p60 sets three rate tables — Forms LEM03, LEM04 and LEM05 — one
under another on the same columns, each boxed with its own title and whitespace between, and
`SERFF_CA_random_pages 1` p22 four such tables in one column of the page; every one was dropped.
Turning the clause off read them (+1.08 page-points), but opendataloader-bench `01030000000078`, the
table the clause was written for, fell (TEDS 0.5827 → 0.5756). The owner chose "Build P5, trade
taken".

**The change**, folded into `-v13`, which no release carries:

- **Three grids or more sharing their column lines are one table's bands only where a row of the
  table sits between a grid and the nearest of them above or below**: text no grid holds, set in the
  gap in two of their columns or more — a table shaded in bands sets its unshaded rows there.
  Whitespace, a caption in one column, spaces, or another table's cells between them make no row of
  theirs. Two such grids stand as before, whatever lies between them.

**Measured**, with the shipped build on every ParseBench group, against `f5fbcfe`: ParseBench tables
**0.5821 → 0.5833**, 2 pages up and 1 down (`SERFF_CA_random_pages 1` p22 0.16 → 0.55, `AZ LIC Rate
Tables 2.0.v2` p60 0.11 → 0.40; `FBLB-134215544` p46 0.61 → 0.52, a page of seven near-identical
tables one more of which is read as a ruled grid and which the scorer then pairs differently — a
trade the owner took); content, formatting, charts and visual grounding unchanged on every page;
overall 50.16 → 50.19. opendataloader-bench unchanged on every document, `01030000000078` included;
no table on a document without one, every cell its runs' text; on the gate documents read with their
trees stripped, 540 of 541 tables unchanged, one grown and one new (`nist-sp-800-171r3` p113 and
p105, ruled grids where the tagged original declares its tables). **Measured and not used**: the
clause dropped (+1.08 page-points, opendataloader-bench TEDS −0.007); the fourth clause dropped
(−0.81 page-points, 11 pages down: a row's shading drawn around a currency sign splits it again).
**Found and not built**: the other refusals of the 40 — outer lines left undrawn where a header or a
label column is set outside the rules, cells drawn as white fills on a ruled ground, sliver bands
from inset shading that the fourth clause rejects (`SERFF_CA_random_pages 1` p96, p1551) — each
needs a reading of its own; counting every outer line of a grid read through its merged cells as
drawn reads one more of their pages.

## 34. A header cell set over several columns (2026-11-06, decision #112)

**What `-v15` missed.** The census of every ParseBench ground-truth table on the 0.65.0 code put 183
tables in one class: the body read right, the records matching on no column or few, because the
header was left above the table, read in its body, or built wrong. A scratch build naming why the
band stopped found no one cause for the tables whose header lay above ours. One shape ran across
the tables whose header was misbuilt or read in the body, most of them multi-level: a column
group's head — `Non-Tobacco` over `Female | Male`, `Inception to Date` over three columns of
figures' names, `D` to `G` each between a pair of `Female | Male` — which the band stacked on its
nearest track (`-v7`), so that one column's name read `Female Non-Tobacco` and the next `Male`, or
which stopped the band as a line off every track and stood outside the table. The ground truth
writes it as a header cell spanning the columns it heads, and the scorer keys each column by the
group's head and its own name together.

**The change.** Over a header the band made, or a first row that reads as a header's line
(`-v13`'s test), each cell of the band's lines, bottom to top, and of the lines just above the
header — each within a row and a half's pitch of the line below it, the first over a first row
within two and a half — is read against the header's ink below it:

- **It heads the widest run of two tracks or more centred on it**, of the tracks whose ink lies
  nearer its middle than any other cell's of its line, the stub's heading aside: the run's ink holds
  the cell within a track's tolerance, and its middle lies within the cell, to a sixteenth of the
  run's width. Narrow heads between pairs each take their pair; `Benefit Period` over seven columns
  takes all seven, though the three at their middle share its middle.
- **It is a column's own line** where it sits on a track clear of its neighbours and is centred over
  that track's ink, flush with it left or right, or over a track with none — `Exhibit` over `No.`,
  `MIN.` over `PREM. L/C CODE` — though the run of three columns around it is centred on it too.
- **It is the table's title** where it stands alone on its line, centred on the whole table, the
  stub's column with it, within a track's tolerance; and the stub's column is never a group's.
- **A line above the header gives a head of every cell or none**, and the climb stops at the first
  that gives none; a head over the very columns of a head below it is that head's line above, and
  one over part of them is none, so the group row is one level.

The heads form the table's first row, each a cell spanning the tracks it heads and every other
track an empty cell; a head the band had stacked leaves the header cell it was in. A group row the
table cannot be built with is none. The HTML projection writes the two rows as the table's header
(decision #99); GFM cannot carry a span, so Markdown writes the head in its first column.

**Measured**, with the shipped build on every ParseBench group, on top of decision #113: ParseBench
tables **0.5965 → 0.6086**, 28 pages up and 1 down (`SERFF_CA_random_pages 1` p2104 0.54 → 0.99,
`SERFF_TX_random_pages 1` p43 0.55 → 1.00 and p865 0.55 → 0.99, `JNPR.2018` p212 0.59 → 0.99, each a
group row over a body unchanged cell for cell; `JNPR.2017.page_127` 0.68 → 0.82, the striped table
#113 reads whole; `VRSK.2018` p141 0.480 → 0.478, a table whose header lines and first figures the
band had already mixed); content, formatting, charts and visual grounding unchanged on every page;
overall 50.97 → 51.21. Alone on 0.65.0's code: tables 0.5875 → 0.5993, overall 50.79 → 51.02; of the
census's header class, 0.23 of its 2.05 points came back, on 25 of its 136 pages. 48 ParseBench
tables gain a group row, 40 on table pages. opendataloader-bench 0.7999, unchanged: the two tables
#113 made readable, `01030000000046` and `-047`, gain the group row their ground truth has, each head
reading only its last line, NID up and TEDS a little down on both (0.8962 → 0.8961, 0.7374 → 0.7304),
as Markdown cannot carry the span. No table on a document without one, every cell its runs' text; the
gate documents' 542 tables unchanged. **Measured and not used**, on 0.65.0's code: the heads without
the one-column and title clauses (tables 0.5955, 26 pages up and 14 down, each fall a column's name set
on two lines read as a group, `MIN.` over `PREM. L/C CODE`); the nearest-centred run rather than the
widest, which gave a head over seven columns only their middle three; the stub's heading as a rival,
which took a head's first column from it; an order test over each line's cells, which changed no
table. **Found and not built**: a second group row, for a head over heads, which needs the HTML
projection to write more than two header rows; a header left above the table, which the band still
stops short of for scattered reasons; column names set closer than an em, read as one cell.

## 35. A rule drawn in pieces at a thick rule crossing it (2026-11-06, decision #114)

**What `ruled-rects-v14` missed.** The census of the drawn tables ParseBench refuses or misreads,
82 tables at 1.64 overall points on 0.65.0's code, found its largest class misnamed: "a line not
traced end to end" (35 tables, 0.72 points) is the page's lattice refusing, and each table is lost
later, read group by group (§13), for one of a dozen reasons. One is a misreading rather than a
refusal the rule owes: a table whose rules are drawn in pieces that stop at the edges of a rule
about two points thick crossing them, as `SERFF_CA_random_pages 1` p96 (§33's sliver) and
`BRWS-134565917` p1420 draw theirs. A lattice line is folded from its first edge, so the thick
rule's two edges, the pieces' ends on them, stood as two lines a rule's width apart; the column
between them held nothing, and the grid was dropped for it (`-v8`'s fourth clause), or, read
through its merged cells, refused for the pieces' joint just past a band's end, counted against the
band beside it.

**The change**, folded into `-v14`, which no release carries:

- **In a group's lattice, a run of edges each within the tolerance of the next, spread wider than
  it and no wider than three points, is one line at its middle.** A run within the tolerance keeps
  its line at its first edge, so no other grid's text moves; the page's lattice, read whole and
  asked none of a group's tests, joins nothing.
- **A grid so joined is accepted by its lines alone**, never by every face being covered: joined,
  the slivers between a page's panels no longer keep the panels from covering every face.
- **Each band of a grid read through its merged cells is asked only of the ink within it**, so a
  joint just past a band's end is no gap in it.

**Measured**, with the shipped build on every ParseBench group, against `06abfed`: ParseBench tables
**0.6086 → 0.6141**, 8 pages up and none down (`SERFF_CA_random_pages 1` p96 and p995 0 → 1.00,
`SERFF_TX_random_pages 1` p847 0.50 → 0.95, read as its ruled grid, header and all, where the
whitespace rule had read it, `BRWS-134565917` p1420 0.72 →
0.97 with two more of its tables found, and four pages whose tables lose a sliver row of empty
cells); content, formatting, charts and visual grounding unchanged on every page; overall 51.21 →
51.32. Of the census's 0.72 points, 0.05 came back. opendataloader-bench's 200 Markdown files
byte-identical; no table on a document without one, every cell its runs' text. On the gate
documents read with their trees stripped, 540 of 542 tables unchanged: `nist-sp-800-218`'s
practices table is read on each of the 15 pages it runs over, 72 rows as its tagged original
declares, and `nist-sp-800-161r1`'s withdrawal notice as the one 19 × 2 table its tagged original
declares, where two of its blocks were read apart; read with their trees, every one is
byte-identical. **Measured and not used**: joining at the page's lattice too, which skips a group's
tests (−0.055 points: `SERFF_CA_random_pages 1` p2538 1.00 → 0.05, `SERFF_TX_random_pages 1` p1299
1.00 → 0.28); a joined grid accepted by its faces as well, which read `National Grid` ARA24 p12's six
photo panels as an 18 × 7 table; every run's line moved to its middle, which moved a run on
`BRWS-134565917` p838; an outer line left undrawn across bands that hold no text (+0.03 points, one
page up, its table an empty bottom row longer). **Found and not built**: the rest of the census's
class — outer sides left open by white rows, a borderless label column or the page's edge; a label
column unruled between rows its values rule; white fills set outside a black grid; a page frame
touching its tables; body rows a box leaves unruled — each needs a reading of its own, and most of
them the owner's say.

## 36. Two tables drawn side by side, and a line of years under rows (2026-11-07, decision #115)

**What `whitespace-tracks-v16` missed.** The census of the two largest classes left in ParseBench's
tables, on `f27bfe8`, put 85 ground-truth tables, 0.62 overall points, in "run together with a
neighbour". 19 are no merge: their cells sit in none of our tables, and the classifier matched the
words they share. Of the rest, 54 stand side by side and 12 stacked, and the scorer forgives none
of them: it splits a predicted table itself only on its 23 flagged pages, where the page holds more
ground-truth tables than predicted and our header repeats with a period that divides the columns.
The cause is this rule's: it builds each line across the whole page, `grow` takes the first line's
cells as tracks and reads no ink, and `two_tables` (`-v14`) cuts only a candidate that did not
stand. A filing that boxes two schedules side by side and writes each row across both
(`FBLB-134215544` p113, p14 and p15, `SERFF_TX_random_pages 1` p1057) stood as one table of both
their columns; a statement that stacks a table per period under its years (`Apple 10-k` p51) ran
the second into the first, its heads a sparse row.

**The change**, folded into `-v16`, which no release carries:

- **A table that stood is cut where the page draws each side its own ink**: the page's horizontal
  ink — stroked rules, and the top and bottom of each rectangle painted in a colour of its own —
  ending in the gap between two tracks and starting in it again, each side's spanning its two
  tracks beside the gap and out from it, closing that side's last row and standing an em or more
  above it, and none crossing the gap from an em above the first row down. Each side is read on its
  own, from the last table's end down to the two's last line, and inside the rows the two stood as
  it is asked no row order of its own: the table they stood as had it, or the grid's waiver.
- **A line of two years or more set off below rows of data ends the table**: a row and a half's
  pitch or more below rows of which one past the first holds a digit. The rows under it read as a
  table, the line its header (`-v15`'s years, decision #96).

**Measured**, with the shipped build on every ParseBench group, against `f27bfe8`: ParseBench tables
**0.6141 → 0.6188**, 8 pages up and 1 down (`FBLB-134215544` p113 0.26 → 0.76, six of its tables
read apart and two more found; `Apple 10-k` p51 0.22 → 0.65, its two years' tables;
`FBLB-134215544` p14 0.21 → 0.62 and p15 0.27 → 0.70; `SERFF_TX_random_pages 1` p1057 0.33 → 0.58,
two tables of 49 rows each; down, `SERFF_TX_random_pages 1` p173 0.47 → 0.45, whose "Projected"
table the page draws as two boxes and the ground truth reads as one); visual grounding 0.5912 →
0.5915; content, formatting and charts unchanged on every page; overall 51.32 → 51.42. Of the
class's 0.62 points, 0.15 came back. opendataloader-bench's 200 Markdown files byte-identical; no
table on a document without one, every cell its runs' text;
the gate documents' 556 tables unchanged. **Measured and not used**: the cut without its closing-row
test, which cut tables whose column groups' heads are boxed (`SERFF_CA_random_pages 1` p1492, p2443,
p1131); a side read on below the two's last line, which lost `FBLB-134215544` p15's tables; the
side's ink read from four ems above the first row for the crossing as well, which let section bars
keep `FBLB-134215544`'s tables together; a header said again ending the table, which moved 33 pages
and dropped whole tables (`SERFF_CA_random_pages 1` p917, p1869, p2402). **Found and not built**:
two tables side by side with only whitespace between them (10 tables, 0.09 points) — a call on
what may part a table the page does not divide; tables stacked under a section label or nothing (0.05); and
two boxes side by side read by the ruled rule as one grid of giant cells (0.05), whose fix puts a
perfect table on `walmart` p27 at risk.

## 37. A currency sign set alone after a figure (2026-11-08, decision #116)

**What `whitespace-tracks-v16` missed.** A line's cells part at gaps wider than an em, and a sign
set alone joins the cell after it (`join_currency_signs`, `-v11`). A statement set in close columns
sets the next column's `$` within an em of the last figure, so the figure's cell took it: `(692) $`
one cell, `1,105` the next without its sign. Where the stuck sign carried a cell across the next
column's track, the row no longer fit and the table ended there: `Goldman Sachs 10-k` p74 read as
four tables, `USPS 10-k` p36 as two; where it did not, the row stood with its signs on the wrong
amounts. The census of tables cut apart (§36's companion, 52 tables, 0.87 overall points on
`f27bfe8`) found these among them.

**The change**, folded into `-v16`, which no release carries: in a line that sets its signs before
its figures — the first of its runs that is a sign set alone or a number opens with a sign — a sign
set alone within an em after a run ending in a digit, `%` or `)` opens a cell of its own, which
`join_currency_signs` then joins to the amount after it. A line that sets its signs after its
figures (`692 €`) is read as before, and so is a sign after a word (`US $`).

**Measured**, with the shipped build on every ParseBench group, after #115: ParseBench tables
**0.6188 → 0.6224**, 19 pages up and 1 down (`Goldman Sachs 10-k` p74 0.58 → 0.87, its four tables
one again; `USPS 10-k` p36 0.62 → 0.90; `Apple 10-k` p50 0.78 → 0.96, p25 0.85 → 0.98, p26 0.87 →
1.00; `Coca Cola 10-k` p107 0.74 → 0.88; down, `Goldman Sachs 10-k` p94 0.307 → 0.301); content,
formatting, charts and visual grounding unchanged on every page; overall 51.42 → 51.49.
opendataloader-bench's 200 Markdown files byte-identical; no table on a document without one, every
cell its runs' text; the gate documents' 556 tables unchanged. **Found and not built**: p94's labels
set each glyph as a run of its own, so the `1` of `CET1 capital` and `Tier 1 capital` is the first
number its line holds, and those rows keep their cells while `Total capital`, whose label holds no
digit, is read anew, no longer fits their columns and opens a table of its own. Reading a line's
first figure from its cells rather than its runs would read all four.

## 38. A ruled row holding rows the page did not rule, and a figure under a figure (2026-11-08, decision #117)

**What `ruled-rects-v14` missed.** The ruled rule reads a page's rectangles as one lattice first,
and each group of rectangles that touch only where that lattice is refused. A group's grid stands
only where no ruled row of it holds rows the page did not rule — every cell of the row holding text
holding three lines or more on baselines its neighbours share (`standing`, clause 2) — but the
page's lattice was never asked. `SERFF_CA_random_pages 1` p46 boxes seven panels of class codes and
their factors, a header row and one body cell per column: read whole, its body was seven cells,
each a panel's codes and factors run together. `SERFF_TX_random_pages 1` p650 boxes a rate
table's header and its body the same way, and frames drawn round a page of prose
(`signify-annual-report-2021` p22) read as a grid of their paragraphs.

**The change**, folded into `-v14`, which no release carries: the page's lattice is refused,
`RuledRefusal::RowsNotRuled`, where a ruled row of it holds rows the page did not rule — its first
row asked only where no row under it holds text, since a header's names wrap onto shared baselines
over rows of figures, while a frame's one row of prose is asked whole. The page is then read group
by group as for `RowsUndrawn` (decision #113): a grid a group draws on its own stands
(`Apple_Environmental_Progress_Report_2024` p97's table, inside a frame round the page), and the
text under no grid is left to the rules after this one, which read its rows. Where no group's grid
stands the page records the refusal; the lattice is read on a trial allocator, so a refused grid
takes no table id.

**What `whitespace-tracks-v16` missed.** A line with no cell in a table's first column is read as
the wrap of the row above unless it stands a row and a half's pitch or more below that row's first
line. A statement that sets its stub once over a group of rows read the group's later lines into
its first row: `Apple 10-k` p45's `Other current liabilities` and `Other non-current liabilities`,
an amount beside each, one row with `$ 1,579 10,911` in one cell. **The change**: a line of two
cells or more that sets a number, not a year, under a number of the row above opens a row of its
own. A year under a number is a heading's (`Apple 10-k` p50's stacked tables stay apart), a line of
one cell a margin's line number as often as a row, and a number under a word still a wrap.

**Measured**, with the shipped build alone on `6be3031`: ParseBench tables **0.6224 → 0.6326**, 24
pages up and 5 down (`SERFF_CA_random_pages 1` p46 0.01 → 1.00, `SERFF_TX_random_pages 1` p650
0.03 → 0.83, `SERFF_CA_random_pages 1` p106 0.00 → 0.66 and p168 0.20 → 0.85, `synthetic_invoice`
p2 0.01 → 0.35; down, `Apple 10-k` p45 0.74 → 0.66 — its rows now split, a label set 3.2 ems below
them breaks the steady pitch and the table reads as two — and four pages by 0.03 or less); visual
grounding 0.5915 → 0.5987, seven pages up and two down (`llama` p6 and p7, where the figure rule
splits the rows of a table whose stub sets a model's name once over its sizes, and the rows then
read as text and a smaller table); charts, content and formatting unchanged on every page; overall
51.49 → 51.84. The figure rule alone moves tables 0.6224 → 0.6255 and every down;
the refusal alone moves no page down. opendataloader-bench 0.7999 → 0.8004, one document up, a
`Total` row read as its own; no table on a document without one, every cell its runs' text; the
gate documents' 556 tables unchanged. **Found and not built**: a ruled cell holding two unruled
lines rather than three (`SERFF_CA_random_pages 1` p883), which would need a ruled row split at its
shared baselines; a `$` drawn in a ruled cell of its own, a column of its own until it joins its
amount across the drawn edge (`Home Depot 10-k` p3); and a lattice keeping column lines no cell
uses.

## 39. A header over a section's label, and a header's upper lines naming few columns (2026-11-08, decision #118)

**What `whitespace-tracks-v16` missed.** The band of lines above a table's first row is its header
where it names more than half the table's tracks (`-v5`), and a first row that reads as a header's
last line is that header's (`-v13`). The census of tables whose header we left above them (88
tables, 1.05 overall points on `6be3031`) found two shapes the band stopped at. A band of a line
or two naming fewer than half the tracks — `0 - 12 Month` over `Count`, `March 31,` over `2025`,
the other columns named by the first row alone — headed nothing (`BRWS-134565917` p835,
`corp-q1-2025` p13). And a statement sets a section's label, `Revenues`, or a units
note, `(In millions)`, between its columns' names and its first row of figures: the note mapped to
no track and the band stopped there, the label alone was taken, or a label as long as a line of
prose ended the band at once (`METLIFE-10Q-20240205 unrestricted` p16, `NEE.2011` p47).

**The change**, folded into `-v16`, which no release carries. Where a line of the band holds two
cells or more and the first row reads as the header's last line, the band joins it however few
tracks it names; a band of one cell to a line is a title's or a caption's and heads nothing. And
where the band names half the tracks or fewer, the table holds a column of numbers and its first
row reads as no header's line, the lines of one cell just above that row — a section's label on
the first track at any length, or a units note on none and shorter than a line of prose, each
within a row and a half's pitch of the line below it, the first within two and a half — are passed
over (`labels_above`) to a band above them that names more than half the tracks and holds no
number but a year. That band heads the table; the labels are one row under it, its other cells
empty; a units note heads none and is in no cell. `-v11` read a long cell alone on its line under
a header as a caption that ended the band, and the table stood without a header; that reading is
reversed here, the cell a row under the header.

**Measured**, alone on `6be3031` with a build whose tables match the shipped one's on every
ParseBench and opendataloader-bench document: ParseBench tables **0.6224 → 0.6313**, 25 pages up
and 3 down (`METLIFE-10Q-20240205 unrestricted` p16 0.45 → 0.90, `NEE.2011` p47 0.44 → 0.88,
`SERFF_TX_random_pages 1` p1220 0.66 → 1.00, `Apple 10-k` p30 0.69 → 1.00, `Goldman Sachs 10-k`
p94 0.30 → 0.61; down by under 0.004 each, `FBLB-134215544` p63, whose side-by-side panels' titles
stack into one header, `blackrock-funds-i-icav-annual-report-2022` p42, a wrapped label's first
line taken for a section's, and `synthetic_duplicate_tables` p1); the upper lines alone, 0.6270.
Charts, content, formatting and visual grounding unchanged on every page; overall 51.49 → 51.67.
opendataloader-bench's 200 Markdown files byte-identical; no table on a document without one, every
cell its runs' text; the gate documents' 556 tables unchanged. **Found and not built**: header
words set less than an em apart, one cell over two columns that the band then cannot place (13
tables); a title over a two-column table, read as its header or not as the owner decides; and a
band's heads set over pairs of columns, which this stacks into one column of each pair where they
should span both.

## 40. A footnote mark set against its label, an amount that opens with its sign, and small numbers beside amounts (2026-11-08, decision #119)

**What `whitespace-tracks-v16` missed.** The census of tables ParseBench's ground truth holds that
we read as text — found by no rule (25 tables, 0.53 overall points on `6be3031`) or cut off after
their first rows (25, 0.48) — found three causes a rule of a line could reach. A line set smaller
than the line below it joins that line as its superscript where its baseline stands less than half
the line's em above; `walmart-earnings-release-fy24-q4` raises the `1` of `Comp sales (ex. fuel)¹`
0.51 to 0.53 of an em, and on a line of its own the mark sat off every track and ended the table
above its row. A run that opens with a currency sign was no sign set alone, so #116's cut did not
reach it: `BXP.2008` p112 sets `$134,803` within an em after `95,685`, and the two were one cell.
And two columns whose first holds nothing but list labels are a list: `SERFF_TX_random_pages 1`
p1124's ages `65` to `99`, each beside a premium, read as one.

**The change**, folded into `-v16`, which no release carries. A line set smaller joins the line
below it raised less than three fifths of an em where each of its runs starts within a quarter em
of where another run of either line ends — set against the text before it; a chart's labels set
just above another line stand against no text and stay lines of their own (an earlier draft
without that guard joined a bar's labels to the line below and built a table across two charts).
In a line that sets its signs before its figures, a run that opens with a sign after a figure
opens the next cell, as a sign set alone does since #116. And two columns whose first is list
labels are a table where the second holds nothing but numbers; a list's items are words.

**Measured**, alone on `6be3031` with a build whose production code is the shipped one's:
ParseBench tables **0.6224 → 0.6258**, 8 pages up and none down (`SERFF_TX_random_pages 1` p1124 0
→ 0.49, `BXP.2008` p112 0 → 0.40, `SERFF_CA_random_pages 1` p1201 0.67 → 0.98 and p2884 0.52 →
0.75, `walmart-earnings-release-fy24-q4` p4 0.33 → 0.52 and p13 0.38 → 0.44); charts, content,
formatting and visual grounding unchanged on every page; overall 51.49 → 51.56.
opendataloader-bench's 200 Markdown files byte-identical; no table on a document without one, every
cell its runs' text. The gate documents' 556 tables, read with their trees stripped, unchanged, and
one new: `irs-fw9` p5's table of account types and whose name and number to give, its owners'
footnote marks now joined to their rows, its first row the last line of an item that begins above
it. **Found and not built**: a
table set in one column of a two-column page, where no gutter stands clear over the whole page
(`TEDS Paper` p6's is 11.95 points); a run holding two columns' text (`10 11 13`), which needs runs
split; cells of words set closer than an em, which need cutting at word gaps; and a two-column
table of fewer than four rows, which the floors still refuse.

## 41. Columns of prose written row by row, and a header set flush left over figures set flush right (2026-11-14, decision #127)

**What `whitespace-tracks-v16` missed.** A review's probes found two defects on born-digital pages.
A two-column article whose content stream writes each left line, then the right line level with it,
read as a 2-column table of interleaved lines: clause 6 took that order as evidence, and the
running-text check guarded only a grid written in no order. And an invoice sets `Item`, `Qty`,
`Rate` and `Amount` flush left where each column's space opens, over figures set flush right. No
name but `Item` sits on a track, and `Rate`'s centre lies nearer `Qty`'s figures than its own, so
the nearest centres (§14) gave the line `[0, 1, 1, 2]`. The band stopped, the names stood as four
blocks above the table, and its first row of figures was the header.

**The change**, folded into `-v16`, which no release carries. A grid whose every column is running
text and whose first column is no column of labels (`-v12`: a cell in every row, each under thirty
characters) is refused whatever order the stream wrote it in, and its lines are passed over down to
the last that opens a line lower-case: a table set right under them, on their pitch and tracks,
grows into their candidate, and passed over whole it was lost (review of decision #127).
An earlier draft refused only the grid, and the rule then tried every shorter run of its lines: of
an eight-line article, the last four open only one right-hand line lower-case, and stood as a 4×2
table. A table with any other column keeps its row order, and so does a table of short names in
lower case — a model's settings (`learning rate | 0.001`, `optimizer | adam`), a data dictionary
(`id | integer | primary key`) — which an earlier draft lost. One side of two tables drawn side by
side, which stood as one (§36), is asked nothing new. This reverses the drawn half of decision #125's
test, which kept three columns of a newsletter's lines on a drawn page as a table; that test now
pins row order with two columns of prose beside a column of figures. And a header line of two
cells or more that neither sits on the tracks nor comes out in order by nearest centre gives each
cell the first track ending at or past its own end. That stands only where the mapping comes out
strictly left to right and each cell stays clear of its track's neighbours, so a name reaching back
over the figures before it heads nothing.

**Measured**: ParseBench (engine and `--ocr`), opendataloader-bench and DocuShell's 49 test PDFs are unchanged on every page. The gate documents' 557 tables, read with their trees stripped, and the 173 read with them, are unchanged cell for cell.

## 42. A recognized form's fields (2026-11-17, decision #152)

A made-up invoice, its five fields set as `Invoice No:` beside `INV-2026-0042` and so on, read as a
two-column table drawn and as two columns scanned: every label, then every value. The recognizer
reads such a form down its labels and then down its values, as it reads any two columns, and
decision #125 takes its order as no evidence, so a recognized grid of two columns never stood.

**The rule** (`form_fields` in `crates/ethos-parser-pdf/src/tracks.rs`): on a page of recognized
text, a grid of two columns stands where every label holds one colon and ends in it, no two labels
alike, beside values that are no running text (§41's test, a third or more opening lower-case) and
hold no word ending in a colon, as `10:30` holds none. Each
clause is a refusal measured on made-up pages in review: a blank form's two columns of labels, a
column of labels beside a column of prose, and a transcript or question sheet naming its speakers
again each stood as a table without it. One colon, since a label with no value beside it goes on
the label above as a wrapped line does (`Order Date:Account:`) and two labels in one cell are no
field; a first label with no value stands above the table. **A form has no header**: its rows
stand as they are, with no header band, row above or header line read into them (review: a line
with no colon just above the fields went into the first field's cells as a header,
`SupplierCustomer:`).

**Measured**: the made-up invoice scanned three ways, two images and a scanned PDF, reads as the
drawn invoice's table, its rows as the drawn invoice's. ParseBench's `--ocr`
lane, opendataloader-bench and the private real-document set (250 runs, scans among them) are
unchanged on every page: no page there sets a recognized form so.

**Known limits**: all or nothing. A short line on the labels' track just under the last field, a
closing note or a label with no value, goes on the last label as a wrapped line and refuses the
whole form; so does a label with no value between two fields. A form naming a field twice (`Name:`
for a buyer and a seller), values a third or more of which open lower-case (e-mail addresses), a
full-width colon `：` and a colon misread as `;` are not read as fields. A value wrapped over two
lines joins its lines' words without a space, as every cell's runs join (§2, rule 7). Numbered
steps or questions (`Step 1:` beside an instruction) read as fields, as they do on a drawn page.

## 43. Two columns written down the page, a number in every row (2026-11-25, decision #173)

**What `whitespace-tracks-v16` missed.** A rate sheet exported cell by cell writes a two-column
table's labels as one block and then its values — `Layer 1` to `Layer 4`, then `$0.32` to `$0.45` —
and clause 6 refused it: §7's waiver asks for three columns, since two columns written down the
page are the very shape of two columns of prose. A census of small levers found four ParseBench-2
pages read as text where their ground truth holds such a table: `FBLB-134215544` p43,
`SERFF_CA_random_pages 1` p2324 and p2526, and an insurance filing's p10 (years, a total and a
credibility beside their counts).

**The change**, folded into `-v16`, which no release carries. Two columns stand in any order where
every row's second cell is a number, beside a first column that names its rows — a letter in one
cell at least, every letter of a script with letter case, and no running text (§7's test, a third or
more of its cells opening lower-case) — each row on one line, its every run within a line's
tolerance of its baseline, and the page draws no horizontal ink an em long or more starting in the
gutter between the two tracks, from the first row's baseline to the last's (`drawn_between`): its
stroked rules, the top and bottom of each rectangle it paints, and the top and bottom of each fill
the chart rules collect as a bar, painted in a colour that is not white, a form's, a rounded one's
and a wide stroke's included. Nor where the values step evenly — four or more, one step apart that
is not nought, each read past its spaces, thousands' marks (`,` or `'`), per cent and currency signs
and a note's asterisk, an en or em dash its minus and brackets round it its negative, and the column
read again with `,` as the decimal point and `.` as the thousands' mark (`evenly_stepped`) — nor
where the first column is a paragraph set in capitals, fewer than one letter in twenty lower-case
and half its cells or more `PROSE_LINE_CHARS` long (`capitals`), nor on the lines of two such
columns refused as a chart's or a paragraph's by one of those three guards. Not on a page of
recognized text, whose order says nothing (decision #125) and where two columns stand only as a
form's fields (§42). Every row of a two-column grid holds both its cells (§2, rule 4: a sparse row
needs two), so "every row's" and "every cell's" are one test here.

**Every guard was found by this change's own A/B.** The census's rule — a number in every row's
second cell, a first column of no running text — also read 27 ParseBench chart pages as tables: on
21, two value axes set level, numbers beside numbers (`46 | 58%`, `800 | 4.0`), and on
6 a bar chart's labels and the values printed past its bars, which `bar-labels-v3`, running after
this rule, had read as the chart's table under its series' name. On
`US_Professional_Services_Partner_Compensation_Survey_2024` p21 it took the chart's lower half and
left the rest to no rule. The first guard refuses the axes; the second the bar charts, each of
which painted its bars as rectangles starting between the labels and the values (most of the axes'
charts drew gridlines there too). A table's rules run across it from its first column, and a rule
drawn down the gutter is no wider than a stroke. With both guards the A/B still read two pages
wrong. On a Japanese page, `layout_0011_e1j-020` p15, a paragraph's lines beside a chart's axis
values: a script with no letter case opens no line lower-case, so §7's test never reads it as
running text, and its one word in Latin letters, `pH`, passed the first guard. On an underlined
statement, `case-0230-6d97d25a4804`, a section label and the page number joined the rows beside the
amounts, and the `<u>` marks on the labels were lost. The third guard, one line to a row, refuses
both, since on each a row took a wrapped line; the fourth, every letter of a script with letter
case, refuses the first however short its lines. The census's other page,
`FBLB-134215544` p162, is a column of limits beside their factors, numbers beside numbers, and
stays text (it scored 0 either way).

**And the review's crafted pages found three more.** A chart's two value axes with no gridlines pass
the letter guard where the axis prints a unit in place of its top tick (`USD bn`, then `30` to `0`,
beside `100%` to `0%`) or a unit on each tick (`$40M` beside `20%`); an axis's ticks step evenly
whatever its other axis prints, and none of the census's tables' values do (`$0.32` to `$0.45`,
`30.2%` to `23.5%`, years' counts), so values that step evenly refuse both. A bar chart drawn as a
form, or with rounded bars, painted nothing the page's ink holds, since the ruled rule drops a
form's ink and reads no rounded fill; the chart rules' bars are the evidence now, read for this
clause alone, so no other clause of the rule sees anything new. And a paragraph set in capitals
beside a column of numbers, written as its own flow, opens no line lower-case; half its lines a line
of prose long, with no lower-case letter, refuse it. The census's tables keep all three: the
shareholders' names in capitals stand among names in lower case.

**And the third review's.** A bar chart whose bars past its first few are each shorter than an em —
a survey's answers on a fixed axis, `62%` and `41%`, then `3%` to `1%` — was refused whole by its
long bars, and then each run of its lines further down was tried again on its own: the tail of short
bars drew nothing an em long, stood as two columns written down the page, and took the line above it
as its header, so `bar-labels-v3` no longer read the chart and its top answers were left apart from
their values. Now no candidate opening on the lines of labels and values refused by a guard of this
clause stands by this clause; two columns written row by row there still stand, and a header line,
whose second cell is no number, refuses nothing below it. Axes that cross nought, or are printed in
accounting or European form, passed the even-step guard, which read none of `(10%)`, `–10`, `4'000`,
`100%*`, `0,5` or `2.000.000` as a number; it reads every mark `is_number` admits now, and the
column a second time with a decimal comma, so an equation's numbers `(1)` to `(5)` step evenly too.
And one lower-case letter, a clause's `4(a)` or an ordinal's `1st`, kept a paragraph in capitals
from the capitals guard; fewer than one letter in twenty lower-case is a paragraph in capitals now,
and a shareholders' list of long names in capitals with one name in lower case, `Norges Bank`, keeps
its table. The seven pages above change as they did.

**Measured** (Markdown, `markdown --source`, against the build before it): ParseBench's 2,037
pages, six change — `FBLB-134215544` p43, `SERFF_CA_random_pages 1` p2323, p2324, p2326 and p2526,
each now a table of its labels and values, and the layout page `fh_2025_004e` p7, a list of major
shareholders beside their percentages; ParseBench-2's 4,296, seven — the same five, the insurance
filing `f2195809587e31bc` p10 (two tables of years and a total beside their counts) and the layout
page again; opendataloader-bench's 200 unchanged. Under `--ocr` these pages change the same way.
Benchmark scores, over decision #172: ParseBench 52.24 → 52.33 (tables 64.53 → 65.00), ParseBench-2
55.93 → 55.98 (tables 49.98 → 50.25); with `--ocr` 55.67 → 55.77 and 58.86 → 58.90.

**Known limits.** A table whose first column is numbers only — limits beside factors, ages beside
premiums written down the page — stays text, as a chart's two axes do; so does one whose labels
wrap, or are in a script with no letter case, or carry a subscript (`CO₂`, whose lowered run leaves
its row's line); one whose values step evenly, a fee schedule of `$10` to `$40`; one whose labels
are long lines in capitals; and a rate sheet that draws a bar, a box or a rule from the gutter
between its columns at a row, in a form too, is refused as a chart is. A bar chart whose every bar
is shorter than an em, or whose stacked segments each are, draws nothing the ink guard reads: it
reads as a table of its labels and values, whole, its title above it rather than in its header. So
do a log axis's ticks (`10,000` to `1`) and rounded thirds (`133%`, `100%`, `67%`) beside a column
of labels, which step by no one amount, and a paragraph in capitals set in lines shorter than
`PROSE_LINE_CHARS`. A table of contents whose page numbers are a chapter's (`1-1`, `2-1`), written
down the page, reads as a table, as it already did written row by row: §7's contents test reads
plain page numbers only. On `fh_2025_004e` p7 the section heading over the shareholders' list is
stacked into the new table's first header cell (`Name ●Major shareholders`), and the two bold labels
of the box beside it, `Number of shareholders` and `Number of shares outstanding`, are written on
one Markdown line; no text is lost.

## 44. An outer line its rules close, beside merged cells (2026-11-24, decision #175)

**What `ruled-rects-v14` missed.** §23 counts an outer line as drawn across a row whose rules above
and below both run out to it, but only for a grid traced whole: a grid read through its merged
cells (§13's `ruled-rects-v10`, `Lattice::merged_cells`) asked every outer line to be drawn end to
end, since closing its sides read opendataloader-bench `01030000000064`'s banded rows as merged
cells (TEDS 1.00 → 0.81). A rate filing's form, a rating worksheet or a course grid often draws
both: a heading row across every column, which breaks each column line across it, and a border
left out beside a row or two, which the rules either side of that row run out to. Such a grid was
refused, and its values read as prose or fragments.

**The change**, folded into `-v14`, which no release carries:

- **In a grid read through its merged cells, an outer line drawn across one band at least, every
  band it leaves out closed by rules, is drawn.** A rule here is drawn ink no thicker than a
  lattice line across the line it lies on; a fill's edge is none, so a table shaded in bands, whose
  shading is all that runs out to its open sides, closes nothing and reads as before. A fill's edge
  still draws the band it runs along, as everywhere in the lattice; the last two points below are
  what keep shaded rows from closing a white row's values into one cell. A side drawn across no
  band is still open.
- **Such a grid stands with one column holding no text at all** (`standing`'s fourth clause), where
  it has three columns or more: a form rules a column it leaves blank. Two left empty are a drawing
  or a form's boxes, and one of two is a list of labels — as `standing` refuses each drawn whole.
- **Not where a cell across columns leaves a column's gutter of white at a column line it spans**
  (`merged_cells`' fifth clause): on one of its baselines, text before the line ends by it and the
  next starts a gutter (`unruled::COLUMN_GUTTER_MIN`, 12 pt) or more past that end. Those are values
  set column by column in a row divided only by the rules above and below it — under a header row
  divided into columns, beside a label column ruled down the grid, in a band shaded cell by cell or
  across its width between rules, under a header a fill or a box draws the sides of — in any row of
  the grid, beside a gap or not, a value left blank or not. A rate filing's section headings and
  one-line answers across its columns set their words a word space apart, or cross a line inside a
  word, and stand, and so does a blank row. A run whose width the document does not carry leaves
  the white unmeasured, and is taken for a gutter.
- **Nor where a cell across rows sits on the baselines of the rows beside it in two of them**
  (`merged_cells`' fourth clause, without decision #76's allowance for a label holding text in half
  its rows or fewer): values set row by row down columns ruled only between them, the top or bottom
  left out beside them, are not one cell however many rows they leave blank.

**Measured** (against `main`, `bbb66e8`): ParseBench-2 55.90 → 55.99 (tables 49.98 → 50.52), with
`--ocr` 58.76 → 58.85 (tables 51.71 → 52.25); ParseBench and opendataloader-bench unchanged.

**Measured and not used**, on the prototypes: the clause with neither guard changed 38 benchmark
documents, 12 of them for the worse — 8 empty grids where the page sets no table (a report's
layout page, a complex header, three fillable forms), a tax form's comb boxes read as a table that
splits a word across two cells, and three tables with nine of their eleven columns empty. Allowing
empty columns up to half a grid's still read one form as a table. Refusing instead any cell across
the grid whose values sit in two columns on one baseline lost nine good pages of one filing. The
first guard alone read an employee table on the private real-document set as two grids, each
row's values merged into one cell. A guard refusing the grid where more than half its rows were
one cell across every column holding text restored it, but read a header over one such row, a
label column's neighbours and a banded table with rules between its rows through merged cells
(QA, on made-up grids). Refusing instead a row beside a gap with a cell across columns holding text
in each of them restored those and the employee table, but not with one of a row's values left
blank, and not in a row beside no gap: a header a fill or a box draws the sides of, a band shaded
across its width between rules, a body boxed under a header whose side its rules close — each read
its values as one cell (QA's second round). Counting the columns a cell's text lands in cannot
replace the gutter: a rate filing's one-line answers set their words in two to nine columns. The
gutter in every row restores every QA grid; of the 26 benchmark documents the change moved, 25 are
unchanged by it, and a course grid whose cells across columns set a code and a title a gutter apart
reads as before the change. Refusing any cell across columns beside a gap, text or not, lost 21 of
those 26 documents: a rate filing's section headings and blank rows sit beside its gaps.

**Known limits**: a grid whose open sides only fill edges close, as `01030000000064`'s, is still
not read through its merged cells; a grid with two columns or more left empty — a credibility table
with nine of its eleven columns blank — is still refused. A page of prose ruled into panels under a
band whose fill draws its sides — a newsletter's title over two ruled columns — is read as a table
where the band's text is set in one column, as `ruled-rects-v10` reads it boxed at its sides. A
banded table boxed at its sides, `ruled-rects-v10`, is a decision of its own. A header row a form
repeats inside such a grid is not flagged a header by the ruled rule, which flags no row inside its
grid (only decision #74's row above it; a cell a tagged PDF's tree marks `/TH`, where tree and grid
agree, still is: decision #167): a rate filing's `Step`, `Operation`, … row under each section's
heading is a body row, `<td>` in HTML, where `main` read the sections as tables of their own,
flagged that row in each and wrote it `<th>` where it sat under a column group's head (four of the
six on `insurance_filing_tables/51abb0b9601cd8df_p4`, one of 13 ParseBench-2 pages); ParseBench's
table metric does not tell `<th>` from `<td>`, so no score moves.

## 45. The refusals this rule declares (2026-12-01, decision #182)

**What was missing.** The three other table rules have declared their refusals since the slices
that shipped them — `unruled-table-candidate-refused` (v1-S2), `ruled-table-candidate-refused`
(v1-S7b), `stroke-ruled-table-candidate-refused` (v1-S8) — and this rule, which finds most of the
tables this engine emits, declined in silence. A page where lines shared tracks and a clause of
§2's rule rejected them read exactly like a page whose text implied no grid at all.

**Measured, and that is why it moved** (`docs/measurements/table-refusals/A6-2026-12-01.md`): over
opendataloader-bench, ParseBench v1's `table` dimension and ParseBench-2's five table subsets,
**189 documents hold a table in ground truth, emit none, and declare a refusal from
`unruled-align-v1` or `ruled-rects-v14`** — a reason from a rule that was not the one that would
have had to fire — and on **187 of them this rule ran and said nothing**. Only 2 of the 324
documents that emit no table are tagged, so the caller's `no_author_structure` gate is not what
refuses them.

**The change**, folded into `-v16`, which no release carries:

- **`tracks-table-candidate-refused`**, document-scoped, present only where a candidate was grown
  and declined, and **naming the clause**: rows under the floor (§6's two-column floor), a pair of
  rows the page does not make plausible, an empty cell in a pair, a list's bullets (§12), a list or
  a table of contents in two columns (§6, §18), titles led to their page numbers (§18), rows not at
  one pitch, columns of prose (§41), no row order the page states (§7), and `a grid the record
  cannot carry` for a candidate that stood and whose `build` returned `None` — the last silent drop
  in the rule. The 189 split into six causes needing six different fixes, so a single
  undifferentiated "tracks declined" would leave a reader as blind as the silence did.
- **`accepted` returns `Option<Refusal>` where it returned `bool`**, condition for condition in the
  same order. Nothing about what stands or falls moves, and nothing is grouped that the rule tests
  apart.
- **Grouped by clause, and per page by clause**, as `ruled_candidate_refused` groups: this rule
  grows a candidate wherever two lines share tracks, so one page can decline several, and the
  detail carries the count and the largest candidate per page — `page 1 (4 candidate(s), the
  largest 7x2)` — rather than a copy of the explanation per candidate. They are attempts, not
  regions, and the detail says `candidate(s)` so they are not read as distinct grids.
- **A candidate of one row is not declared.** A single line with two cells apart on it implied no
  grid, and a code that fired on every page with two words on a line would carry no information —
  the mistake the blanket `unruled-tables-not-detected` made before v1-S2 retired it.
- **Not a confidence score** (`docs/01-CONTRACT.md` §9), as for the other three: the clause that
  declined and the candidate's size, never how close the lines came.

**A declaration and nothing else.** Pre and post builds over every corpus with a table ground truth
and over the private sets: the artifact is byte-identical apart from `assurance.limitations` and the
digests that hash it, the `markdown`, `html` and `ground` projections are byte-identical field for
field with that digest aside, `profile_sha256` does not move, and no rule id moves — a declaration
is not a rule. The declaration is small: at most 3.7 KB, 0.08% of the artifact, on a 30-page
document.

**What it does not close.** On 4 of opendataloader-bench's 11 refusal-shaped zeros the rule still
declares nothing, because it grew **no** candidate of two rows there: the lines never shared tracks
at all. That is a different fault from a declined candidate — it lives in how a line splits into
cells, not in a clause of `accepted` — and naming it would need a declaration of what the rule
considered, which is not what a refusal code says.

## 46. What trying tables on one page may cost (2027-01-02, decision #214)

**What was missing.** §2's rule tries a table at every line it has placed in none, and a try reads
the lines below for as long as they fit. Where they always fit and no table stands, every line is
read from every line above it. §21's two flows side by side are read each to the end of the page,
and each side may be cut in two again, so the same lines are read once more for every pair of
columns. No real page comes near it; a made one of 13 KB took 4.2 s.

**The count** (`Allowance`), in cells read:

| read | counted |
|---|---|
| a line, by each try | its cells, the tracks it is set on, and a sixteenth of its runs and characters |
| a line of fewer cells than tracks | and a sixteenth of its cells times the tracks |
| a line that wraps | and all its row has cost so far |
| a line wider than the table (`-v9`) | the rows above, times its cells and a sixteenth of the tracks |
| ink between two columns | a sixteenth of the page's rules and bar edges |
| ink round the columns of a table that stands | a sixteenth of the page's rules, for each column |
| the lines above a table that stands | each, times the table's columns |
| one side of two tables | a sixteenth of the page's runs, its own runs, and its lines |

Measured over made pages of many rows, of wide rows and of sides, one unit takes 220 to 1,150
instructions. Lines that widen and long text take fewer.

**What a page is given**: 4,194,304, and 64 for each run it holds. The pass inside a page's columns
(§9) is given as much again, shared by all of them.

**Past it** the rule stops where it is. The tables it has found stand and the candidates it has
declined are declared; the one it was reading is not judged, and is declared as `more tries than the
page is given` at the size it had reached. What a page reads before it stops is what it reads with no
limit, in the same order: a test gives one page every allowance from one up.

**Measured** over 13,990 PDFs: the median pass needs 1,438, one in a thousand 62,405, and the most
283,006, on a dense table of 2,712 runs. That is a fifteenth of what it is given.
